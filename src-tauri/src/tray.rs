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

fn render_tray_icon(app: &AppHandle, state: &str) -> Option<Image<'static>> {
    let base = app.default_window_icon()?;
    let width = base.width();
    let height = base.height();
    let mut rgba = base.rgba().to_vec();

    let state_lc = state.trim().to_ascii_lowercase();
    if state_lc != "disconnected" && !state_lc.is_empty() && width >= 16 && height >= 16 {
        let (ar, ag, ab) = state_accent_rgb(&state_lc);
        let scale = width as f32 / 32.0;
        let cx = width as f32 - 5.5 * scale;
        let cy = height as f32 - 5.5 * scale;
        let outer_r = 5.2 * scale;
        let dot_r = 3.5 * scale;

        for y in 0..height {
            for x in 0..width {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let ring_cov = (outer_r + 0.5 - dist).clamp(0.0, 1.0);
                if ring_cov <= 0.0 {
                    continue;
                }
                let dot_cov = (dot_r + 0.5 - dist).clamp(0.0, 1.0);
                let idx = ((y * width + x) * 4) as usize;
                let base_r = rgba[idx] as f32;
                let base_g = rgba[idx + 1] as f32;
                let base_b = rgba[idx + 2] as f32;
                let base_a = rgba[idx + 3] as f32;

                // Dark obsidian cutout ring, then crisp state dot on top of real app-icon.png
                let r = base_r * (1.0 - ring_cov) + (6.0 * (1.0 - dot_cov) + ar as f32 * dot_cov) * ring_cov;
                let g = base_g * (1.0 - ring_cov) + (6.0 * (1.0 - dot_cov) + ag as f32 * dot_cov) * ring_cov;
                let b = base_b * (1.0 - ring_cov) + (8.0 * (1.0 - dot_cov) + ab as f32 * dot_cov) * ring_cov;
                let a = base_a.max(ring_cov * 255.0);

                rgba[idx] = r.clamp(0.0, 255.0).round() as u8;
                rgba[idx + 1] = g.clamp(0.0, 255.0).round() as u8;
                rgba[idx + 2] = b.clamp(0.0, 255.0).round() as u8;
                rgba[idx + 3] = a.clamp(0.0, 255.0).round() as u8;
            }
        }
    }

    Some(Image::new_owned(rgba, width, height))
}

#[tauri::command]
pub fn update_tray_state(app: AppHandle, state: String, tooltip: String) -> Result<(), String> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Err("Tray icon not initialized".to_string());
    };

    tray.set_tooltip(Some(tooltip.as_str()))
        .map_err(|e| format!("Failed to update tray tooltip: {e}"))?;

    if let Some(icon) = render_tray_icon(&app, &state) {
        tray.set_icon(Some(icon))
            .map_err(|e| format!("Failed to update tray icon: {e}"))?;
    }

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

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("Aether")
        .show_menu_on_left_click(false);
    if let Some(icon) = render_tray_icon(app, "disconnected") {
        builder = builder.icon(icon);
    }
    let builder = builder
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
