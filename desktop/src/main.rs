#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tray;
use axis_desktop::Host;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Mutex};
use tauri::{
    Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, webview::NewWindowResponse,
};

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
    // Native transitions also control visibility, menu state and process exit.
    if matches!(
        req["op"].as_str(),
        Some("hide" | "reopen" | "quit" | "login")
    ) {
        return json!({"code":"FORBIDDEN"});
    }
    tauri::async_runtime::spawn_blocking(move || {
        // Keep the editor frozen until the switch finishes. A previous ui.draft
        // may have failed, so re-read the same live inputs as native quit.
        let restoring = req["op"] == "restore.confirm";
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
        let result = match host.lock() {
            Ok(mut host) => host.dispatch(req),
            Err(_) => json!({"code":"STORAGE","message":"无法访问工作区"}),
        };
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
    let home =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("无法打开本地数据目录")?).join("AXIS");
    let mut host = match Host::open(&home.join("workspace")) {
        Ok(host) => host,
        Err(e) if e.code == "ALREADY_OPEN" => return Ok(()),
        Err(e) => return Err(e.message.into()),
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
                if let Some(main) = handle.get_webview_window("main") {
                    let _ = main.emit_to("main", "axis-change", change);
                }
            });
            #[cfg(windows)]
            let activation = host.activation();
            app.manage(Mutex::new(host));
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
