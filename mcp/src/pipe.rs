use super::{Fault, LocalConfig, Value, json};
use std::{
    io::{self, BufRead, Write},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions},
    runtime::Builder,
    time::{sleep, timeout},
};
pub type Dispatch = Arc<dyn Fn(&str, Value) -> Value + Send + Sync>;
const MAX: usize = 16 * 1024 * 1024;
fn path(config: LocalConfig) -> String {
    format!(r"\\.\pipe\AXIS-{}", config.0)
}
fn unavailable() -> Fault {
    Fault::new("UNAVAILABLE", "本机 MCP 通道不可用")
}
pub struct Listener(Option<tokio::sync::oneshot::Sender<()>>);
impl Drop for Listener {
    fn drop(&mut self) {
        if let Some(tx) = self.0.take() {
            let _ = tx.send(());
        }
    }
}
async fn respond(mut pipe: NamedPipeServer, dispatch: Dispatch) -> io::Result<()> {
    let length = pipe.read_u32().await? as usize;
    if length > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; length];
    pipe.read_exact(&mut data).await?;
    let (token, msg): (String, Value) = serde_json::from_slice(&data)?;
    let id = msg["id"].clone();
    let answer = tokio::task::spawn_blocking(move || dispatch(&token, msg)).await?;
    let mut data = serde_json::to_vec(&answer)?;
    if data.len() > MAX {
        data = serde_json::to_vec(&super::rpc_error(&id, -32000, "Response too large"))?
    }
    pipe.write_u32(data.len() as u32).await?;
    pipe.write_all(&data).await?;
    // Keep the handle alive until the client has drained the response.
    pipe.read_u8().await?;
    Ok(())
}
#[cfg(test)]
#[test]
fn local_pipe_roundtrip() {
    let config = LocalConfig(uuid::Uuid::new_v4());
    let _listener = serve(
        config,
        Arc::new(|token, msg| json!({"ok":token=="stub","data":msg})),
    )
    .unwrap();
    assert!(serve(config, Arc::new(|_, _| Value::Null)).is_err());
    Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            for id in 0..4 {
                let r = timeout(
                    Duration::from_secs(3),
                    exchange(config, "stub", json!({"id":id})),
                )
                .await
                .unwrap()
                .unwrap();
                assert_eq!(r, json!({"ok":true,"data":{"id":id}}));
            }
        });
}
pub fn serve(config: LocalConfig, dispatch: Dispatch) -> Result<Listener, Fault> {
    let rt = Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| unavailable())?;
    let address = path(config);
    let mut server = {
        let _guard = rt.enter();
        ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create(&address)
            .map_err(|_| unavailable())?
    };
    let (tx, mut rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("axis-mcp".into())
        .spawn(move || {
            rt.block_on(async move {
                let slots = Arc::new(tokio::sync::Semaphore::new(8));
                while matches!(
                    rx.try_recv(),
                    Err(tokio::sync::oneshot::error::TryRecvError::Empty)
                ) {
                    match timeout(Duration::from_millis(150), server.connect()).await {
                        Err(_) => continue,
                        Ok(Err(_)) => break,
                        Ok(Ok(())) => {}
                    }
                    let Ok(next) = ServerOptions::new()
                        .reject_remote_clients(true)
                        .create(&address)
                    else {
                        break;
                    };
                    let connected = std::mem::replace(&mut server, next);
                    if let Ok(slot) = slots.clone().try_acquire_owned() {
                        let callback = dispatch.clone();
                        tokio::spawn(async move {
                            let _slot = slot;
                            let _ = timeout(Duration::from_secs(90), respond(connected, callback))
                                .await;
                        });
                    }
                }
            })
        })
        .map_err(|_| unavailable())?;
    Ok(Listener(Some(tx)))
}
// A stale channel must never send a token to an unrelated named pipe server.
fn same_image(pipe: &impl AsRawHandle) -> io::Result<bool> {
    use windows_sys::Win32::System::{Pipes::GetNamedPipeServerProcessId, Threading::*};
    let mut pid = 0;
    let mut buffer = vec![0u16; 32768];
    let mut n = buffer.len() as u32;
    // SAFETY: all handles stay live for each call, and n is the UTF-16 buffer capacity.
    unsafe {
        if GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) == 0 {
            return Err(io::Error::last_os_error());
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let handle = OwnedHandle::from_raw_handle(handle);
        if QueryFullProcessImageNameW(handle.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut n) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    use std::os::windows::ffi::OsStringExt;
    let peer = std::ffi::OsString::from_wide(&buffer[..n as usize]);
    Ok(std::fs::canonicalize(peer)? == std::env::current_exe()?.canonicalize()?)
}
pub async fn exchange(config: LocalConfig, token: &str, msg: Value) -> io::Result<Value> {
    let address = path(config);
    let mut pipe = loop {
        match ClientOptions::new().open(&address) {
            Ok(p) => break p,
            Err(e) if e.raw_os_error() == Some(231) => sleep(Duration::from_millis(10)).await,
            Err(e) => return Err(e),
        }
    };
    if !same_image(&pipe)? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let bytes = serde_json::to_vec(&(token, msg))?;
    if bytes.len() > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    pipe.write_u32(bytes.len() as u32).await?;
    pipe.write_all(&bytes).await?;
    let n = pipe.read_u32().await? as usize;
    if n > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut buf = vec![0; n];
    pipe.read_exact(&mut buf).await?;
    pipe.write_u8(1).await?;
    Ok(serde_json::from_slice(&buf)?)
}
pub fn stdio() -> io::Result<()> {
    let env = |name| std::env::var(name).map_err(|_| io::ErrorKind::PermissionDenied);
    let config = LocalConfig(
        env("AXIS_CHANNEL")?
            .parse()
            .map_err(|_| io::ErrorKind::InvalidInput)?,
    );
    let token = env("AXIS_TOKEN")?;
    let rt = Builder::new_current_thread().enable_all().build()?;
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    loop {
        let mut line = Vec::new();
        if std::io::Read::take(&mut input, MAX as u64 + 1).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.len() > MAX {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let reply = match serde_json::from_slice::<Value>(&line) {
            Err(_) => super::rpc_error(&json!(null), -32700, "Parse error"),
            Ok(msg) => rt.block_on(async {
                timeout(Duration::from_secs(90), exchange(config, &token, msg)).await
            })??,
        };
        if !reply.is_null() {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}
