#![windows_subsystem = "windows"]

mod app;
mod shader_view;

use eframe::egui;
use eframe::egui_wgpu::{wgpu, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};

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

    let wgpu_setup = WgpuSetup::CreateNew(WgpuSetupCreateNew {
        power_preference: wgpu::PowerPreference::LowPower,
        ..Default::default()
    });

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("aether")
        .with_inner_size([app::COMPACT_WIDTH, app::WINDOW_HEIGHT])
        .with_min_inner_size([app::COMPACT_WIDTH, app::WINDOW_HEIGHT])
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(false);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        depth_buffer: 24,
        stencil_buffer: 0,
        persist_window: false,
        centered: true,
        wgpu_options: WgpuConfiguration {
            wgpu_setup,
            present_mode: wgpu::PresentMode::AutoVsync,
            ..Default::default()
        },
        ..Default::default()
    };

    eframe::run_native(
        "aether",
        options,
        Box::new(|cc| Ok(Box::new(app::AetherApp::new(cc)))),
    )
}
