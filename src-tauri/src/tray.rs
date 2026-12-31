use crate::sidecar::SidecarManager;
use crate::sysproxy::{emergency_disable_sync, SysProxyManager};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

pub const TRAY_ID: &str = "main-tray";
pub const TRAY_TOGGLE_CONNECTION_EVENT: &str = "aether://tray-toggle-connection";
pub const TRAY_AUTO_BEST_EVENT: &str = "aether://tray-auto-best";
pub const TRAY_MINI_PILL_EVENT: &str = "aether://tray-mini-pill";
pub const TRAY_PAUSE_EVENT: &str = "aether://tray-pause";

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

fn state_accent_rgb(state: &str) -> (u8, u8, u8) {
    match state.trim().to_ascii_lowercase().as_str() {
        "connected" => (104, 211, 145),    // pearl/emerald dot
        "connecting" => (210, 218, 232),   // silver/ice
        "error" => (192, 108, 108),        // muted crimson #C06C6C
        "paused" => (196, 155, 95),        // amber #C49B5F
        _ => (110, 110, 120),              // muted steel #6E6E78
    }
}

fn render_tray_icon(state: &str) -> Image<'static> {
    const SIZE: u32 = 32;
    let center = (SIZE as f32 - 1.0) / 2.0;
    let (ar, ag, ab) = state_accent_rgb(state);
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];

    // Obsidian base (#0C0C10)
    let bg = (12.0f32, 12.0f32, 16.0f32);
    let outer_r = 14.2f32;
    let ring_r = 9.4f32;
    let ring_half_w = 1.55f32;
    let dot_r = 3.2f32;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();

            // Anti-aliased obsidian circle mask
            let base_alpha = ((outer_r + 0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            if base_alpha == 0 {
                continue;
            }

            // Ring & center status dot coverage
            let ring_cov = (ring_half_w + 0.6 - (dist - ring_r).abs()).clamp(0.0, 1.0);
            let dot_cov = (dot_r + 0.5 - dist).clamp(0.0, 1.0);
            let accent_cov = ring_cov.max(dot_cov);

            // Subtle pearl outer hairline rim for contrast on dark taskbars
            let rim_cov = (0.75 - (dist - (outer_r - 0.6)).abs()).clamp(0.0, 1.0) * 0.28;

            let r = bg.0 * (1.0 - accent_cov) + ar as f32 * accent_cov + 220.0 * rim_cov;
            let g = bg.1 * (1.0 - accent_cov) + ag as f32 * accent_cov + 220.0 * rim_cov;
            let b = bg.2 * (1.0 - accent_cov) + ab as f32 * accent_cov + 230.0 * rim_cov;

            let idx = ((y * SIZE + x) * 4) as usize;
            rgba[idx] = r.clamp(0.0, 255.0).round() as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0).round() as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0).round() as u8;
            rgba[idx + 3] = base_alpha;
        }
    }

    Image::new_owned(rgba, SIZE, SIZE)
}

#[tauri::command]
pub fn update_tray_state(app: AppHandle, state: String, tooltip: String) -> Result<(), String> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Err("Tray icon not initialized".to_string());
    };

    tray.set_tooltip(Some(tooltip.as_str()))
        .map_err(|e| format!("Failed to update tray tooltip: {e}"))?;

    let icon = render_tray_icon(&state);
    tray.set_icon(Some(icon))
        .map_err(|e| format!("Failed to update tray icon: {e}"))?;

    Ok(())
}

pub fn init_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show / Hide Aether", true, None::<&str>)?;
    let mini_pill_item = MenuItem::with_id(app, "mini_pill", "Mini Pill", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let toggle_item =
        MenuItem::with_id(app, "toggle_conn", "Connect / Disconnect", true, None::<&str>)?;
    let auto_best_item = MenuItem::with_id(app, "auto_best", "Auto Best", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let pause_5_item = MenuItem::with_id(app, "pause_5", "Pause 5 min", true, None::<&str>)?;
    let pause_15_item = MenuItem::with_id(app, "pause_15", "Pause 15 min", true, None::<&str>)?;
    let pause_60_item = MenuItem::with_id(app, "pause_60", "Pause 60 min", true, None::<&str>)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show_item,
            &mini_pill_item,
            &sep1,
            &toggle_item,
            &auto_best_item,
            &sep2,
            &pause_5_item,
            &pause_15_item,
            &pause_60_item,
            &sep3,
            &quit_item,
        ],
    )?;

    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("Aether")
        .icon(render_tray_icon("disconnected"))
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                toggle_main_window(app);
            }
            "mini_pill" => {
                let _ = app.emit(TRAY_MINI_PILL_EVENT, ());
            }
            "toggle_conn" => {
                let _ = app.emit(TRAY_TOGGLE_CONNECTION_EVENT, ());
            }
            "auto_best" => {
                let _ = app.emit(TRAY_AUTO_BEST_EVENT, ());
            }
            "pause_5" => {
                let _ = app.emit(TRAY_PAUSE_EVENT, 5u32);
            }
            "pause_15" => {
                let _ = app.emit(TRAY_PAUSE_EVENT, 15u32);
            }
            "pause_60" => {
                let _ = app.emit(TRAY_PAUSE_EVENT, 60u32);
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

    builder.build(app)?;
    Ok(())
}
