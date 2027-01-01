#![windows_subsystem = "windows"]

mod installer;
mod shader_view;

use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
    Vec2, ViewportCommand,
};
use eframe::egui_wgpu::{wgpu, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use installer::{
    can_write_dir, default_install_dir, detect_installed_location, detect_local_edition,
    schedule_self_delete, spawn_install, spawn_uninstall, Edition, InstallOptions, InstallPhase,
    InstallProgress, InstallScope, APP_VERSION,
};
use shader_view::{glass_paint_callback, register_glass_resources, GlassUniformParams};

const WIN_W: f32 = 820.0;
const WIN_H: f32 = 540.0;
const LEFT_W: f32 = 310.0;
const TITLEBAR_H: f32 = 40.0;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

const BG_CANVAS: Color32 = Color32::from_rgb(0x06, 0x06, 0x08);
const BG_PANEL: Color32 = Color32::from_rgb(0x09, 0x09, 0x0D);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF4, 0xF4, 0xF6);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA4);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x68, 0x68, 0x74);
const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(18, 18, 22, 18);
const OK_GREEN: Color32 = Color32::from_rgb(0x4E, 0xA8, 0x85);
const ERR_RED: Color32 = Color32::from_rgb(0xD0, 0x68, 0x68);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Select,
    Working,
    Done,
    Failed,
    UninstallConfirm,
}

fn edition_visual(edition: Edition) -> (f32, [f32; 3], Color32, &'static str, &'static str) {
    match edition {
        Edition::Web => (
            3.0, // Obsidian Knot (aether-tauri)
            [0.86, 0.91, 0.98],
            Color32::from_rgb(0xE8, 0xEE, 0xF5),
            "Full UX",
            "WebGL2 · Themes · Routing · QR",
        ),
        Edition::Rust => (
            7.0, // Mobius Glass (aether-rust)
            [0.49, 0.83, 0.99],
            Color32::from_rgb(0x7D, 0xD3, 0xFC),
            "Zero WebView2",
            "Pure Rust · OpenGL 3.3 · 9 Shaders",
        ),
        Edition::Lite => (
            5.0, // Glass Horizon (aether-lite)
            [0.31, 0.66, 0.52],
            Color32::from_rgb(0x4E, 0xA8, 0x85),
            "~3 MB RAM",
            "Pure Win32 · 0% GPU",
        ),
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let k = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        lerp(a.r() as f32, b.r() as f32, k) as u8,
        lerp(a.g() as f32, b.g() as f32, k) as u8,
        lerp(a.b() as f32, b.b() as f32, k) as u8,
        lerp(a.a() as f32, b.a() as f32, k) as u8,
    )
}

#[cfg(windows)]
fn apply_dwm_round_corners(frame: &eframe::Frame) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    if let Ok(handle) = frame.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
            let round: i32 = 2; // DWMWCP_ROUND
            let border: u32 = 0x0024_201E;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    33,
                    &round as *const i32 as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    34,
                    &border as *const u32 as *const _,
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }
}

struct InstallerApp {
    edition: Edition,
    scope: InstallScope,
    desktop_shortcut: bool,
    autostart: bool,
    launch_after: bool,
    uninstall_dir: Option<PathBuf>,
    view: ViewMode,
    progress: Arc<Mutex<InstallProgress>>,
    local_available: [bool; 3],

    // Animation state
    start_time: Instant,
    last_frame: Instant,
    dwm_applied: bool,
    pulse: f32,
    smooth_tint: [f32; 3],
    smooth_accent: Color32,
    card_anim: [f32; 3],
    smooth_progress: f32,
    pointer: [f32; 2],
    last_error: String,
    target_format: wgpu::TextureFormat,
    brand_icon: Option<egui::TextureHandle>,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_windows_fonts(&cc.egui_ctx);

        let mut selected = Edition::Web;
        let mut scope = InstallScope::PerUser;
        let mut is_uninstall = false;

        let args: Vec<String> = std::env::args().collect();
        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--uninstall" => is_uninstall = true,
                "--edition" => {
                    if let Some(val) = args.get(i + 1) {
                        if let Some(ed) = Edition::from_arg(val) {
                            selected = ed;
                        }
                        i += 1;
                    }
                }
                "--scope" => {
                    if let Some(val) = args.get(i + 1) {
                        if val.eq_ignore_ascii_case("machine") {
                            scope = InstallScope::Machine;
                        }
                        i += 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }

        let target_format = if let Some(rs) = cc.wgpu_render_state.as_ref() {
            register_glass_resources(rs, Some(DEPTH_FORMAT));
            rs.target_format
        } else {
            wgpu::TextureFormat::Bgra8UnormSrgb
        };

        // Configure crisp dark obsidian egui visuals
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = BG_CANVAS;
        visuals.panel_fill = BG_CANVAS;
        visuals.override_text_color = Some(TEXT_PRIMARY);
        cc.egui_ctx.set_visuals(visuals);

        let local_available = [
            detect_local_edition(Edition::Web).is_some(),
            detect_local_edition(Edition::Rust).is_some(),
            detect_local_edition(Edition::Lite).is_some(),
        ];

        let (_, init_tint, init_accent, _, _) = edition_visual(selected);
        let uninstall_dir = if is_uninstall {
            detect_installed_location()
        } else {
            None
        };

        let mut card_anim = [0.0; 3];
        card_anim[selected as usize] = 1.0;

        let brand_icon = image::load_from_memory(include_bytes!("../../../src-tauri/icons/128x128.png"))
            .ok()
            .map(|img| {
                let rgba = img.into_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                cc.egui_ctx.load_texture("aether-brand-icon", color_img, egui::TextureOptions::LINEAR)
            });

        Self {
            edition: selected,
            scope,
            desktop_shortcut: true,
            autostart: false,
            launch_after: true,
            uninstall_dir,
            view: if is_uninstall {
                ViewMode::UninstallConfirm
            } else {
                ViewMode::Select
            },
            progress: Arc::new(Mutex::new(InstallProgress::default())),
            local_available,
            start_time: Instant::now(),
            last_frame: Instant::now(),
            dwm_applied: false,
            pulse: 0.25,
            smooth_tint: init_tint,
            smooth_accent: init_accent,
            card_anim,
            smooth_progress: 0.0,
            pointer: [0.0, 0.0],
            last_error: String::new(),
            target_format,
            brand_icon,
        }
    }

    fn select_edition(&mut self, ed: Edition) {
        if self.edition != ed {
            self.edition = ed;
            self.pulse = 0.02; // trigger luminous glass shockwave!
        }
    }

    fn start_install(&mut self) {
        let dir = default_install_dir(self.scope);
        if self.scope == InstallScope::Machine && !can_write_dir(&dir) {
            // Relaunch elevated preserving edition & scope
            if let Ok(exe) = std::env::current_exe() {
                let args = format!("--edition {} --scope machine", self.edition.id());
                #[cfg(windows)]
                {
                    use std::os::windows::ffi::OsStrExt;
                    use windows_sys::Win32::UI::Shell::ShellExecuteW;
                    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
                    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
                    let file: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
                    let params: Vec<u16> = args.encode_utf16().chain(Some(0)).collect();
                    unsafe {
                        ShellExecuteW(
                            std::ptr::null_mut(),
                            verb.as_ptr(),
                            file.as_ptr(),
                            params.as_ptr(),
                            std::ptr::null(),
                            SW_SHOWNORMAL,
                        );
                    }
                }
                std::process::exit(0);
            }
        }

        self.view = ViewMode::Working;
        self.smooth_progress = 0.0;
        self.pulse = 0.02;
        if let Ok(mut g) = self.progress.lock() {
            *g = InstallProgress {
                phase: InstallPhase::Checking,
                percent: 0.0,
                status: format!("Preparing {}...", self.edition.name()),
                detail: String::new(),
                error: None,
                installed_exe: None,
                self_delete_dir: None,
                finished: false,
            };
        }

        let opts = InstallOptions {
            edition: self.edition,
            install_dir: dir,
            desktop_shortcut: self.desktop_shortcut,
            autostart: self.autostart,
        };
        spawn_install(opts, Arc::clone(&self.progress), std::ptr::null_mut());
    }

    fn start_uninstall(&mut self) {
        let dir = self
            .uninstall_dir
            .clone()
            .unwrap_or_else(|| default_install_dir(InstallScope::PerUser));
        self.view = ViewMode::Working;
        self.pulse = 0.02;
        spawn_uninstall(dir, Arc::clone(&self.progress), std::ptr::null_mut());
    }

    fn launch_installed(&self) {
        let dir = default_install_dir(self.scope);
        let exe = dir.join(self.edition.exe_name());
        if exe.is_file() {
            let _ = Command::new(&exe).spawn();
        } else if self.edition == Edition::Web {
            let alt = dir.join("aether.exe");
            if alt.is_file() {
                let _ = Command::new(&alt).spawn();
            }
        }
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if !self.dwm_applied {
            apply_dwm_round_corners(frame);
            self.dwm_applied = true;
        }

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;
        let elapsed = (now - self.start_time).as_secs_f32();

        // Smooth animation updates
        let (target_mode, target_tint, target_accent, _, _) = edition_visual(self.edition);
        let k = 1.0 - (-7.0 * dt).exp();
        self.smooth_tint[0] = lerp(self.smooth_tint[0], target_tint[0], k);
        self.smooth_tint[1] = lerp(self.smooth_tint[1], target_tint[1], k);
        self.smooth_tint[2] = lerp(self.smooth_tint[2], target_tint[2], k);
        self.smooth_accent = lerp_color(self.smooth_accent, target_accent, k);

        for (idx, ed) in Edition::ALL.iter().enumerate() {
            let target = if *ed == self.edition { 1.0 } else { 0.0 };
            self.card_anim[idx] = lerp(self.card_anim[idx], target, 1.0 - (-10.0 * dt).exp());
        }

        if self.pulse > 0.001 {
            self.pulse += dt * 0.92;
            if self.pulse >= 1.0 {
                self.pulse = 0.0;
            }
        }

        // Poll background installer progress
        let snap = self.progress.lock().map(|g| g.clone()).unwrap_or_default();
        if self.view == ViewMode::Working {
            self.smooth_progress = lerp(
                self.smooth_progress,
                (snap.percent / 100.0).clamp(0.0, 1.0),
                1.0 - (-8.0 * dt).exp(),
            );
            match snap.phase {
                InstallPhase::Done => {
                    self.view = ViewMode::Done;
                    self.pulse = 0.02;
                    self.smooth_progress = 1.0;
                }
                InstallPhase::Error => {
                    self.view = ViewMode::Failed;
                    self.last_error = snap
                        .error
                        .clone()
                        .unwrap_or_else(|| "Installation failed.".to_string());
                }
                _ => {}
            }
        }

        // Smooth pointer parallax inside window
        let mut target_ptr = [0.0f32, 0.0f32];
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            target_ptr[0] = ((pos.x / LEFT_W) * 2.0 - 1.0).clamp(-1.0, 1.0);
            target_ptr[1] = -((pos.y / WIN_H) * 2.0 - 1.0).clamp(-1.0, 1.0);
        }
        let pk = 1.0 - (-5.0 * dt).exp();
        self.pointer[0] = lerp(self.pointer[0], target_ptr[0], pk);
        self.pointer[1] = lerp(self.pointer[1], target_ptr[1], pk);

        // Request smooth 60 FPS for alive glass animation
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        let full_rect = ctx.screen_rect();
        let left_rect = Rect::from_min_size(full_rect.min, Vec2::new(LEFT_W, WIN_H));
        let right_rect = Rect::from_min_size(
            Pos2::new(full_rect.min.x + LEFT_W, full_rect.min.y),
            Vec2::new(WIN_W - LEFT_W, WIN_H),
        );

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_CANVAS))
            .show(ctx, |ui| {
                let painter = ui.painter();

                // Right subtle elevated panel + center hairline divider
                painter.rect_filled(right_rect, CornerRadius::ZERO, BG_PANEL);
                painter.line_segment(
                    [
                        Pos2::new(left_rect.max.x, full_rect.min.y),
                        Pos2::new(left_rect.max.x, full_rect.max.y),
                    ],
                    Stroke::new(1.0_f32, HAIRLINE),
                );

                // Live WGSL Transparent Blown-Glass Hero Sculpture on the left pane
                let params = GlassUniformParams {
                    time: elapsed * 0.72,
                    res_x: LEFT_W,
                    res_y: WIN_H,
                    state: if self.view == ViewMode::Working {
                        1.0
                    } else {
                        2.0
                    },
                    pointer_x: self.pointer[0],
                    pointer_y: self.pointer[1],
                    energy: if self.view == ViewMode::Done {
                        1.0
                    } else {
                        0.85
                    },
                    traffic: if self.view == ViewMode::Working {
                        0.65
                    } else {
                        0.22
                    },
                    pulse: self.pulse,
                    hero_mode: target_mode,
                    tint_color: self.smooth_tint,
                    tint_strength: 0.42,
                    brightness: 1.05,
                    is_light: 0.0,
                    speed: 1.0,
                    bg_color: [0.0235, 0.0235, 0.0314],
                };
                painter.add(glass_paint_callback(
                    left_rect,
                    params,
                    self.target_format,
                    Some(DEPTH_FORMAT),
                ));

                // Left pane brand header overlay (real app-icon.png + wordmark)
                let brand_x = if let Some(tex) = &self.brand_icon {
                    let icon_rect = Rect::from_min_size(
                        Pos2::new(left_rect.min.x + 24.0, left_rect.min.y + 13.0),
                        Vec2::new(22.0, 22.0),
                    );
                    painter.image(
                        tex.id(),
                        icon_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    left_rect.min.x + 53.0
                } else {
                    left_rect.min.x + 28.0
                };
                painter.text(
                    Pos2::new(brand_x, left_rect.min.y + 24.0),
                    Align2::LEFT_CENTER,
                    "aether",
                    FontId::proportional(15.5),
                    TEXT_PRIMARY,
                );
                painter.text(
                    Pos2::new(brand_x + 56.0, left_rect.min.y + 25.0),
                    Align2::LEFT_CENTER,
                    format!("v{APP_VERSION}"),
                    FontId::proportional(11.0),
                    TEXT_MUTED,
                );

                let (_, _, accent, ram_lbl, engine_lbl) = edition_visual(self.edition);
                painter.text(
                    Pos2::new(left_rect.min.x + 28.0, left_rect.max.y - 78.0),
                    Align2::LEFT_CENTER,
                    self.edition.name(),
                    FontId::proportional(19.0),
                    TEXT_PRIMARY,
                );
                painter.text(
                    Pos2::new(left_rect.min.x + 28.0, left_rect.max.y - 54.0),
                    Align2::LEFT_CENTER,
                    format!("{engine_lbl}  ·  {ram_lbl}"),
                    FontId::proportional(11.5),
                    self.smooth_accent,
                );
                // Subtle animated accent line under edition label
                let bar_w = 48.0 + 18.0 * (elapsed * 1.4).sin().abs();
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(left_rect.min.x + 28.0, left_rect.max.y - 36.0),
                        Vec2::new(bar_w, 2.0),
                    ),
                    CornerRadius::same(1),
                    accent.gamma_multiply(0.85),
                );

                // Draggable titlebar region (top 40px)
                let drag_rect = Rect::from_min_size(
                    full_rect.min,
                    Vec2::new(WIN_W - 88.0, TITLEBAR_H),
                );
                let drag_resp = ui.interact(drag_rect, egui::Id::new("title_drag"), Sense::drag());
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                // Minimal window control buttons (— and ×)
                let min_rect = Rect::from_min_size(
                    Pos2::new(full_rect.max.x - 74.0, full_rect.min.y + 8.0),
                    Vec2::new(28.0, 24.0),
                );
                let close_rect = Rect::from_min_size(
                    Pos2::new(full_rect.max.x - 40.0, full_rect.min.y + 8.0),
                    Vec2::new(28.0, 24.0),
                );
                let min_resp = ui.interact(min_rect, egui::Id::new("win_min"), Sense::click());
                if min_resp.hovered() {
                    painter.rect_filled(min_rect, CornerRadius::same(6), Color32::from_white_alpha(14));
                }
                painter.line_segment(
                    [
                        Pos2::new(min_rect.center().x - 5.0, min_rect.center().y),
                        Pos2::new(min_rect.center().x + 5.0, min_rect.center().y),
                    ],
                    Stroke::new(1.2_f32, if min_resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                );
                if min_resp.clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }

                let close_resp = ui.interact(close_rect, egui::Id::new("win_close"), Sense::click());
                if close_resp.hovered() {
                    painter.rect_filled(close_rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(192, 80, 80, 55));
                }
                let cc = close_rect.center();
                let cs = Stroke::new(1.2_f32, if close_resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY });
                painter.line_segment([Pos2::new(cc.x - 4.0, cc.y - 4.0), Pos2::new(cc.x + 4.0, cc.y + 4.0)], cs);
                painter.line_segment([Pos2::new(cc.x + 4.0, cc.y - 4.0), Pos2::new(cc.x - 4.0, cc.y + 4.0)], cs);
                if close_resp.clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }

                // Right pane content area
                let content_rect = Rect::from_min_max(
                    Pos2::new(right_rect.min.x + 34.0, right_rect.min.y + 52.0),
                    Pos2::new(right_rect.max.x - 34.0, right_rect.max.y - 26.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                    match self.view {
                        ViewMode::Select => self.render_select(ui),
                        ViewMode::Working => self.render_working(ui, &snap, elapsed),
                        ViewMode::Done => self.render_done(ui, ctx),
                        ViewMode::Failed => self.render_failed(ui),
                        ViewMode::UninstallConfirm => self.render_uninstall(ui, ctx),
                    }
                });
            });
    }
}

impl InstallerApp {
    fn render_select(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Choose your edition")
                .size(21.0)
                .color(TEXT_PRIMARY),
        );
        ui.add_space(5.0);
        ui.label(
            egui::RichText::new("All three editions share the same servers, subscriptions & routing.")
                .size(11.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(16.0);

        // 3 Animated Edition Cards (aether-tauri, aether-rust, aether-lite)
        let editions = Edition::ALL;
        for (idx, ed) in editions.into_iter().enumerate() {
            let anim = self.card_anim[idx];
            let (_, _, accent, _, _) = edition_visual(ed);
            let card_h = 72.0;
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), card_h),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.select_edition(ed);
            }

            let hover_t = if resp.hovered() { 1.0 } else { 0.0 };
            let fill = lerp_color(
                Color32::from_rgba_premultiplied(12, 12, 16, 120),
                Color32::from_rgba_premultiplied(24, 26, 34, 200),
                (anim * 0.85 + hover_t * 0.35).min(1.0),
            );
            let border = lerp_color(
                Color32::from_white_alpha(18 + (hover_t * 22.0) as u8),
                accent.gamma_multiply(0.75),
                anim,
            );

            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(11), fill);
            p.rect_stroke(
                rect,
                CornerRadius::same(11),
                Stroke::new(if anim > 0.3 { 1.25_f32 } else { 1.0_f32 }, border),
                StrokeKind::Inside,
            );

            // Animated indicator dot on left
            let dot_c = Pos2::new(rect.min.x + 22.0, rect.min.y + 30.0);
            if anim > 0.05 {
                p.circle_filled(dot_c, 7.5 * anim, accent.gamma_multiply(0.16 * anim));
            }
            p.circle_filled(
                dot_c,
                3.5 + anim * 1.0,
                lerp_color(Color32::from_rgb(0x4E, 0x4E, 0x5A), accent, anim),
            );

            p.text(
                Pos2::new(rect.min.x + 38.0, rect.min.y + 30.0),
                Align2::LEFT_CENTER,
                ed.name(),
                FontId::proportional(15.0),
                lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, (anim + hover_t * 0.5).min(1.0)),
            );

            // Badge right
            let badge_txt = if self.local_available[idx] {
                format!("{}  ·  Local", ed.badge())
            } else {
                ed.badge().to_string()
            };
            p.text(
                Pos2::new(rect.max.x - 18.0, rect.min.y + 30.0),
                Align2::RIGHT_CENTER,
                badge_txt,
                FontId::proportional(10.5),
                lerp_color(TEXT_MUTED, accent, anim * 0.7),
            );

            p.text(
                Pos2::new(rect.min.x + 38.0, rect.min.y + 58.0),
                Align2::LEFT_CENTER,
                ed.description(),
                FontId::proportional(11.5),
                TEXT_MUTED,
            );

            ui.add_space(14.0);
        }

        ui.add_space(14.0);
        // Install scope row
        ui.horizontal(|ui| {
            let dir = default_install_dir(self.scope);
            ui.label(
                egui::RichText::new(dir.to_string_lossy().to_string())
                    .size(10.5)
                    .color(TEXT_MUTED)
                    .monospace(),
            );
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let toggle_lbl = match self.scope {
                    InstallScope::PerUser => "Per-User",
                    InstallScope::Machine => "Program Files",
                };
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(toggle_lbl).size(11.0).color(TEXT_SECONDARY),
                        )
                        .fill(Color32::from_white_alpha(10))
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(22)))
                        .corner_radius(CornerRadius::same(6)),
                    )
                    .clicked()
                {
                    self.scope = match self.scope {
                        InstallScope::PerUser => InstallScope::Machine,
                        InstallScope::Machine => InstallScope::PerUser,
                    };
                }
            });
        });

        ui.add_space(10.0);
        let accent = self.smooth_accent;
        ui.horizontal(|ui| {
            draw_checkbox(ui, "Desktop shortcut", &mut self.desktop_shortcut, accent);
            ui.add_space(14.0);
            draw_checkbox(ui, "Autostart", &mut self.autostart, accent);
            ui.add_space(14.0);
            draw_checkbox(ui, "Launch after", &mut self.launch_after, accent);
        });

        ui.add_space(22.0);
        // Primary Install Button
        let btn_w = ui.available_width();
        let (btn_rect, btn_resp) =
            ui.allocate_exact_size(Vec2::new(btn_w, 44.0), Sense::click());
        if btn_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let accent = self.smooth_accent;
        let fill = if btn_resp.hovered() {
            lerp_color(accent, Color32::WHITE, 0.16)
        } else {
            accent
        };
        let p = ui.painter();
        p.rect_filled(btn_rect, CornerRadius::same(10), fill);
        p.text(
            btn_rect.center(),
            Align2::CENTER_CENTER,
            format!("Install {}", self.edition.name()),
            FontId::proportional(13.5),
            BG_CANVAS,
        );
        if btn_resp.clicked() {
            self.start_install();
        }
    }

    fn render_working(&self, ui: &mut egui::Ui, snap: &InstallProgress, elapsed: f32) {
        ui.add_space(100.0);
        ui.label(
            egui::RichText::new(format!("Installing {}", self.edition.name()))
                .size(20.0)
                .color(TEXT_PRIMARY),
        );
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(&snap.status)
                .size(12.5)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(26.0);

        let bar_w = ui.available_width();
        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(bar_rect, CornerRadius::same(3), Color32::from_white_alpha(18));

        if self.smooth_progress > 0.01 {
            let fw = (bar_w * self.smooth_progress).max(6.0);
            let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(fw, 6.0));
            p.rect_filled(fill_rect, CornerRadius::same(3), self.smooth_accent);
        } else {
            // Smooth shimmering indeterminate bar
            let seg_w = bar_w * 0.28;
            let t = (elapsed * 0.9) % 1.0;
            let sx = bar_rect.min.x - seg_w + (bar_w + seg_w) * t;
            let clamped_min = sx.max(bar_rect.min.x);
            let clamped_max = (sx + seg_w).min(bar_rect.max.x);
            if clamped_max > clamped_min {
                p.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(clamped_min, bar_rect.min.y),
                        Pos2::new(clamped_max, bar_rect.max.y),
                    ),
                    CornerRadius::same(3),
                    self.smooth_accent.gamma_multiply(0.85),
                );
            }
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&snap.detail).size(11.0).color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if self.smooth_progress > 0.01 {
                    ui.label(
                        egui::RichText::new(format!("{:.0}%", self.smooth_progress * 100.0))
                            .size(11.5)
                            .color(self.smooth_accent)
                            .monospace(),
                    );
                }
            });
        });
    }

    fn render_done(&self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(110.0);
        let (dot_r, _) = ui.allocate_exact_size(Vec2::new(40.0, 40.0), Sense::hover());
        {
            let p = ui.painter();
            let c = dot_r.center();
            p.circle_filled(c, 18.0, OK_GREEN.gamma_multiply(0.16));
            p.circle_stroke(c, 18.0, Stroke::new(1.2_f32, OK_GREEN.gamma_multiply(0.75)));
            p.line_segment([Pos2::new(c.x - 6.0, c.y), Pos2::new(c.x - 1.5, c.y + 4.5)], Stroke::new(2.0_f32, OK_GREEN));
            p.line_segment([Pos2::new(c.x - 1.5, c.y + 4.5), Pos2::new(c.x + 7.0, c.y - 5.0)], Stroke::new(2.0_f32, OK_GREEN));
        }

        ui.add_space(16.0);
        ui.label(
            egui::RichText::new(format!("{} is ready", self.edition.name()))
                .size(21.0)
                .color(TEXT_PRIMARY),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Shortcuts and uninstaller registered cleanly.")
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(30.0);

        let (btn_rect, btn_resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
        if btn_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let p = ui.painter();
        p.rect_filled(
            btn_rect,
            CornerRadius::same(10),
            if btn_resp.hovered() { Color32::WHITE } else { TEXT_PRIMARY },
        );
        p.text(
            btn_rect.center(),
            Align2::CENTER_CENTER,
            if self.launch_after {
                format!("Launch {}", self.edition.name())
            } else {
                "Close".to_string()
            },
            FontId::proportional(13.5),
            BG_CANVAS,
        );
        if btn_resp.clicked() {
            if self.launch_after {
                self.launch_installed();
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn render_failed(&mut self, ui: &mut egui::Ui) {
        ui.add_space(110.0);
        ui.label(egui::RichText::new("Installation failed").size(20.0).color(ERR_RED));
        ui.add_space(10.0);
        ui.label(egui::RichText::new(&self.last_error).size(12.0).color(TEXT_SECONDARY));
        ui.add_space(26.0);
        if ui
            .add_sized(
                [140.0, 38.0],
                egui::Button::new(egui::RichText::new("Back").color(TEXT_PRIMARY))
                    .fill(Color32::from_white_alpha(16))
                    .corner_radius(CornerRadius::same(8)),
            )
            .clicked()
        {
            self.view = ViewMode::Select;
        }
    }

    fn render_uninstall(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(110.0);
        ui.label(egui::RichText::new("Uninstall Aether").size(21.0).color(TEXT_PRIMARY));
        ui.add_space(8.0);
        let path_str = self
            .uninstall_dir
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| default_install_dir(InstallScope::PerUser).to_string_lossy().to_string());
        ui.label(egui::RichText::new(format!("Removes app files & shortcuts from {path_str}")).size(11.5).color(TEXT_MUTED));
        ui.add_space(28.0);
        ui.horizontal(|ui| {
            if ui
                .add_sized(
                    [150.0, 40.0],
                    egui::Button::new(egui::RichText::new("Uninstall").color(TEXT_PRIMARY))
                        .fill(ERR_RED.gamma_multiply(0.85))
                        .corner_radius(CornerRadius::same(9)),
                )
                .clicked()
            {
                if let Some(dir) = self.uninstall_dir.clone() {
                    schedule_self_delete(&dir);
                }
                self.start_uninstall();
            }
            ui.add_space(10.0);
            if ui
                .add_sized(
                    [110.0, 40.0],
                    egui::Button::new(egui::RichText::new("Cancel").color(TEXT_SECONDARY))
                        .fill(Color32::from_white_alpha(12))
                        .corner_radius(CornerRadius::same(9)),
                )
                .clicked()
            {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        });
    }
}

fn draw_checkbox(ui: &mut egui::Ui, label: &str, value: &mut bool, accent: Color32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(124.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *value = !*value;
    }
    let box_rect = Rect::from_min_size(
        Pos2::new(rect.min.x, rect.center().y - 7.0),
        Vec2::new(14.0, 14.0),
    );
    let p = ui.painter();
    if *value {
        p.rect_filled(box_rect, CornerRadius::same(4), accent);
        let c = box_rect.center();
        p.line_segment([Pos2::new(c.x - 3.5, c.y), Pos2::new(c.x - 1.0, c.y + 2.8)], Stroke::new(1.5_f32, BG_CANVAS));
        p.line_segment([Pos2::new(c.x - 1.0, c.y + 2.8), Pos2::new(c.x + 3.8, c.y - 2.8)], Stroke::new(1.5_f32, BG_CANVAS));
    } else {
        p.rect_stroke(
            box_rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, Color32::from_white_alpha(if resp.hovered() { 90 } else { 42 })),
            StrokeKind::Inside,
        );
    }
    p.text(
        Pos2::new(box_rect.max.x + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        if *value { TEXT_PRIMARY } else { TEXT_SECONDARY },
    );
}

fn setup_windows_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let read_win_font = |name: &str| -> Option<egui::FontData> {
        let path = format!(r"C:\Windows\Fonts\{name}");
        std::fs::read(&path).ok().map(egui::FontData::from_owned)
    };
    if let Some(segoe) = read_win_font("segoeui.ttf") {
        fonts.font_data.insert("segoe_ui".to_owned(), Arc::new(segoe));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
    }
    if let Some(consolas) = read_win_font("consola.ttf") {
        fonts.font_data.insert("consolas".to_owned(), Arc::new(consolas));
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }
    ctx.set_fonts(fonts);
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
    let wgpu_setup = WgpuSetup::CreateNew(WgpuSetupCreateNew {
        power_preference: wgpu::PowerPreference::LowPower,
        ..Default::default()
    });

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Aether Setup")
        .with_inner_size([WIN_W, WIN_H])
        .with_min_inner_size([WIN_W, WIN_H])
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
        "Aether Setup",
        options,
        Box::new(|cc| Ok(Box::new(InstallerApp::new(cc)))),
    )
}
