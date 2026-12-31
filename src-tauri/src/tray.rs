use crate::sidecar::SidecarManager;
use crate::sysproxy::{emergency_disable_sync, SysProxyManager};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

pub const TRAY_TOGGLE_CONNECTION_EVENT: &str = "aether://tray-toggle-connection";

pub fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);

        if visible && !minimized {
            let _ = window.hide();
        } else {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

pub fn handle_window_close(window: &WebviewWindow) {
    let _ = window.hide();
}

pub fn init_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show / Hide Aether", true, None::<&str>)?;
    let toggle_item =
        MenuItem::with_id(app, "toggle_conn", "Connect / Disconnect", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &toggle_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("Aether")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                toggle_main_window(app);
            }
            "toggle_conn" => {
                let _ = app.emit(TRAY_TOGGLE_CONNECTION_EVENT, ());
            }
            "quit" => {
                if let Some(sysproxy) = app.try_state::<SysProxyManager>() {
                    let _ = sysproxy.disable();
                } else {
                    emergency_disable_sync();
                }

                if let Some(sidecar) = app.try_state::<SidecarManager>() {
                    let manager = sidecar.inner().clone();
                    tauri::async_runtime::block_on(manager.shutdown());
                }

                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}
