#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tray;
use axis_desktop::Host;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Mutex};
use tauri::{
    Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, webview::NewWindowResponse,
};

#[cfg(windows)]
fn folder(
    owner: Option<windows::Win32::Foundation::HWND>,
) -> windows::core::Result<Option<PathBuf>> {
    pick(owner, true)
}

#[cfg(windows)]
fn pick(
    owner: Option<windows::Win32::Foundation::HWND>,
    directory: bool,
) -> windows::core::Result<Option<PathBuf>> {
    use windows::Win32::{Foundation::ERROR_CANCELLED, System::Com::*, UI::Shell::*};
    // SAFETY: initialize and release COM on this same thread. Show is modal,
    // the owner is the invoking WebView, and the returned name uses CoTaskMem.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| {
            let picker: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            picker.SetOptions(
                picker.GetOptions()?
                    | if directory {
                        FOS_PICKFOLDERS
                    } else {
                        FOS_FILEMUSTEXIST
                    }
                    | FOS_FORCEFILESYSTEM
                    | FOS_PATHMUSTEXIST
                    | FOS_DONTADDTORECENT
                    | FOS_NOCHANGEDIR,
            )?;
            if let Err(e) = picker.Show(owner) {
                if e.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(e);
            }
            let name = picker.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = name.to_string();
            CoTaskMemFree(Some(name.0.cast()));
            Ok(Some(PathBuf::from(path?)))
        })();
        CoUninitialize();
        result
    }
}

fn local(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none()
        && matches!(url.path(), "/" | "/index.html")
}

#[tauri::command]
async fn dispatch(window: WebviewWindow, req: Value) -> Value {
    if window.label() != "main" || !window.url().is_ok_and(|url| local(&url)) {
        return json!({"code":"FORBIDDEN"});
    }
    if req["op"] != "status" && !req["session"].is_string() {
        return json!({"code":"STALE_SESSION","message":"请重新加载工作区"});
    }
    if req["op"] == "app.exit" {
        let handle = window.app_handle().clone();
        let sent = window.run_on_main_thread(move || tray::request_quit(&handle));
        return json!({"requested":sent.is_ok()});
    }
    // Native transitions also control visibility, menu state and process exit.
    if matches!(req["op"].as_str(), Some("hide" | "quit"))
        || (req["op"] == "reopen" && !req["args"]["id"].is_string())
    {
        return json!({"code":"FORBIDDEN"});
    }
    tauri::async_runtime::spawn_blocking(move || {
        // Keep the editor frozen until the switch finishes. A previous ui.draft
        // may have failed, so re-read the same live inputs as native quit.
        #[cfg(windows)]
        if req["op"] == "folder.pick" || req["op"] == "file.pick" {
            return match pick(window.hwnd().ok(), req["op"] == "folder.pick") {
                Ok(path) => json!({"path":path}),
                Err(_) => json!({"code":"FOLDER","message":"无法打开选择器，请重试。"}),
            };
        }
        let login = req["op"] == "login";
        let menu = window.state::<tauri::menu::CheckMenuItem<tauri::Wry>>();
        if login && !menu.is_enabled().unwrap_or(false) {
            return json!({"code":"LOGIN","message":"当前版本无法设置登录启动。"});
        }
        let restoring = req["op"] == "restore.confirm"
            || req["op"] == "storage.move"
            || req["op"] == "access.restore";
        if restoring {
            let Some(rx) = tray::freeze_input(&window) else {
                return json!({"code":"UNSAVED","message":"请等待当前操作完成"});
            };
            if tray::read_draft(rx) != Some(false) {
                let _ = window.set_enabled(true);
                return json!({"code":"UNSAVED","message":"请先核对并保存窗口输入"});
            }
        }
        let host = window.state::<Mutex<Host>>();
        let settings = req["op"] == "settings";
        let mut result = match host.lock() {
            Ok(mut host) => host.dispatch(req),
            Err(_) => json!({"code":"STORAGE","message":"无法访问工作区"}),
        };
        if login && let Some(enabled) = result["login"].as_bool() {
            let _ = menu.set_checked(enabled);
        }
        if settings {
            result["loginAvailable"] = json!(menu.is_enabled().unwrap_or(false));
        }
        if restoring {
            let _ = window.set_enabled(true);
        }
        result
    })
    .await
    .unwrap_or_else(|_| json!({"code":"STORAGE"}))
}

// The tray and foreground share one writer. Skip busy ticks. Quit owns
// the same mutex, draining in-flight I/O and fencing future ticks.
fn start_daily(app: tauri::AppHandle) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("axis-daily".into())
        .spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(15));
                let state = app.state::<Mutex<Host>>();
                let Ok(mut host) = state.try_lock() else {
                    continue;
                };
                let result = host.dispatch(json!({"op":"backup.idle","args":{}}));
                drop(host);
                if result["code"] == "CLOSED" {
                    break;
                }
                if result["code"].is_string() {
                    let _ = app.emit_to("main", "axis-backup-error", result);
                }
            }
        })?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--mcp") {
        return Ok(axis_mcp::stdio()?);
    }
    #[cfg(windows)]
    if tauri::webview_version().is_err() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        // SAFETY: both strings are static UTF-16 and startup has no parent window.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                windows_sys::w!(
                    "此电脑缺少 Microsoft Edge WebView2 运行时。请使用微软提供的离线安装程序安装后再打开 AXIS。你的项目数据未被更改。"
                ),
                windows_sys::w!("AXIS · 需要运行环境"),
                MB_ICONWARNING | MB_OK,
            );
        }
        return Ok(());
    }
    let home =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("无法打开本地数据目录")?).join("AXIS");
    let mut selected = None;
    let mut host = loop {
        match Host::open_installation(&home.join("workspace"), selected.as_deref()) {
            Ok(host) => break host,
            Err(e) if e.code == "ALREADY_OPEN" => return Ok(()),
            #[cfg(windows)]
            Err(e) if e.code == "LOCATE_WORKSPACE" => {
                use windows_sys::Win32::UI::WindowsAndMessaging::*;
                // SAFETY: static UTF-16 strings, no window exists during startup.
                let choice = unsafe {
                    MessageBoxW(
                        std::ptr::null_mut(),
                        windows_sys::w!(
                            "无法打开工作区。请接回原磁盘后重试，或选择已有的 AXIS 工作区根目录。选择旧目录将回到当时的版本。是否重新定位？\n\n是　选择目录\n否　重试原路径\n取消　退出"
                        ),
                        windows_sys::w!("AXIS · 重新定位工作区"),
                        MB_ICONWARNING | MB_YESNOCANCEL,
                    )
                };
                selected = match choice {
                    IDYES => match folder(None)? {
                        Some(path) => Some(path),
                        None => return Ok(()),
                    },
                    IDNO => None,
                    _ => return Ok(()),
                };
            }
            Err(e) => return Err(e.message.into()),
        }
    };
    tauri::Builder::default()
        .on_window_event(tray::window_event)
        .invoke_handler(tauri::generate_handler![dispatch])
        .setup(move |app| {
            tray::install(app, &mut host)?;
            let hidden = std::env::args_os()
                .nth(1)
                .is_some_and(|arg| arg == "--tray")
                && axis_desktop::lifecycle::transition(&mut host, "hide").is_ok();
            let handle = app.handle().clone();
            host.on_change(move |change| {
                if change["opId"] == "navigate" {
                    tray::show(&handle)
                }
                if let Some(main) = handle.get_webview_window("main") {
                    let _ = main.emit_to("main", "axis-change", change);
                }
            });
            #[cfg(windows)]
            let activation = host.activation();
            #[cfg(windows)]
            let channel = host.enable_mcp(&home.join("control"));
            app.manage(Mutex::new(host));
            #[cfg(windows)]
            if let Ok(config) = channel {
                let handle = app.handle().clone();
                let dispatch = std::sync::Arc::new(move |token: &str, msg: Value| {
                    let state = handle.state::<Mutex<Host>>();
                    state
                        .lock()
                        .map(|mut h| h.mcp_rpc(token, msg))
                        .unwrap_or(Value::Null)
                });
                let listener = axis_mcp::serve(config, dispatch).map_err(|e| e.message)?;
                app.manage(listener);
            }
            start_daily(app.handle().clone())?;
            let main = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .visible(!hidden)
                .title("AXIS")
                .inner_size(1120., 740.)
                .min_inner_size(600., 420.)
                .data_directory(home.join("WebView2"))
                .use_https_scheme(true)
                .on_navigation(local)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .disable_drag_drop_handler()
                .build()?;
            #[cfg(windows)]
            std::thread::spawn(move || {
                while activation.wait() {
                    let app = main.app_handle().clone();
                    let _ = main.run_on_main_thread(move || tray::act(&app, "reopen"));
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
