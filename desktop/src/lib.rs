use axis_core::{Context, Fault, Store, execute};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    path::Path,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

#[cfg(windows)]
mod activation;

fn storage() -> Fault {
    Fault::new("STORAGE", "无法打开工作区")
}

pub struct Host {
    store: Store,
    clock: Box<dyn Fn() -> OffsetDateTime + Send>,
    changed: Option<Box<dyn Fn(Value) + Send>>,
    #[cfg(windows)]
    activation: activation::Activation,
    // Drop the connection before releasing the lease.
    _lease: File,
}

impl Host {
    pub fn open(path: &Path) -> Result<Host, Fault> {
        Self::open_with_clock(path, || {
            OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
        })
    }

    pub fn open_with_clock(
        path: &Path,
        clock: impl Fn() -> OffsetDateTime + Send + 'static,
    ) -> Result<Host, Fault> {
        fs::create_dir_all(path).map_err(|_| storage())?;
        let mut options = File::options();
        options.create(true).read(true).write(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
            options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        }
        let lease = options
            .open(path.join("axis.lock"))
            .map_err(|_| storage())?;
        #[cfg(windows)]
        let activation = activation::Activation::new(&lease)?;
        match lease.try_lock() {
            Ok(()) => (),
            Err(fs::TryLockError::WouldBlock) => {
                #[cfg(windows)]
                activation.signal()?;
                return Err(Fault::new("ALREADY_OPEN", "工作区已打开"));
            }
            Err(_) => return Err(storage()),
        }
        Ok(Self {
            store: Store::open(path)?,
            clock: Box::new(clock),
            changed: None,
            #[cfg(windows)]
            activation,
            _lease: lease,
        })
    }

    #[cfg(windows)]
    pub fn activation(&self) -> activation::Activation {
        self.activation.clone()
    }

    pub fn on_change(&mut self, callback: impl Fn(Value) + Send + 'static) {
        self.changed = Some(Box::new(callback));
    }

    pub fn dispatch(&mut self, req: Value) -> Value {
        self.local(req)
            .unwrap_or_else(|e| json!({"code":e.code,"message":e.message}))
    }

    fn local(&mut self, req: Value) -> Result<Value, Fault> {
        if !req["args"].is_object() || !req["op"].is_string() {
            return Err(Fault::new("INVALID", "参数无效"));
        }
        let revision = self.store.revision()?;
        let mut command = json!({"op":req["op"],"args":req["args"]});
        command["key"] = req
            .get("key")
            .cloned()
            .unwrap_or_else(|| json!(Uuid::new_v4().to_string()));
        command["revision"] = req
            .get("revision")
            .cloned()
            .unwrap_or_else(|| json!(revision));
        // One local identity per database, stable across restarts and directory moves.
        let local = Context {
            actor: "local".into(),
            workspace: "local".into(),
            scopes: vec!["*".into()],
            projects: vec!["*".into()],
            now: (self.clock)()
                .format(&Rfc3339)
                .map_err(|_| Fault::new("CLOCK", "无法读取本地时间"))?,
            origin: "ui".into(),
        };
        let mut reply = execute(&mut self.store, &local, command);
        if let Some(change) = self.store.take_change()
            && let Some(notify) = &self.changed
        {
            notify(change);
        }
        if reply.is_object() && reply.get("code").is_none() && reply.get("revision").is_none() {
            reply["revision"] = json!(revision);
        }
        Ok(reply)
    }
}
