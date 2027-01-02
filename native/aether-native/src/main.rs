#![windows_subsystem = "windows"]

mod app;
mod app_icons;
mod features_ui;
mod file_dialog;
mod hud_overlay;
mod qr_screen;
mod shader_view;
mod share_bundle;
mod tray;

use eframe::egui;

fn install_crash_logger() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let path = std::path::PathBuf::from(local)
                .join("app.aether.vpn")
                .join("native-crash.log");
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            let _ = std::fs::write(&path, format!("{info}\n"));
        }
        prev(info);
    }));
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../../src-tauri/icons/128x128.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    install_crash_logger();

    if std::env::args().any(|a| a == "--elevated-relaunch") {
        std::thread::sleep(std::time::Duration::from_millis(900));
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("aether")
        .with_inner_size([app::COMPACT_WIDTH, app::WINDOW_HEIGHT])
        .with_min_inner_size([app::COMPACT_WIDTH, app::WINDOW_HEIGHT])
        .with_decorations(false)
        .with_resizable(true)
        .with_transparent(false);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        depth_buffer: 24,
        stencil_buffer: 0,
        multisampling: 4,
        persist_window: false,
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "aether",
        options,
        Box::new(|cc| Ok(Box::new(app::AetherApp::new(cc)))),
    )
}
