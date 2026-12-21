use axis_core::Fault;
use axis_desktop::{Host, lifecycle};
use std::{
    sync::{Mutex, mpsc},
    time::Duration,
};
use tauri::{
    App, AppHandle, Emitter, Manager, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

#[cfg(windows)]
mod startup {
    use super::*;
    use std::{ffi::OsString, io::ErrorKind};
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
    };

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "local.axis.desktop";

    pub fn configure(host: &mut Host) -> (bool, bool) {
        let Ok(exe) = std::env::current_exe() else {
            return (false, false);
        };
        // The development runner deletes its private binary when it exits.
        if exe
            .parent()
            .and_then(|p| p.file_name())
            .is_some_and(|p| p.to_string_lossy().starts_with("axis-dev-"))
        {
            return (false, false);
        }
        let mut command = OsString::from("\"");
        command.push(exe);
        command.push("\" --tray");
        let enabled = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_QUERY_VALUE)
            .and_then(|key| key.get_value::<OsString, _>(NAME))
            .is_ok();
        host.on_login(enabled, move |enable| {
            let failed = || Fault::new("LOGIN", "无法更改登录启动设置，请检查 Windows 权限");
            let key = RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey_with_flags(RUN, KEY_SET_VALUE)
                .map_err(|_| failed())?
                .0;
            if enable {
                key.set_value(NAME, &command).map_err(|_| failed())?;
            } else if let Err(e) = key.delete_value(NAME)
                && e.kind() != ErrorKind::NotFound
            {
                return Err(failed());
            }
            Ok(())
        });
        (true, enabled)
    }
}

pub(super) fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(windows)]
fn retry(app: &AppHandle, message: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDRETRY, MB_ICONWARNING, MB_RETRYCANCEL, MessageBoxW,
    };
    let Some(hwnd) = app.get_webview_window("main").and_then(|w| w.hwnd().ok()) else {
        return false;
    };
    let text: Vec<u16> = message.encode_utf16().chain([0]).collect();
    // Modal prompt, with no Host lock held while the user decides.
    unsafe {
        MessageBoxW(
            hwnd.0,
            text.as_ptr(),
            windows_sys::w!("AXIS"),
            MB_ICONWARNING | MB_RETRYCANCEL,
        ) == IDRETRY
    }
}

// The UI marks its mounted workspace and every unsubmitted form field.
// Return only a boolean. Missing markup, JS errors and timeouts fail closed.
const READ_DRAFT: &str = r#"(() => {
    if (!document.querySelector('[data-axis-ready]')) return null;
    return Array.from(document.querySelectorAll('[data-axis-draft]'))
        .some(field => field.value.trim().length > 0);
})()"#;

pub(super) fn freeze_input(window: &tauri::WebviewWindow) -> Option<mpsc::Receiver<String>> {
    // Freeze input until this snapshot is consumed. Do not block the WebView
    // event loop or hold the Host lock while waiting for the renderer.
    if !matches!(window.is_enabled(), Ok(true)) {
        return None;
    }
    let (tx, rx) = mpsc::channel();
    if window.set_enabled(false).is_ok() {
        let _ = window.eval_with_callback(READ_DRAFT, move |value| {
            let _ = tx.send(value);
        });
    }
    Some(rx)
}

pub(super) fn read_draft(rx: mpsc::Receiver<String>) -> Option<bool> {
    rx.recv_timeout(Duration::from_secs(3))
        .ok()
        .and_then(|s| serde_json::from_str::<bool>(&s).ok())
}

pub(super) fn request_quit(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Some(rx) = freeze_input(&window) else {
        return;
    };
    let handle = app.clone();
    std::thread::spawn(move || {
        let draft = read_draft(rx);
        // Wait for any in-flight snapshot away from the WebView message loop.
        let result = handle
            .state::<Mutex<Host>>()
            .lock()
            .map_err(|_| Fault::new("STORAGE", "无法访问工作区"))
            .and_then(|mut host| lifecycle::checked_quit(&mut host, draft));
        let _ = handle.run_on_main_thread(move || {
            let app = window.app_handle();
            match result {
                Ok(_) => app.exit(0),
                Err(error) => {
                    let _ = window.set_enabled(true);
                    show(app);
                    #[cfg(windows)]
                    if retry(app, error.message) {
                        request_quit(app);
                    }
                }
            }
        });
    });
}

pub fn act(app: &AppHandle, action: &str) {
    let host = app.state::<Mutex<Host>>();
    loop {
        let result = host
            .lock()
            .map_err(|_| Fault::new("STORAGE", "无法访问工作区"))
            .and_then(|mut h| lifecycle::transition(&mut h, action));
        match result {
            Ok(_) if action == "hide" => {
                if let Some(window) = app.get_webview_window("main")
                    && window.hide().is_err()
                {
                    act(app, "reopen");
                }
            }
            Ok(_) if action == "reopen" => {
                // Only explicit tray/shortcut activation lands on Start. A normal
                // window restore or a targeted MCP navigation keeps its destination.
                let _ = app.emit_to(
                    "main",
                    "axis-change",
                    serde_json::json!({"opId":"navigate","target":{"view":"start"}}),
                );
                show(app);
            }
            Ok(_) => (),
            Err(e) if e.code == "CLOSED" => (),
            Err(e) => {
                show(app);
                #[cfg(windows)]
                if retry(app, e.message) {
                    continue;
                }
            }
        }
        break;
    }
}

pub fn install(app: &mut App, host: &mut Host) -> tauri::Result<()> {
    #[cfg(windows)]
    let (available, enabled) = startup::configure(host);
    #[cfg(not(windows))]
    let (available, enabled) = (false, false);
    let open = MenuItem::with_id(app, "reopen", "打开 AXIS", true, None::<&str>)?;
    let login = CheckMenuItem::with_id(
        app,
        "login",
        "登录 Windows 时启动",
        available,
        enabled,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "完全退出", true, None::<&str>)?;
    app.manage(login.clone());
    let menu = Menu::with_items(app, &[&open, &login, &quit])?;
    TrayIconBuilder::with_id("axis")
        .icon(app.default_window_icon().expect("bundled icon").clone())
        .tooltip("AXIS")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "reopen" => act(app, "reopen"),
            "quit" => request_quit(app),
            "login" => {
                act(app, "login");
                if let Ok(host) = app.state::<Mutex<Host>>().lock() {
                    let _ = login.set_checked(host.login_enabled());
                    let _ = app.emit_to("main", "axis-login", host.login_enabled());
                }
            }
            _ => (),
        })
        .on_tray_icon_event(|icon, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                act(icon.app_handle(), "reopen");
            }
        })
        .build(app)?;
    Ok(())
}

pub fn window_event(window: &tauri::Window, event: &WindowEvent) {
    if window.label() == "main"
        && let WindowEvent::CloseRequested { api, .. } = event
    {
        api.prevent_close();
        act(window.app_handle(), "hide");
    }
}
