#![windows_subsystem = "windows"]

mod app;
mod shader_view;

use eframe::egui;
use eframe::egui_wgpu::{wgpu, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};

fn main() -> eframe::Result<()> {
    let wgpu_setup = WgpuSetup::CreateNew(WgpuSetupCreateNew {
        power_preference: wgpu::PowerPreference::LowPower,
        ..Default::default()
    });

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("aether")
            .with_inner_size([app::COMPACT_WIDTH, app::WINDOW_HEIGHT])
            .with_min_inner_size([app::COMPACT_WIDTH, app::WINDOW_HEIGHT])
            .with_decorations(false)
            .with_resizable(false)
            .with_transparent(false),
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
