#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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
    let host = window.state::<Mutex<Host>>();
    match host.lock() {
        Ok(mut host) => host.dispatch(req),
        Err(_) => json!({"code":"STORAGE","message":"无法访问工作区"}),
    }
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
        .invoke_handler(tauri::generate_handler![dispatch])
        .setup(move |app| {
            let handle = app.handle().clone();
            host.on_change(move |change| {
                if let Some(main) = handle.get_webview_window("main") {
                    let _ = main.emit_to("main", "axis-change", change);
                }
            });
            #[cfg(windows)]
            let activation = host.activation();
            app.manage(Mutex::new(host));
            let main = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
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
                    let _ = main.show();
                    let _ = main.unminimize();
                    let _ = main.set_focus();
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
