use crate::shader_view::{self, GlassUniformParams};
use aether_core::{elevation, AetherEngine, EngineSnapshot, SimpleProfile, SimpleRoute};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Layout, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2, ViewportCommand,
};
use eframe::egui_wgpu::wgpu;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const COMPACT_WIDTH: f32 = 380.0;
pub const EXPANDED_WIDTH: f32 = 980.0;
pub const PRO_WIDTH: f32 = 600.0;
pub const WINDOW_HEIGHT: f32 = 580.0;

const TITLEBAR_HEIGHT: f32 = 38.0;
const FOOTER_HEIGHT: f32 = 28.0;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

// -----------------------------------------------------------------------------
// Theme & Visual Presets
// -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ThemePalette {
    id: &'static str,
    label: &'static str,
    bg_canvas: Color32,
    bg_elevated: Color32,
    bg_studio: Color32,
    is_light: bool,
    surface_glass: Color32,
    surface_hover: Color32,
    surface_active: Color32,
    border_hairline: Color32,
    border_rim: Color32,
    border_rim_bright: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    text_dim: Color32,
    status_low: Color32,
    status_mid: Color32,
    status_high: Color32,
    status_idle: Color32,
}

const THEMES: [ThemePalette; 5] = [
    ThemePalette {
        id: "obsidian",
        label: "Obsidian",
        bg_canvas: Color32::from_rgb(0x06, 0x06, 0x08),
        bg_elevated: Color32::from_rgb(0x0B, 0x0B, 0x0F),
        bg_studio: Color32::from_rgb(0x0B, 0x0B, 0x0E),
        is_light: false,
        surface_glass: Color32::from_rgba_premultiplied(8, 8, 8, 8),
        surface_hover: Color32::from_rgba_premultiplied(15, 15, 15, 15),
        surface_active: Color32::from_rgba_premultiplied(22, 22, 22, 22),
        border_hairline: Color32::from_rgba_premultiplied(16, 16, 16, 16),
        border_rim: Color32::from_rgba_premultiplied(32, 32, 32, 32),
        border_rim_bright: Color32::from_rgba_premultiplied(72, 72, 72, 72),
        text_primary: Color32::from_rgb(0xF4, 0xF4, 0xF6),
        text_secondary: Color32::from_rgb(0x9A, 0x9A, 0xA4),
        text_muted: Color32::from_rgb(0x6E, 0x6E, 0x78),
        text_dim: Color32::from_rgb(0x4E, 0x4E, 0x58),
        status_low: Color32::from_rgb(0x4E, 0xA8, 0x85),
        status_mid: Color32::from_rgb(0xC4, 0x9B, 0x5F),
        status_high: Color32::from_rgb(0xC0, 0x6C, 0x6C),
        status_idle: Color32::from_rgb(0x5E, 0x5E, 0x68),
    },
    ThemePalette {
        id: "midnight",
        label: "Midnight",
        bg_canvas: Color32::from_rgb(0x05, 0x08, 0x11),
        bg_elevated: Color32::from_rgb(0x0A, 0x10, 0x20),
        bg_studio: Color32::from_rgb(0x08, 0x0C, 0x17),
        is_light: false,
        surface_glass: Color32::from_rgba_premultiplied(8, 10, 14, 10),
        surface_hover: Color32::from_rgba_premultiplied(14, 17, 24, 17),
        surface_active: Color32::from_rgba_premultiplied(20, 24, 34, 24),
        border_hairline: Color32::from_rgba_premultiplied(16, 18, 24, 18),
        border_rim: Color32::from_rgba_premultiplied(30, 34, 44, 34),
        border_rim_bright: Color32::from_rgba_premultiplied(68, 76, 92, 74),
        text_primary: Color32::from_rgb(0xF2, 0xF5, 0xFA),
        text_secondary: Color32::from_rgb(0x93, 0x9D, 0xB2),
        text_muted: Color32::from_rgb(0x63, 0x6D, 0x82),
        text_dim: Color32::from_rgb(0x45, 0x4E, 0x62),
        status_low: Color32::from_rgb(0x4E, 0xA8, 0x85),
        status_mid: Color32::from_rgb(0xC4, 0x9B, 0x5F),
        status_high: Color32::from_rgb(0xC0, 0x6C, 0x6C),
        status_idle: Color32::from_rgb(0x55, 0x5F, 0x73),
    },
    ThemePalette {
        id: "graphite",
        label: "Graphite",
        bg_canvas: Color32::from_rgb(0x0E, 0x0F, 0x12),
        bg_elevated: Color32::from_rgb(0x16, 0x18, 0x1D),
        bg_studio: Color32::from_rgb(0x12, 0x13, 0x18),
        is_light: false,
        surface_glass: Color32::from_rgba_premultiplied(10, 10, 12, 10),
        surface_hover: Color32::from_rgba_premultiplied(17, 17, 20, 17),
        surface_active: Color32::from_rgba_premultiplied(24, 24, 28, 24),
        border_hairline: Color32::from_rgba_premultiplied(18, 18, 22, 18),
        border_rim: Color32::from_rgba_premultiplied(36, 36, 40, 36),
        border_rim_bright: Color32::from_rgba_premultiplied(78, 78, 84, 78),
        text_primary: Color32::from_rgb(0xF3, 0xF4, 0xF6),
        text_secondary: Color32::from_rgb(0x9E, 0xA1, 0xAA),
        text_muted: Color32::from_rgb(0x70, 0x73, 0x7C),
        text_dim: Color32::from_rgb(0x52, 0x55, 0x5E),
        status_low: Color32::from_rgb(0x4E, 0xA8, 0x85),
        status_mid: Color32::from_rgb(0xC4, 0x9B, 0x5F),
        status_high: Color32::from_rgb(0xC0, 0x6C, 0x6C),
        status_idle: Color32::from_rgb(0x62, 0x65, 0x6E),
    },
    ThemePalette {
        id: "espresso",
        label: "Espresso",
        bg_canvas: Color32::from_rgb(0x0C, 0x09, 0x08),
        bg_elevated: Color32::from_rgb(0x15, 0x11, 0x0F),
        bg_studio: Color32::from_rgb(0x11, 0x0D, 0x0B),
        is_light: false,
        surface_glass: Color32::from_rgba_premultiplied(12, 10, 9, 10),
        surface_hover: Color32::from_rgba_premultiplied(19, 16, 14, 17),
        surface_active: Color32::from_rgba_premultiplied(26, 22, 19, 24),
        border_hairline: Color32::from_rgba_premultiplied(20, 17, 15, 18),
        border_rim: Color32::from_rgba_premultiplied(38, 32, 28, 36),
        border_rim_bright: Color32::from_rgba_premultiplied(80, 68, 60, 74),
        text_primary: Color32::from_rgb(0xF6, 0xF2, 0xEE),
        text_secondary: Color32::from_rgb(0xA6, 0x99, 0x90),
        text_muted: Color32::from_rgb(0x76, 0x6A, 0x62),
        text_dim: Color32::from_rgb(0x56, 0x4C, 0x46),
        status_low: Color32::from_rgb(0x4E, 0xA8, 0x85),
        status_mid: Color32::from_rgb(0xC8, 0x9C, 0x5E),
        status_high: Color32::from_rgb(0xC2, 0x6B, 0x65),
        status_idle: Color32::from_rgb(0x66, 0x5C, 0x55),
    },
    ThemePalette {
        id: "frost",
        label: "Nordic Frost",
        bg_canvas: Color32::from_rgb(0xF3, 0xF4, 0xF7),
        bg_elevated: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        bg_studio: Color32::from_rgb(0xE6, 0xE8, 0xEE),
        is_light: true,
        surface_glass: Color32::from_rgba_premultiplied(1, 1, 1, 10),
        surface_hover: Color32::from_rgba_premultiplied(1, 1, 2, 18),
        surface_active: Color32::from_rgba_premultiplied(2, 2, 3, 26),
        border_hairline: Color32::from_rgba_premultiplied(1, 2, 2, 22),
        border_rim: Color32::from_rgba_premultiplied(2, 3, 5, 42),
        border_rim_bright: Color32::from_rgba_premultiplied(4, 5, 8, 76),
        text_primary: Color32::from_rgb(0x12, 0x13, 0x18),
        text_secondary: Color32::from_rgb(0x43, 0x46, 0x52),
        text_muted: Color32::from_rgb(0x63, 0x67, 0x75),
        text_dim: Color32::from_rgb(0x86, 0x8A, 0x98),
        status_low: Color32::from_rgb(0x25, 0x7D, 0x5D),
        status_mid: Color32::from_rgb(0x9E, 0x73, 0x28),
        status_high: Color32::from_rgb(0xB2, 0x43, 0x43),
        status_idle: Color32::from_rgb(0x96, 0x9A, 0xA6),
    },
];

#[derive(Clone, Copy)]
struct HeroModeOption {
    mode: i32,
    label: &'static str,
    subtitle: &'static str,
}

const HERO_MODES: [HeroModeOption; 10] = [
    HeroModeOption {
        mode: 0,
        label: "Liquid Glass",
        subtitle: "Blown borosilicate ribbon",
    },
    HeroModeOption {
        mode: 1,
        label: "Chrome Silk",
        subtitle: "Liquid mercury mirror band",
    },
    HeroModeOption {
        mode: 2,
        label: "Prism Crystal",
        subtitle: "Spectral dispersion ribbon",
    },
    HeroModeOption {
        mode: 3,
        label: "Obsidian Knot",
        subtitle: "Floating 3D glass trefoil",
    },
    HeroModeOption {
        mode: 4,
        label: "Orbital Rings",
        subtitle: "Concentric gyro rings",
    },
    HeroModeOption {
        mode: 5,
        label: "Glass Horizon",
        subtitle: "Minimal curved wave",
    },
    HeroModeOption {
        mode: 6,
        label: "Liquid Lens",
        subtitle: "Biconvex optical lens",
    },
    HeroModeOption {
        mode: 7,
        label: "Mobius Glass",
        subtitle: "Half-twist glass loop",
    },
    HeroModeOption {
        mode: 8,
        label: "Traffic Aurora",
        subtitle: "Reactive glass arcs",
    },
    HeroModeOption {
        mode: -1,
        label: "Minimal Off",
        subtitle: "Pure canvas, 0% GPU",
    },
];

#[derive(Clone, Copy)]
struct ColorSwatch {
    label: &'static str,
    hex: &'static str,
}

const TINT_SWATCHES: [ColorSwatch; 8] = [
    ColorSwatch {
        label: "Pearl",
        hex: "#F5F7FA",
    },
    ColorSwatch {
        label: "Glass Ice",
        hex: "#BFE6F2",
    },
    ColorSwatch {
        label: "Cyan",
        hex: "#7DD3FC",
    },
    ColorSwatch {
        label: "Emerald",
        hex: "#4EA885",
    },
    ColorSwatch {
        label: "Cobalt",
        hex: "#60A5FA",
    },
    ColorSwatch {
        label: "Amethyst",
        hex: "#A78BFA",
    },
    ColorSwatch {
        label: "Amber",
        hex: "#F5B971",
    },
    ColorSwatch {
        label: "Rose",
        hex: "#F472B6",
    },
];

// -----------------------------------------------------------------------------
// Persisted Native Theme Config
// -----------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct NativeThemeConfig {
    theme_id: String,
    hero_mode: i32,
    tint_hex: String,
    tint_strength: f32,
    brightness: f32,
    speed: f32,
    favorites: Vec<i64>,
}

impl Default for NativeThemeConfig {
    fn default() -> Self {
        Self {
            theme_id: "obsidian".to_string(),
            hero_mode: 0,
            tint_hex: "#BFE6F2".to_string(),
            tint_strength: 0.18,
            brightness: 1.0,
            speed: 1.0,
            favorites: Vec::new(),
        }
    }
}

impl NativeThemeConfig {
    fn path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("app.aether.vpn").join("native-theme.json")
    }

    fn load() -> Self {
        let path = Self::path();
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut cfg: Self = serde_json::from_str(&raw).unwrap_or_default();
        cfg.sanitize();
        cfg
    }

    fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    fn sanitize(&mut self) {
        if !THEMES.iter().any(|t| t.id == self.theme_id) {
            self.theme_id = "obsidian".to_string();
        }
        if !(-1..=8).contains(&self.hero_mode) {
            self.hero_mode = 0;
        }
        self.tint_strength = self.tint_strength.clamp(0.0, 1.0);
        self.brightness = self.brightness.clamp(0.45, 1.5);
        self.speed = self.speed.clamp(0.2, 2.0);
        if parse_hex_color(&self.tint_hex).is_none() {
            self.tint_hex = "#BFE6F2".to_string();
        }
    }

    fn palette(&self) -> ThemePalette {
        THEMES
            .iter()
            .copied()
            .find(|t| t.id == self.theme_id)
            .unwrap_or(THEMES[0])
    }

    fn tint_rgb01(&self) -> [f32; 3] {
        parse_hex_rgb01(&self.tint_hex).unwrap_or([0.75, 0.90, 0.95])
    }

    fn is_favorite(&self, id: i64) -> bool {
        self.favorites.contains(&id)
    }

    fn toggle_favorite(&mut self, id: i64) {
        if let Some(idx) = self.favorites.iter().position(|&fid| fid == id) {
            self.favorites.remove(idx);
        } else {
            self.favorites.push(id);
        }
    }
}

// -----------------------------------------------------------------------------
// App State
// -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProTab {
    Nodes,
    Routing,
    Subscriptions,
    Logs,
    Appearance,
    Settings,
}

impl ProTab {
    const ALL: [ProTab; 6] = [
        ProTab::Nodes,
        ProTab::Routing,
        ProTab::Subscriptions,
        ProTab::Logs,
        ProTab::Appearance,
        ProTab::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            ProTab::Nodes => "Nodes",
            ProTab::Routing => "Routing",
            ProTab::Subscriptions => "Subscriptions",
            ProTab::Logs => "Logs",
            ProTab::Appearance => "Appearance",
            ProTab::Settings => "Settings",
        }
    }
}

pub struct AetherApp {
    engine: AetherEngine,
    theme: NativeThemeConfig,
    target_format: wgpu::TextureFormat,
    pro_expanded: bool,
    active_tab: ProTab,
    selected_route_id: Option<i64>,

    // Inputs
    uri_input: String,
    sub_url_input: String,
    node_filter: String,
    log_auto_scroll: bool,

    // Shader animation state (smoothly damped on CPU)
    last_frame: Instant,
    sim_time: f32,
    smooth_state: f32,
    smooth_energy: f32,
    smooth_traffic: f32,
    smooth_ptr_x: f32,
    smooth_ptr_y: f32,
    pulse_progress: f32,
    pulse_active: bool,
    prev_conn_state: String,

    // Lifecycle
    shutdown_done: bool,
}

impl AetherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut target_format = wgpu::TextureFormat::Bgra8Unorm;
        if let Some(rs) = cc.wgpu_render_state.as_ref() {
            target_format = rs.target_format;
            shader_view::register_glass_resources(rs, Some(DEPTH_FORMAT));
        }

        // Apply subtle rounded corners on Windows 11 when supported
        #[cfg(windows)]
        apply_windows_rounded_corners(cc);

        let theme = NativeThemeConfig::load();
        apply_egui_visuals(&cc.egui_ctx, theme.palette());

        let engine = AetherEngine::with_edition("native");
        let wake_ctx = cc.egui_ctx.clone();
        engine.set_wake_callback(Arc::new(move || {
            wake_ctx.request_repaint();
        }));
        engine.start_background();

        let snap = engine.snapshot();

        Self {
            engine,
            theme,
            target_format,
            pro_expanded: false,
            active_tab: ProTab::Nodes,
            selected_route_id: None,
            uri_input: String::new(),
            sub_url_input: String::new(),
            node_filter: String::new(),
            log_auto_scroll: true,
            last_frame: Instant::now(),
            sim_time: 0.0,
            smooth_state: 0.0,
            smooth_energy: 0.24,
            smooth_traffic: 0.0,
            smooth_ptr_x: 0.0,
            smooth_ptr_y: 0.0,
            pulse_progress: 0.0,
            pulse_active: false,
            prev_conn_state: snap.connection_state,
            shutdown_done: false,
        }
    }

    fn set_pro_expanded(&mut self, ctx: &egui::Context, expanded: bool) {
        if self.pro_expanded != expanded {
            self.pro_expanded = expanded;
            let width = if expanded {
                EXPANDED_WIDTH
            } else {
                COMPACT_WIDTH
            };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, WINDOW_HEIGHT)));
        }
    }

    fn trigger_pulse(&mut self) {
        self.pulse_progress = 0.001;
        self.pulse_active = true;
    }

    fn shutdown_once(&mut self) {
        if !self.shutdown_done {
            self.shutdown_done = true;
            self.engine.shutdown();
        }
    }

    fn step_animation(&mut self, ctx: &egui::Context, snap: &EngineSnapshot, left_rect: Rect) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.0, 0.05);
        self.last_frame = now;

        if snap.connection_state != self.prev_conn_state {
            if snap.connection_state == "connected"
                || snap.connection_state == "connecting"
                || snap.connection_state == "disconnected"
            {
                self.trigger_pulse();
            }
            self.prev_conn_state = snap.connection_state.clone();
        }

        let (target_state, target_energy, flow_mult) = match snap.connection_state.as_str() {
            "connected" => (2.0, 1.0, 1.25),
            "connecting" | "disconnecting" => (1.0, 0.78, 1.55),
            _ => (0.0, 0.24, 0.80),
        };

        let total_bps = snap.down_bps.saturating_add(snap.up_bps) as f32;
        let target_traffic = (total_bps / (12.0 * 1024.0 * 1024.0)).clamp(0.0, 1.0);

        let (target_px, target_py) = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|p| left_rect.contains(*p))
            .map(|p| {
                let nx = ((p.x - left_rect.left()) / left_rect.width().max(1.0)) * 2.0 - 1.0;
                let ny = 1.0 - ((p.y - left_rect.top()) / left_rect.height().max(1.0)) * 2.0;
                (nx.clamp(-1.0, 1.0), ny.clamp(-1.0, 1.0))
            })
            .unwrap_or((0.0, 0.0));

        let k_fast = 1.0 - (-dt * 5.0).exp();
        let k_slow = 1.0 - (-dt * 2.4).exp();
        self.smooth_state += (target_state - self.smooth_state) * k_fast;
        self.smooth_energy += (target_energy - self.smooth_energy) * k_slow;
        self.smooth_traffic += (target_traffic - self.smooth_traffic) * k_fast;
        self.smooth_ptr_x += (target_px - self.smooth_ptr_x) * k_fast;
        self.smooth_ptr_y += (target_py - self.smooth_ptr_y) * k_fast;

        let speed = self.theme.speed.clamp(0.2, 2.0);
        self.sim_time += dt * speed * flow_mult;

        if self.pulse_active {
            self.pulse_progress += dt * 0.88;
            if self.pulse_progress >= 1.0 {
                self.pulse_progress = 0.0;
                self.pulse_active = false;
            }
        }
    }

    fn schedule_adaptive_repaint(&self, ctx: &egui::Context, snap: &EngineSnapshot) {
        let focused = ctx.input(|i| i.focused);
        let hero_active = self.theme.hero_mode >= 0;
        let busy = snap.connection_state == "connecting"
            || snap.connection_state == "disconnecting"
            || snap.core_state == "starting"
            || snap.testing_latency;
        let connected = snap.connection_state == "connected";

        let delay = if !hero_active {
            if busy {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(1)
            }
        } else if focused && (connected || busy || self.pulse_active) {
            Duration::from_millis(16) // 60 FPS
        } else if focused {
            Duration::from_millis(33) // 30 FPS disconnected
        } else {
            Duration::from_millis(250) // Low-power idle when unfocused
        };

        ctx.request_repaint_after(delay);
    }

    // -------------------------------------------------------------------------
    // Top Titlebar (38px, draggable)
    // -------------------------------------------------------------------------

    fn draw_titlebar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot) {
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), TITLEBAR_HEIGHT), Sense::click_and_drag());

        let painter = ui.painter();
        painter.rect_filled(bar_rect, CornerRadius::ZERO, pal.bg_canvas);
        painter.line_segment(
            [
                Pos2::new(bar_rect.left(), bar_rect.bottom() - 0.5),
                Pos2::new(bar_rect.right(), bar_rect.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, pal.border_hairline),
        );

        // Left: wordmark + tiny core status dot
        let dot_color = match snap.core_state.as_str() {
            "running" => {
                if snap.connection_state == "connected" {
                    pal.status_low
                } else {
                    pal.status_idle
                }
            }
            "starting" => pal.status_mid,
            "failed" => pal.status_high,
            _ => pal.status_idle,
        };
        painter.circle_filled(Pos2::new(bar_rect.left() + 18.0, bar_rect.center().y), 2.5, dot_color);
        painter.text(
            Pos2::new(bar_rect.left() + 28.0, bar_rect.center().y),
            Align2::LEFT_CENTER,
            "aether",
            FontId::new(13.5, FontFamily::Proportional),
            pal.text_primary,
        );

        // Right controls: Pro toggle, Minimize, Close
        let close_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 22.0, bar_rect.center().y),
            Vec2::new(28.0, 24.0),
        );
        let min_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 52.0, bar_rect.center().y),
            Vec2::new(28.0, 24.0),
        );
        let pro_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 96.0, bar_rect.center().y),
            Vec2::new(50.0, 22.0),
        );

        let close_resp = ui.interact(close_rect, Id::new("tb_close"), Sense::click());
        let min_resp = ui.interact(min_rect, Id::new("tb_min"), Sense::click());
        let pro_resp = ui.interact(pro_rect, Id::new("tb_pro"), Sense::click());

        // Pro button with dot
        let pro_bg = if self.pro_expanded {
            pal.surface_active
        } else if pro_resp.hovered() {
            pal.surface_hover
        } else {
            Color32::TRANSPARENT
        };
        let pro_border = if self.pro_expanded {
            pal.border_rim_bright
        } else {
            pal.border_hairline
        };
        painter.rect(
            pro_rect,
            CornerRadius::same(11),
            pro_bg,
            Stroke::new(1.0_f32, pro_border),
            StrokeKind::Inside,
        );
        painter.circle_filled(
            Pos2::new(pro_rect.left() + 11.0, pro_rect.center().y),
            2.6,
            if self.pro_expanded {
                pal.status_low
            } else {
                pal.text_muted
            },
        );
        painter.text(
            Pos2::new(pro_rect.left() + 20.0, pro_rect.center().y),
            Align2::LEFT_CENTER,
            "Pro",
            FontId::new(11.0, FontFamily::Proportional),
            if self.pro_expanded {
                pal.text_primary
            } else {
                pal.text_secondary
            },
        );

        // Minimize button
        if min_resp.hovered() {
            painter.rect_filled(min_rect, CornerRadius::same(6), pal.surface_hover);
        }
        painter.line_segment(
            [
                Pos2::new(min_rect.center().x - 5.0, min_rect.center().y + 1.0),
                Pos2::new(min_rect.center().x + 5.0, min_rect.center().y + 1.0),
            ],
            Stroke::new(1.2_f32, pal.text_secondary),
        );

        // Close button
        if close_resp.hovered() {
            painter.rect_filled(
                close_rect,
                CornerRadius::same(6),
                Color32::from_rgba_unmultiplied(192, 108, 108, 60),
            );
        }
        let x_col = if close_resp.hovered() {
            pal.text_primary
        } else {
            pal.text_secondary
        };
        let xc = close_rect.center();
        painter.line_segment(
            [Pos2::new(xc.x - 4.0, xc.y - 4.0), Pos2::new(xc.x + 4.0, xc.y + 4.0)],
            Stroke::new(1.2_f32, x_col),
        );
        painter.line_segment(
            [Pos2::new(xc.x + 4.0, xc.y - 4.0), Pos2::new(xc.x - 4.0, xc.y + 4.0)],
            Stroke::new(1.2_f32, x_col),
        );

        // Actions
        if pro_resp.clicked() {
            self.set_pro_expanded(ctx, !self.pro_expanded);
        } else if min_resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        } else if close_resp.clicked() {
            self.shutdown_once();
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if bar_resp.drag_started() {
            let over_btn = close_resp.hovered() || min_resp.hovered() || pro_resp.hovered();
            if !over_btn {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }
    }

    // -------------------------------------------------------------------------
    // Left Pane (380px): WGSL Glass Shader + Connect Orb + Node Selector Pill
    // -------------------------------------------------------------------------

    fn draw_left_pane(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot, rect: Rect) {
        self.step_animation(ctx, snap, rect);

        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, CornerRadius::ZERO, pal.bg_canvas);

        // Live transparent blown-glass WGSL shader covering the left pane
        if self.theme.hero_mode >= 0 {
            let ppp = ctx.pixels_per_point();
            let bg_rgb = color_to_rgb01(pal.bg_canvas);
            let params = GlassUniformParams {
                time: self.sim_time,
                res_x: rect.width() * ppp,
                res_y: rect.height() * ppp,
                state: self.smooth_state,
                pointer_x: self.smooth_ptr_x,
                pointer_y: self.smooth_ptr_y,
                energy: self.smooth_energy,
                traffic: self.smooth_traffic,
                pulse: if self.pulse_active {
                    self.pulse_progress
                } else {
                    0.0
                },
                hero_mode: self.theme.hero_mode as f32,
                tint_strength: self.theme.tint_strength,
                brightness: self.theme.brightness,
                is_light: if pal.is_light { 1.0 } else { 0.0 },
                speed: self.theme.speed,
                tint_color: self.theme.tint_rgb01(),
                bg_color: bg_rgb,
            };
            painter.add(shader_view::glass_paint_callback(
                rect,
                params,
                self.target_format,
                Some(DEPTH_FORMAT),
            ));
        }

        // Centered Connect Orb aligned with shader's orb_center (0.0, -0.44) => y_frac = 0.72
        let orb_center = Pos2::new(rect.center().x, rect.top() + rect.height() * 0.72);
        let orb_radius = 58.0;
        let orb_rect = Rect::from_center_size(orb_center, Vec2::splat(orb_radius * 2.0));
        let orb_resp = ui.interact(orb_rect, Id::new("connect_orb"), Sense::click());

        let is_connected = snap.connection_state == "connected";
        let is_connecting =
            snap.connection_state == "connecting" || snap.connection_state == "disconnecting";
        let hover_t = orb_resp.hovered();
        let down_t = orb_resp.is_pointer_button_down_on();
        let draw_r = if down_t { orb_radius * 0.965 } else { orb_radius };

        // Subtle outer halo
        if is_connected || is_connecting {
            let glow_col = if is_connected {
                with_alpha(pal.status_low, 36)
            } else {
                with_alpha(pal.status_mid, 32)
            };
            painter.circle_filled(orb_center, draw_r + 12.0, glow_col);
        }

        // Frosted inner fill
        let fill_col = if pal.is_light {
            if hover_t {
                Color32::from_rgba_unmultiplied(255, 255, 255, 232)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 206)
            }
        } else if is_connected {
            Color32::from_rgba_unmultiplied(16, 24, 22, 195)
        } else if hover_t {
            Color32::from_rgba_unmultiplied(22, 22, 28, 200)
        } else {
            Color32::from_rgba_unmultiplied(12, 12, 16, 178)
        };
        painter.circle_filled(orb_center, draw_r, fill_col);

        // Crisp outer specular ring
        let ring_color = if is_connected {
            with_alpha(pal.status_low, if hover_t { 220 } else { 165 })
        } else if is_connecting {
            with_alpha(pal.status_mid, 180)
        } else if hover_t {
            pal.border_rim_bright
        } else {
            pal.border_rim
        };
        painter.circle_stroke(orb_center, draw_r, Stroke::new(1.2_f32, ring_color));
        painter.circle_stroke(
            orb_center,
            draw_r - 5.0,
            Stroke::new(1.0_f32, with_alpha(pal.text_primary, if pal.is_light { 16 } else { 14 })),
        );

        // Rotating arc while connecting/disconnecting
        if is_connecting {
            let start_ang = self.sim_time * 3.8;
            let arc_len = 1.65;
            let steps = 20;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = start_ang + arc_len * (i as f32 / steps as f32);
                    Pos2::new(
                        orb_center.x + a.cos() * (draw_r + 1.5),
                        orb_center.y + a.sin() * (draw_r + 1.5),
                    )
                })
                .collect();
            painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, pal.status_mid)));
        }

        // Status dot inside orb
        let state_dot = if is_connected {
            pal.status_low
        } else if is_connecting {
            pal.status_mid
        } else {
            pal.status_idle
        };
        painter.circle_filled(Pos2::new(orb_center.x, orb_center.y - 18.0), 3.0, state_dot);

        // State label
        let orb_label = match snap.connection_state.as_str() {
            "connected" => "Connected",
            "connecting" => "Connecting",
            "disconnecting" => "Stopping",
            _ => "Connect",
        };
        painter.text(
            Pos2::new(orb_center.x, orb_center.y + 1.0),
            Align2::CENTER_CENTER,
            orb_label,
            FontId::new(15.0, FontFamily::Proportional),
            pal.text_primary,
        );

        // Tabular uptime or subtle subtitle
        let sub_text = if is_connected {
            format_uptime(snap.uptime_secs)
        } else if is_connecting {
            "Establishing".to_string()
        } else if snap.core_state == "starting" {
            "Starting core".to_string()
        } else {
            "Tap to connect".to_string()
        };
        painter.text(
            Pos2::new(orb_center.x, orb_center.y + 20.0),
            Align2::CENTER_CENTER,
            sub_text,
            FontId::new(
                11.0,
                if is_connected {
                    FontFamily::Monospace
                } else {
                    FontFamily::Proportional
                },
            ),
            pal.text_muted,
        );

        if orb_resp.clicked() {
            self.trigger_pulse();
            self.engine.toggle_connection();
        }

        // Bottom Node Selector Pill:  ● <active node>   Auto   <ms>   ⌄
        let pill_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 18.0, rect.bottom() - 56.0),
            Pos2::new(rect.right() - 18.0, rect.bottom() - 16.0),
        );
        let auto_rect = Rect::from_center_size(
            Pos2::new(pill_rect.right() - 96.0, pill_rect.center().y),
            Vec2::new(42.0, 22.0),
        );

        let pill_resp = ui.interact(pill_rect, Id::new("node_selector_pill"), Sense::click());
        let auto_resp = ui.interact(auto_rect, Id::new("node_selector_auto"), Sense::click());

        let pill_bg = if pill_resp.hovered() && !auto_resp.hovered() {
            pal.surface_hover
        } else {
            pal.surface_glass
        };
        painter.rect(
            pill_rect,
            CornerRadius::same(10),
            pill_bg,
            Stroke::new(1.0_f32,
                if pill_resp.hovered() {
                    pal.border_rim
                } else {
                    pal.border_hairline
                },
            ),
            StrokeKind::Inside,
        );

        let active_name = if !snap.active_profile_name.is_empty() {
            snap.active_profile_name.as_str()
        } else {
            "Select server"
        };
        let lat_dot = latency_color(snap.active_latency_ms, &pal);
        painter.circle_filled(Pos2::new(pill_rect.left() + 14.0, pill_rect.center().y), 3.2, lat_dot);

        let max_name_len = 20;
        let display_name = truncate_str(active_name, max_name_len);
        painter.text(
            Pos2::new(pill_rect.left() + 26.0, pill_rect.center().y),
            Align2::LEFT_CENTER,
            display_name,
            FontId::new(12.0, FontFamily::Proportional),
            pal.text_primary,
        );

        // Auto mini button inside pill
        painter.rect(
            auto_rect,
            CornerRadius::same(6),
            if auto_resp.hovered() {
                pal.surface_active
            } else {
                Color32::TRANSPARENT
            },
            Stroke::new(1.0_f32, pal.border_hairline),
            StrokeKind::Inside,
        );
        painter.text(
            auto_rect.center(),
            Align2::CENTER_CENTER,
            if snap.testing_latency { "..." } else { "Auto" },
            FontId::new(10.5, FontFamily::Proportional),
            if auto_resp.hovered() {
                pal.text_primary
            } else {
                pal.text_secondary
            },
        );

        // Latency readout + chevron
        let ms_text = match snap.active_latency_ms {
            Some(ms) if ms > 0 => format!("{ms} ms"),
            _ => "—".to_string(),
        };
        painter.text(
            Pos2::new(pill_rect.right() - 28.0, pill_rect.center().y),
            Align2::RIGHT_CENTER,
            ms_text,
            FontId::new(10.5, FontFamily::Monospace),
            pal.text_muted,
        );
        // Subtle chevron
        let ch = Pos2::new(pill_rect.right() - 14.0, pill_rect.center().y);
        painter.line_segment(
            [Pos2::new(ch.x - 3.5, ch.y - 1.5), Pos2::new(ch.x, ch.y + 2.0)],
            Stroke::new(1.2_f32, pal.text_muted),
        );
        painter.line_segment(
            [Pos2::new(ch.x, ch.y + 2.0), Pos2::new(ch.x + 3.5, ch.y - 1.5)],
            Stroke::new(1.2_f32, pal.text_muted),
        );

        if auto_resp.clicked() {
            self.engine.auto_best();
        } else if pill_resp.clicked() {
            self.active_tab = ProTab::Nodes;
            self.set_pro_expanded(ctx, true);
        }
    }

    // -------------------------------------------------------------------------
    // Right Pane (600px, Pro Mode)
    // -------------------------------------------------------------------------

    fn draw_pro_pane(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot, rect: Rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, pal.bg_studio);
        painter.line_segment(
            [Pos2::new(rect.left() + 0.5, rect.top()), Pos2::new(rect.left() + 0.5, rect.bottom())],
            Stroke::new(1.0_f32, pal.border_hairline),
        );

        let inner = rect.shrink2(Vec2::new(18.0, 0.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));

        // Hairline bottom-underline tab bar
        let tab_bar_h = 40.0;
        let (tb_rect, _) =
            child.allocate_exact_size(Vec2::new(inner.width(), tab_bar_h), Sense::hover());
        child.painter().line_segment(
            [
                Pos2::new(tb_rect.left(), tb_rect.bottom() - 0.5),
                Pos2::new(tb_rect.right(), tb_rect.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, pal.border_hairline),
        );

        let mut tx = tb_rect.left();
        for tab in ProTab::ALL {
            let label = tab.label();
            let galley = child.painter().layout_no_wrap(
                label.to_string(),
                FontId::new(12.0, FontFamily::Proportional),
                pal.text_primary,
            );
            let w = galley.size().x + 14.0;
            let r = Rect::from_min_max(Pos2::new(tx, tb_rect.top()), Pos2::new(tx + w, tb_rect.bottom()));
            let resp = child.interact(r, Id::new(("pro_tab", label)), Sense::click());
            let active = self.active_tab == tab;
            let col = if active {
                pal.text_primary
            } else if resp.hovered() {
                pal.text_secondary
            } else {
                pal.text_muted
            };
            child.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::new(12.0, FontFamily::Proportional),
                col,
            );
            if active {
                child.painter().line_segment(
                    [
                        Pos2::new(r.left() + 4.0, r.bottom() - 1.0),
                        Pos2::new(r.right() - 4.0, r.bottom() - 1.0),
                    ],
                    Stroke::new(1.5_f32, pal.text_primary),
                );
            }
            if resp.clicked() {
                self.active_tab = tab;
            }
            tx += w + 8.0;
        }

        child.add_space(10.0);

        let body_rect = Rect::from_min_max(
            Pos2::new(inner.left(), tb_rect.bottom() + 10.0),
            Pos2::new(inner.right(), rect.bottom() - 10.0),
        );
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));

        match self.active_tab {
            ProTab::Nodes => self.draw_nodes_tab(&mut body, pal, snap),
            ProTab::Routing => self.draw_routing_tab(&mut body, pal, snap),
            ProTab::Subscriptions => self.draw_subscriptions_tab(&mut body, pal, snap),
            ProTab::Logs => self.draw_logs_tab(&mut body, pal, snap),
            ProTab::Appearance => self.draw_appearance_tab(ctx, &mut body, pal),
            ProTab::Settings => self.draw_settings_tab(ctx, &mut body, pal, snap),
        }
    }

    fn draw_nodes_tab(&mut self, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot) {
        // Header actions
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} servers", snap.profiles.len()))
                    .size(12.5)
                    .color(pal.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let test_lbl = if snap.testing_latency {
                    "Testing..."
                } else {
                    "Test Latency"
                };
                if ghost_button(ui, &pal, test_lbl, !snap.testing_latency).clicked() {
                    self.engine.test_latency();
                }
                ui.add_space(6.0);
                if ghost_button(ui, &pal, "Auto Best", !snap.testing_latency).clicked() {
                    self.engine.auto_best();
                }
            });
        });

        ui.add_space(8.0);

        // Inline + Import URI box
        ui.horizontal(|ui| {
            let input_w = (ui.available_width() - 88.0).max(160.0);
            let resp = ui.add_sized(
                Vec2::new(input_w, 28.0),
                egui::TextEdit::singleline(&mut self.uri_input)
                    .hint_text("+ Import URI (vless://, vmess://, trojan://, https://...)"),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ghost_button(ui, &pal, "Import", !self.uri_input.trim().is_empty()).clicked() || enter {
                let uri = std::mem::take(&mut self.uri_input);
                if !uri.trim().is_empty() {
                    self.engine.import_uri(uri);
                }
            }
        });

        ui.add_space(6.0);

        // Optional lightweight filter
        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(ui.available_width(), 24.0),
                egui::TextEdit::singleline(&mut self.node_filter).hint_text("Filter nodes..."),
            );
        });

        ui.add_space(8.0);

        // Sort favorites first, preserve every single node (never hide/remove junk/info rows!)
        let filter_lower = self.node_filter.trim().to_lowercase();
        let mut profiles: Vec<&SimpleProfile> = snap
            .profiles
            .iter()
            .filter(|p| {
                if filter_lower.is_empty() {
                    true
                } else {
                    p.name.to_lowercase().contains(&filter_lower)
                        || p.protocol.to_lowercase().contains(&filter_lower)
                        || p.address.to_lowercase().contains(&filter_lower)
                }
            })
            .collect();
        profiles.sort_by_key(|p| !self.theme.is_favorite(p.id));

        if profiles.is_empty() {
            ui.add_space(28.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("No nodes match. Import a URI or subscription above.")
                        .size(12.0)
                        .color(pal.text_muted),
                );
            });
            return;
        }

        let mut toggle_fav: Option<i64> = None;
        let mut connect_id: Option<i64> = None;

        egui::ScrollArea::vertical()
            .id_salt("nodes_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for p in profiles {
                    let is_active = snap.active_profile_id == Some(p.id);
                    let is_fav = self.theme.is_favorite(p.id);
                    let row_h = 34.0;
                    let (row_rect, row_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), row_h),
                        Sense::click(),
                    );
                    let star_rect = Rect::from_center_size(
                        Pos2::new(row_rect.left() + 14.0, row_rect.center().y),
                        Vec2::new(22.0, 22.0),
                    );
                    let star_resp =
                        ui.interact(star_rect, Id::new(("fav_star", p.id)), Sense::click());

                    let painter = ui.painter();
                    if is_active {
                        painter.rect_filled(row_rect, CornerRadius::same(6), pal.surface_active);
                    } else if row_resp.hovered() {
                        painter.rect_filled(row_rect, CornerRadius::same(6), pal.surface_hover);
                    }
                    painter.line_segment(
                        [
                            Pos2::new(row_rect.left() + 8.0, row_rect.bottom() - 0.5),
                            Pos2::new(row_rect.right() - 8.0, row_rect.bottom() - 0.5),
                        ],
                        Stroke::new(0.5_f32, pal.border_hairline),
                    );

                    // Favorite star
                    painter.text(
                        star_rect.center(),
                        Align2::CENTER_CENTER,
                        if is_fav { "★" } else { "☆" },
                        FontId::new(12.5, FontFamily::Proportional),
                        if is_fav {
                            pal.status_mid
                        } else if star_resp.hovered() {
                            pal.text_secondary
                        } else {
                            pal.text_dim
                        },
                    );

                    // Latency color dot
                    painter.circle_filled(
                        Pos2::new(row_rect.left() + 34.0, row_rect.center().y),
                        3.0,
                        latency_color(p.latency_ms, &pal),
                    );

                    // Name
                    let name_text = truncate_str(&p.name, 42);
                    painter.text(
                        Pos2::new(row_rect.left() + 46.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        name_text,
                        FontId::new(12.0, FontFamily::Proportional),
                        if is_active {
                            pal.text_primary
                        } else {
                            pal.text_secondary
                        },
                    );

                    // Protocol tag
                    let proto = p.protocol.to_uppercase();
                    painter.text(
                        Pos2::new(row_rect.right() - 68.0, row_rect.center().y),
                        Align2::RIGHT_CENTER,
                        proto,
                        FontId::new(9.5, FontFamily::Monospace),
                        pal.text_dim,
                    );

                    // Latency ms
                    let ms = match p.latency_ms {
                        Some(ms) if ms > 0 => format!("{ms} ms"),
                        _ => "—".to_string(),
                    };
                    painter.text(
                        Pos2::new(row_rect.right() - 10.0, row_rect.center().y),
                        Align2::RIGHT_CENTER,
                        ms,
                        FontId::new(11.0, FontFamily::Monospace),
                        latency_color(p.latency_ms, &pal),
                    );

                    if star_resp.clicked() {
                        toggle_fav = Some(p.id);
                    } else if row_resp.clicked() {
                        connect_id = Some(p.id);
                    }
                }
            });

        if let Some(id) = toggle_fav {
            self.theme.toggle_favorite(id);
            self.theme.save();
        }
        if let Some(id) = connect_id {
            self.trigger_pulse();
            self.engine.connect_profile(id);
        }
    }

    fn draw_routing_tab(&mut self, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Route profiles")
                    .size(12.5)
                    .color(pal.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_button(ui, &pal, "+ RU без VPN").clicked() {
                    self.engine.apply_ru_bypass();
                }
            });
        });

        ui.add_space(10.0);

        if snap.routes.is_empty() {
            ui.label(
                egui::RichText::new("No route profiles loaded yet.")
                    .size(12.0)
                    .color(pal.text_muted),
            );
            return;
        }

        // Route selector strip
        ui.horizontal_wrapped(|ui| {
            for r in &snap.routes {
                let selected = self
                    .selected_route_id
                    .map(|id| id == r.id)
                    .unwrap_or(r.active);
                let label = if r.active {
                    format!("● {}", r.name)
                } else {
                    r.name.clone()
                };
                if chip_button(ui, &pal, &label, selected).clicked() {
                    self.selected_route_id = Some(r.id);
                }
            }
        });

        ui.add_space(14.0);

        let current: Option<&SimpleRoute> = self
            .selected_route_id
            .and_then(|id| snap.routes.iter().find(|r| r.id == id))
            .or_else(|| snap.routes.iter().find(|r| r.active))
            .or_else(|| snap.routes.first());

        if let Some(route) = current {
            egui::ScrollArea::vertical()
                .id_salt("routing_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    route_summary_block(ui, &pal, "Direct", &route.direct, pal.status_low);
                    ui.add_space(12.0);
                    route_summary_block(ui, &pal, "Proxy", &route.proxy, pal.status_mid);
                    ui.add_space(12.0);
                    route_summary_block(ui, &pal, "Block", &route.block, pal.status_high);
                });
        }
    }

    fn draw_subscriptions_tab(
        &mut self,
        ui: &mut egui::Ui,
        pal: ThemePalette,
        snap: &EngineSnapshot,
    ) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} groups", snap.groups.len()))
                    .size(12.5)
                    .color(pal.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, &pal, "Sync All", true).clicked() {
                    self.engine.sync_subscriptions();
                }
            });
        });

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            let input_w = (ui.available_width() - 80.0).max(160.0);
            let resp = ui.add_sized(
                Vec2::new(input_w, 28.0),
                egui::TextEdit::singleline(&mut self.sub_url_input)
                    .hint_text("https://... subscription URL"),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ghost_button(ui, &pal, "Add", !self.sub_url_input.trim().is_empty()).clicked()
                || enter
            {
                let url = std::mem::take(&mut self.sub_url_input);
                if !url.trim().is_empty() {
                    self.engine.import_uri(url);
                }
            }
        });

        ui.add_space(10.0);

        egui::ScrollArea::vertical()
            .id_salt("groups_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if snap.groups.is_empty() {
                    ui.label(
                        egui::RichText::new("No groups or subscriptions found.")
                            .size(12.0)
                            .color(pal.text_muted),
                    );
                    return;
                }
                for g in &snap.groups {
                    let (r, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::hover());
                    let painter = ui.painter();
                    painter.line_segment(
                        [
                            Pos2::new(r.left(), r.bottom() - 0.5),
                            Pos2::new(r.right(), r.bottom() - 0.5),
                        ],
                        Stroke::new(0.5_f32, pal.border_hairline),
                    );
                    painter.text(
                        Pos2::new(r.left() + 4.0, r.center().y),
                        Align2::LEFT_CENTER,
                        truncate_str(&g.name, 40),
                        FontId::new(12.5, FontFamily::Proportional),
                        pal.text_primary,
                    );
                    let tag = if g.is_subscription { "SUB" } else { "LOCAL" };
                    painter.text(
                        Pos2::new(r.right() - 88.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        tag,
                        FontId::new(9.5, FontFamily::Monospace),
                        pal.text_dim,
                    );
                    painter.text(
                        Pos2::new(r.right() - 6.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{} nodes", g.profile_count),
                        FontId::new(11.0, FontFamily::Monospace),
                        pal.text_muted,
                    );
                }
            });
    }

    fn draw_logs_tab(&mut self, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} lines", snap.logs.len()))
                    .size(12.0)
                    .color(pal.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chip_button(ui, &pal, "Auto-scroll", self.log_auto_scroll).clicked() {
                    self.log_auto_scroll = !self.log_auto_scroll;
                }
                ui.add_space(6.0);
                if ghost_button(ui, &pal, "Refresh", true).clicked() {
                    self.engine.refresh_all();
                }
            });
        });

        ui.add_space(8.0);

        egui::Frame::new()
            .fill(pal.bg_canvas)
            .stroke(Stroke::new(1.0_f32, pal.border_hairline))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("logs_scroll")
                    .stick_to_bottom(self.log_auto_scroll)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if snap.logs.is_empty() {
                            ui.label(
                                egui::RichText::new("Waiting for core log stream...")
                                    .size(11.0)
                                    .font(FontId::monospace(11.0))
                                    .color(pal.text_muted),
                            );
                        } else {
                            for line in &snap.logs {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(line)
                                            .font(FontId::monospace(10.5))
                                            .color(pal.text_secondary),
                                    )
                                    .selectable(true)
                                    .wrap(),
                                );
                            }
                        }
                    });
            });
    }

    fn draw_appearance_tab(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        pal: ThemePalette,
    ) {
        let mut changed = false;

        egui::ScrollArea::vertical()
            .id_salt("appearance_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // 5 Themes
                section_label(ui, &pal, "Theme");
                ui.horizontal_wrapped(|ui| {
                    for t in THEMES {
                        let active = self.theme.theme_id == t.id;
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(102.0, 32.0), Sense::click());
                        let painter = ui.painter();
                        painter.rect(
                            r,
                            CornerRadius::same(7),
                            if active {
                                pal.surface_active
                            } else if resp.hovered() {
                                pal.surface_hover
                            } else {
                                pal.surface_glass
                            },
                            Stroke::new(1.0_f32,
                                if active {
                                    pal.border_rim_bright
                                } else {
                                    pal.border_hairline
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        painter.circle_filled(
                            Pos2::new(r.left() + 14.0, r.center().y),
                            6.0,
                            t.bg_canvas,
                        );
                        painter.circle_stroke(
                            Pos2::new(r.left() + 14.0, r.center().y),
                            6.0,
                            Stroke::new(1.0_f32, pal.border_rim),
                        );
                        painter.text(
                            Pos2::new(r.left() + 26.0, r.center().y),
                            Align2::LEFT_CENTER,
                            t.label,
                            FontId::new(11.0, FontFamily::Proportional),
                            if active {
                                pal.text_primary
                            } else {
                                pal.text_secondary
                            },
                        );
                        if resp.clicked() && self.theme.theme_id != t.id {
                            self.theme.theme_id = t.id.to_string();
                            apply_egui_visuals(ctx, self.theme.palette());
                            changed = true;
                        }
                    }
                });

                ui.add_space(14.0);

                // 9 WGSL Hero Visual Modes + Minimal Off
                section_label(ui, &pal, "Hero Visual (WGSL)");
                egui::Grid::new("hero_mode_grid")
                    .num_columns(2)
                    .spacing(Vec2::new(8.0, 6.0))
                    .show(ui, |ui| {
                        for (idx, opt) in HERO_MODES.iter().enumerate() {
                            let active = self.theme.hero_mode == opt.mode;
                            let w = 270.0;
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::click());
                            let painter = ui.painter();
                            painter.rect(
                                r,
                                CornerRadius::same(7),
                                if active {
                                    pal.surface_active
                                } else if resp.hovered() {
                                    pal.surface_hover
                                } else {
                                    pal.surface_glass
                                },
                                Stroke::new(1.0_f32,
                                    if active {
                                        pal.border_rim_bright
                                    } else {
                                        pal.border_hairline
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            painter.text(
                                Pos2::new(r.left() + 12.0, r.top() + 13.0),
                                Align2::LEFT_CENTER,
                                opt.label,
                                FontId::new(11.5, FontFamily::Proportional),
                                if active {
                                    pal.text_primary
                                } else {
                                    pal.text_secondary
                                },
                            );
                            painter.text(
                                Pos2::new(r.left() + 12.0, r.top() + 27.0),
                                Align2::LEFT_CENTER,
                                opt.subtitle,
                                FontId::new(10.0, FontFamily::Proportional),
                                pal.text_muted,
                            );
                            if resp.clicked() && self.theme.hero_mode != opt.mode {
                                self.theme.hero_mode = opt.mode;
                                changed = true;
                            }
                            if idx % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });

                ui.add_space(14.0);

                // Glass Tint Swatches
                section_label(ui, &pal, "Glass Tint");
                ui.horizontal_wrapped(|ui| {
                    for sw in TINT_SWATCHES {
                        let col = parse_hex_color(sw.hex).unwrap_or(Color32::WHITE);
                        let active = self.theme.tint_hex.eq_ignore_ascii_case(sw.hex);
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        let painter = ui.painter();
                        painter.circle_filled(r.center(), 9.0, col);
                        if active || resp.hovered() {
                            painter.circle_stroke(
                                r.center(),
                                12.0,
                                Stroke::new(
                                    if active { 1.5_f32 } else { 1.0_f32 },
                                    if active {
                                        pal.text_primary
                                    } else {
                                        pal.border_rim
                                    },
                                ),
                            );
                        }
                        if resp.on_hover_text(sw.label).clicked() {
                            self.theme.tint_hex = sw.hex.to_string();
                            changed = true;
                        }
                    }
                });

                ui.add_space(14.0);

                // Sliders
                section_label(ui, &pal, "Optics & Motion");
                let tint_readout = format!("{:.0}%", self.theme.tint_strength * 100.0);
                changed |= labeled_slider(
                    ui,
                    &pal,
                    "Tint Strength",
                    &mut self.theme.tint_strength,
                    0.0..=1.0,
                    tint_readout,
                );
                let bright_readout = format!("{:.2}x", self.theme.brightness);
                changed |= labeled_slider(
                    ui,
                    &pal,
                    "Luminance",
                    &mut self.theme.brightness,
                    0.45..=1.5,
                    bright_readout,
                );
                let speed_readout = format!("{:.2}x", self.theme.speed);
                changed |= labeled_slider(
                    ui,
                    &pal,
                    "Speed",
                    &mut self.theme.speed,
                    0.2..=2.0,
                    speed_readout,
                );

                ui.add_space(12.0);
                if ghost_button(ui, &pal, "Reset Defaults", true).clicked() {
                    let favs = self.theme.favorites.clone();
                    self.theme = NativeThemeConfig {
                        favorites: favs,
                        ..Default::default()
                    };
                    apply_egui_visuals(ctx, self.theme.palette());
                    changed = true;
                }
            });

        if changed {
            self.theme.save();
        }
    }

    fn draw_settings_tab(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        pal: ThemePalette,
        snap: &EngineSnapshot,
    ) {
        egui::ScrollArea::vertical()
            .id_salt("settings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // TUN Mode row
                setting_row(
                    ui,
                    &pal,
                    "TUN Mode",
                    if snap.is_elevated {
                        "Virtual network adapter for full system routing"
                    } else {
                        "Requires administrator privileges to manage adapter"
                    },
                    |ui| {
                        if !snap.is_elevated {
                            if ghost_button(ui, &pal, "Restart Elevated", true).clicked() {
                                if elevation::relaunch_as_admin().is_ok() {
                                    self.shutdown_once();
                                    ctx.send_viewport_cmd(ViewportCommand::Close);
                                }
                            }
                            ui.add_space(6.0);
                        }
                        if toggle_pill(ui, &pal, snap.tun_enabled).clicked() {
                            self.engine.toggle_tun();
                        }
                    },
                );

                // System Proxy row
                setting_row(
                    ui,
                    &pal,
                    "System Proxy",
                    "Configure Windows WinInet HTTP/HTTPS proxy automatically",
                    |ui| {
                        if toggle_pill(ui, &pal, snap.sysproxy_enabled).clicked() {
                            self.engine.toggle_sysproxy();
                        }
                    },
                );

                // Updates row
                let update_sub = match (&snap.latest_version, snap.update_available) {
                    (Some(ver), true) => format!("Update available: {ver} (github.com/xrofceo/aether)"),
                    (Some(ver), false) => format!("Up to date ({ver})"),
                    _ => "Check GitHub releases (xrofceo/aether)".to_string(),
                };
                setting_row(ui, &pal, "Updates", &update_sub, |ui| {
                    if ghost_button(ui, &pal, "Check Updates", true).clicked() {
                        self.engine.check_updates();
                    }
                });

                // Core Status row
                let core_desc = snap
                    .core_error
                    .clone()
                    .unwrap_or_else(|| format!("State: {}", snap.core_state));
                setting_row(ui, &pal, "Core Status", &core_desc, |ui| {
                    let dot = match snap.core_state.as_str() {
                        "running" => pal.status_low,
                        "starting" => pal.status_mid,
                        "failed" => pal.status_high,
                        _ => pal.status_idle,
                    };
                    ui.horizontal(|ui| {
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.5, dot);
                        ui.label(
                            egui::RichText::new(&snap.core_state)
                                .font(FontId::monospace(11.0))
                                .color(pal.text_secondary),
                        );
                    });
                });

                // Privilege row
                setting_row(
                    ui,
                    &pal,
                    "Privilege",
                    if snap.is_elevated {
                        "Running elevated as Administrator"
                    } else {
                        "Running as Standard User"
                    },
                    |ui| {
                        ui.label(
                            egui::RichText::new(if snap.is_elevated { "ADMIN" } else { "USER" })
                                .font(FontId::monospace(10.5))
                                .color(pal.text_muted),
                        );
                    },
                );

                // Edition row
                setting_row(
                    ui,
                    &pal,
                    "Edition",
                    "Aether Native (Pure Rust · wgpu)",
                    |ui| {
                        ui.label(
                            egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .font(FontId::monospace(10.5))
                                .color(pal.text_muted),
                        );
                    },
                );
            });
    }

    // -------------------------------------------------------------------------
    // Bottom Telemetry Footer (28px)
    // -------------------------------------------------------------------------

    fn draw_footer(&mut self, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot) {
        let (foot_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), FOOTER_HEIGHT), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(foot_rect, CornerRadius::ZERO, pal.bg_canvas);
        painter.line_segment(
            [
                Pos2::new(foot_rect.left(), foot_rect.top() + 0.5),
                Pos2::new(foot_rect.right(), foot_rect.top() + 0.5),
            ],
            Stroke::new(1.0_f32, pal.border_hairline),
        );

        let left_text = if let Some(notice) = &snap.notice {
            truncate_str(notice, if self.pro_expanded { 78 } else { 24 })
        } else if snap.core_state == "failed" {
            "Core error".to_string()
        } else if snap.core_state == "starting" {
            "Starting core...".to_string()
        } else {
            String::new()
        };

        if !left_text.is_empty() {
            let notice_rect = Rect::from_min_max(
                Pos2::new(foot_rect.left() + 14.0, foot_rect.top()),
                Pos2::new(foot_rect.center().x + 40.0, foot_rect.bottom()),
            );
            let n_resp = ui.interact(notice_rect, Id::new("footer_notice"), Sense::click());
            painter.text(
                Pos2::new(foot_rect.left() + 14.0, foot_rect.center().y),
                Align2::LEFT_CENTER,
                left_text,
                FontId::new(10.5, FontFamily::Proportional),
                if snap.notice.is_some() {
                    pal.text_secondary
                } else {
                    pal.text_dim
                },
            );
            if n_resp.clicked() && snap.notice.is_some() {
                self.engine.clean_notice();
            }
        }

        let mode_badge = if snap.tun_enabled {
            "TUN"
        } else if snap.sysproxy_enabled {
            "SYS"
        } else {
            "DIRECT"
        };
        let telemetry = format!(
            "↓ {:.1} MB/s  ↑ {:.1} MB/s  {mode_badge}",
            snap.down_bps as f64 / (1024.0 * 1024.0),
            snap.up_bps as f64 / (1024.0 * 1024.0),
        );
        painter.text(
            Pos2::new(foot_rect.right() - 14.0, foot_rect.center().y),
            Align2::RIGHT_CENTER,
            telemetry,
            FontId::new(10.0, FontFamily::Monospace),
            pal.text_muted,
        );
    }
}

impl eframe::App for AetherApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.theme.palette().bg_canvas.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            self.shutdown_once();
        }

        let pal = self.theme.palette();
        let snap = self.engine.snapshot();

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg_canvas))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                let full = ui.max_rect();
                self.draw_titlebar(ctx, ui, pal, &snap);

                let content_rect = Rect::from_min_max(
                    Pos2::new(full.left(), full.top() + TITLEBAR_HEIGHT),
                    Pos2::new(full.right(), full.bottom() - FOOTER_HEIGHT),
                );
                let _ = ui.allocate_exact_size(content_rect.size(), Sense::hover());

                let left_rect = Rect::from_min_max(
                    content_rect.min,
                    Pos2::new(
                        (content_rect.left() + COMPACT_WIDTH).min(content_rect.right()),
                        content_rect.bottom(),
                    ),
                );
                self.draw_left_pane(ctx, ui, pal, &snap, left_rect);

                if self.pro_expanded && content_rect.width() > COMPACT_WIDTH + 20.0 {
                    let right_rect = Rect::from_min_max(
                        Pos2::new(left_rect.right(), content_rect.top()),
                        Pos2::new(
                            (left_rect.right() + PRO_WIDTH).min(content_rect.right()),
                            content_rect.bottom(),
                        ),
                    );
                    self.draw_pro_pane(ctx, ui, pal, &snap, right_rect);
                }

                self.draw_footer(ui, pal, &snap);

                // Crisp 1px outer hairline frame for frameless window definition
                ui.painter().rect_stroke(
                    full.shrink(0.5),
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, pal.border_hairline),
                    StrokeKind::Inside,
                );
            });

        self.schedule_adaptive_repaint(ctx, &snap);
    }

    fn on_exit(&mut self) {
        self.shutdown_once();
    }
}

// -----------------------------------------------------------------------------
// Reusable Minimalist Controls & Helpers
// -----------------------------------------------------------------------------

fn apply_egui_visuals(ctx: &egui::Context, pal: ThemePalette) {
    let mut v = if pal.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.window_fill = pal.bg_canvas;
    v.panel_fill = pal.bg_canvas;
    v.extreme_bg_color = pal.bg_canvas;
    v.faint_bg_color = pal.surface_glass;
    v.override_text_color = Some(pal.text_primary);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border_hairline);
    v.widgets.inactive.bg_fill = pal.surface_glass;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_hairline);
    v.widgets.hovered.bg_fill = pal.surface_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border_rim);
    v.widgets.active.bg_fill = pal.surface_active;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.border_rim_bright);
    v.selection.bg_fill = with_alpha(pal.status_low, 80);
    v.selection.stroke = Stroke::new(1.0_f32, pal.border_rim_bright);
    ctx.set_visuals(v);
}

fn ghost_button(ui: &mut egui::Ui, pal: &ThemePalette, label: &str, enabled: bool) -> egui::Response {
    let text_col = if enabled {
        pal.text_primary
    } else {
        pal.text_dim
    };
    let btn = egui::Button::new(egui::RichText::new(label).size(11.0).color(text_col))
        .fill(pal.surface_glass)
        .stroke(Stroke::new(1.0_f32, pal.border_hairline))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(0.0, 26.0));
    ui.add_enabled(enabled, btn)
}

fn accent_button(ui: &mut egui::Ui, pal: &ThemePalette, label: &str) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(label).size(11.5).color(pal.text_primary))
        .fill(with_alpha(pal.status_low, if pal.is_light { 46 } else { 52 }))
        .stroke(Stroke::new(1.0_f32, with_alpha(pal.status_low, 140)))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 28.0));
    ui.add(btn)
}

fn chip_button(ui: &mut egui::Ui, pal: &ThemePalette, label: &str, active: bool) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .size(11.0)
            .color(if active { pal.text_primary } else { pal.text_secondary }),
    )
    .fill(if active {
        pal.surface_active
    } else {
        pal.surface_glass
    })
    .stroke(Stroke::new(1.0_f32,
        if active {
            pal.border_rim_bright
        } else {
            pal.border_hairline
        },
    ))
    .corner_radius(CornerRadius::same(6))
    .min_size(Vec2::new(0.0, 24.0));
    ui.add(btn)
}

fn toggle_pill(ui: &mut egui::Ui, pal: &ThemePalette, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(38.0, 20.0), Sense::click());
    let painter = ui.painter();
    let bg = if on {
        with_alpha(pal.status_low, 190)
    } else {
        pal.surface_active
    };
    painter.rect(
        r,
        CornerRadius::same(10),
        bg,
        Stroke::new(1.0_f32,
            if on {
                pal.status_low
            } else {
                pal.border_rim
            },
        ),
        StrokeKind::Inside,
    );
    let knob_x = if on { r.right() - 10.0 } else { r.left() + 10.0 };
    painter.circle_filled(
        Pos2::new(knob_x, r.center().y),
        7.0,
        Color32::from_rgb(0xF6, 0xF7, 0xFA),
    );
    resp
}

fn setting_row<F: FnOnce(&mut egui::Ui)>(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    title: &str,
    subtitle: &str,
    right: F,
) {
    let row_h = 56.0;
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
    let painter = ui.painter();
    painter.line_segment(
        [Pos2::new(r.left(), r.bottom() - 0.5), Pos2::new(r.right(), r.bottom() - 0.5)],
        Stroke::new(0.5_f32, pal.border_hairline),
    );
    painter.text(
        Pos2::new(r.left() + 2.0, r.top() + 20.0),
        Align2::LEFT_CENTER,
        title,
        FontId::new(12.5, FontFamily::Proportional),
        pal.text_primary,
    );
    painter.text(
        Pos2::new(r.left() + 2.0, r.top() + 38.0),
        Align2::LEFT_CENTER,
        truncate_str(subtitle, 54),
        FontId::new(10.5, FontFamily::Proportional),
        pal.text_muted,
    );

    let right_rect = Rect::from_min_max(
        Pos2::new(r.center().x + 20.0, r.top()),
        Pos2::new(r.right() - 2.0, r.bottom()),
    );
    let mut rui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right(&mut rui);
}

fn section_label(ui: &mut egui::Ui, pal: &ThemePalette, label: &str) {
    ui.label(
        egui::RichText::new(label.to_uppercase())
            .size(10.0)
            .color(pal.text_dim),
    );
    ui.add_space(6.0);
}

fn labeled_slider(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    label: &str,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    readout: String,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(110.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
            ui.label(egui::RichText::new(label).size(11.5).color(pal.text_secondary));
        });
        let resp = ui.add(egui::Slider::new(val, range).show_value(false));
        if resp.changed() {
            changed = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                egui::RichText::new(readout)
                    .font(FontId::monospace(11.0))
                    .color(pal.text_muted),
            );
        });
    });
    ui.add_space(4.0);
    changed
}

fn route_summary_block(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    title: &str,
    rules: &str,
    dot_color: Color32,
) {
    let lines: Vec<&str> = rules
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    ui.horizontal(|ui| {
        let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        ui.painter().circle_filled(dr.center(), 3.2, dot_color);
        ui.label(egui::RichText::new(title).size(12.0).color(pal.text_primary));
        ui.label(
            egui::RichText::new(format!("({})", lines.len()))
                .font(FontId::monospace(10.5))
                .color(pal.text_dim),
        );
    });
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(pal.bg_canvas)
        .stroke(Stroke::new(1.0_f32, pal.border_hairline))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if lines.is_empty() {
                ui.label(
                    egui::RichText::new("No rules")
                        .font(FontId::monospace(11.0))
                        .color(pal.text_dim),
                );
            } else {
                ui.label(
                    egui::RichText::new(lines.join("\n"))
                        .font(FontId::monospace(11.0))
                        .color(pal.text_secondary),
                );
            }
        });
}

fn latency_color(ms: Option<i64>, pal: &ThemePalette) -> Color32 {
    match ms {
        Some(v) if v > 0 && v < 180 => pal.status_low,
        Some(v) if v >= 180 && v < 400 => pal.status_mid,
        Some(v) if v >= 400 => pal.status_high,
        _ => pal.status_idle,
    }
}

fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn color_to_rgb01(c: Color32) -> [f32; 3] {
    [
        c.r() as f32 / 255.0,
        c.g() as f32 / 255.0,
        c.b() as f32 / 255.0,
    ]
}

fn parse_hex_color(hex: &str) -> Option<Color32> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn parse_hex_rgb01(hex: &str) -> Option<[f32; 3]> {
    parse_hex_color(hex).map(color_to_rgb01)
}

#[cfg(windows)]
fn apply_windows_rounded_corners(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };

    if let Ok(wh) = cc.window_handle() {
        if let RawWindowHandle::Win32(win32) = wh.as_raw() {
            let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
            let pref: i32 = DWMWCP_ROUND;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    &pref as *const i32 as *const core::ffi::c_void,
                    core::mem::size_of::<i32>() as u32,
                );
            }
        }
    }
}
