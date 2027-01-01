use crate::features_ui::{ClipboardToastState, PingHistory, SmartProfilesStore};
use crate::shader_view::{self, GlassUniformParams};
use crate::tray::{TrayCommand, TrayHandle};
use aether_core::{elevation, AetherEngine, EngineSnapshot, SimpleProfile, SimpleRoute};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Layout, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2, ViewportCommand,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const COMPACT_WIDTH: f32 = 380.0;
pub const EXPANDED_WIDTH: f32 = 980.0;
pub const WINDOW_HEIGHT: f32 = 580.0;

const TITLEBAR_HEIGHT: f32 = 38.0;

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
            ProTab::Nodes => "Серверы",
            ProTab::Routing => "Маршруты",
            ProTab::Subscriptions => "Подписки",
            ProTab::Logs => "Журнал",
            ProTab::Appearance => "Оформление",
            ProTab::Settings => "Настройки",
        }
    }
}

pub struct AetherApp {
    engine: AetherEngine,
    theme: NativeThemeConfig,
    tray: Option<TrayHandle>,
    ping_history: PingHistory,
    clipboard_toast: ClipboardToastState,
    smart_profiles: SmartProfilesStore,
    prev_testing_latency: bool,
    pro_expanded: bool,
    active_tab: ProTab,
    selected_route_id: Option<i64>,

    // Inputs
    uri_input: String,
    sub_url_input: String,
    node_filter: String,
    import_open: bool,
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

    // Cached smooth CSS-equivalent radial gradient textures (zero banding / zero alpha stacking!)
    orb_halo_tex: Option<egui::TextureHandle>,
    orb_disc_tex: Option<egui::TextureHandle>,

    // Lifecycle
    shutdown_done: bool,
}

impl AetherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        if let Some(gl) = cc.gl.as_ref() {
            shader_view::init_glass_resources(gl);
        }

        // Apply subtle rounded corners on Windows 11 when supported
        #[cfg(windows)]
        apply_windows_rounded_corners(cc);

        setup_windows_fonts(&cc.egui_ctx);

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
            tray: TrayHandle::start(),
            ping_history: PingHistory::load(),
            clipboard_toast: ClipboardToastState::default(),
            smart_profiles: SmartProfilesStore::load(),
            prev_testing_latency: false,
            pro_expanded: false,
            active_tab: ProTab::Nodes,
            selected_route_id: None,
            uri_input: String::new(),
            sub_url_input: String::new(),
            node_filter: String::new(),
            import_open: false,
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
            orb_halo_tex: Some(make_radial_texture(
                &cc.egui_ctx,
                "orb_halo",
                192,
                0.5,
                0.5,
                0.5,
                |t| (1.0 - t).powf(2.6) * 0.22,
            )),
            orb_disc_tex: Some(make_radial_texture(
                &cc.egui_ctx,
                "orb_disc",
                128,
                0.5,
                0.88,
                0.55,
                |t| (1.0 - t).powf(2.1) * 0.16,
            )),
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
    // Floating Titlebar (38px, draggable, zero border in Compact mode)
    // -------------------------------------------------------------------------

    fn draw_titlebar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot, bar_rect: Rect) {
        let bar_resp = ui.interact(bar_rect, Id::new("titlebar_drag"), Sense::click_and_drag());
        let painter = ui.painter();

        // In Pro mode only, whisper-thin border on the right pane header (matching v0.2.2)
        if self.pro_expanded {
            painter.line_segment(
                [
                    Pos2::new(bar_rect.left() + COMPACT_WIDTH, bar_rect.bottom() - 0.5),
                    Pos2::new(bar_rect.right(), bar_rect.bottom() - 0.5),
                ],
                Stroke::new(1.0_f32, pal.border_hairline),
            );
        }

        // Left: crisp lowercase "aether" wordmark (zero clutter, zero status dot)
        painter.text(
            Pos2::new(bar_rect.left() + 20.0, bar_rect.center().y),
            Align2::LEFT_CENTER,
            "aether",
            FontId::new(14.0, FontFamily::Name("semibold".into())),
            pal.text_primary,
        );

        // Compact mode: optional whisper-quiet centered status notice
        if !self.pro_expanded {
            let notice = snap
                .notice
                .as_deref()
                .filter(|s| !s.trim().is_empty());
            if let Some(text) = notice {
                painter.text(
                    Pos2::new(bar_rect.center().x, bar_rect.center().y),
                    Align2::CENTER_CENTER,
                    truncate_str(text, 28),
                    FontId::new(11.0, FontFamily::Proportional),
                    pal.text_secondary,
                );
            }
        }

        // Right controls matching v0.2.2: [mini capsule] [pro dot] [—] [×]
        let close_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 26.0, bar_rect.center().y),
            Vec2::new(28.0, 26.0),
        );
        let min_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 56.0, bar_rect.center().y),
            Vec2::new(28.0, 26.0),
        );
        let pro_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 86.0, bar_rect.center().y),
            Vec2::new(28.0, 26.0),
        );

        let close_resp = ui.interact(close_rect, Id::new("tb_close"), Sense::click());
        let min_resp = ui.interact(min_rect, Id::new("tb_min"), Sense::click());
        let pro_resp = ui.interact(pro_rect, Id::new("tb_pro"), Sense::click());

        // Pro dot toggle (12px outer ring when Pro is active, crisp 4.5px dot)
        if pro_resp.hovered() {
            painter.rect_filled(pro_rect, CornerRadius::same(6), pal.surface_hover);
        }
        if self.pro_expanded {
            painter.circle_stroke(
                pro_rect.center(),
                6.0,
                Stroke::new(1.0_f32, pal.border_rim_bright),
            );
        }
        painter.circle_filled(
            pro_rect.center(),
            2.25,
            if self.pro_expanded {
                pal.text_primary
            } else if pro_resp.hovered() {
                pal.text_primary
            } else {
                pal.text_muted
            },
        );

        // Minimize (10px hairline)
        if min_resp.hovered() {
            painter.rect_filled(min_rect, CornerRadius::same(6), pal.surface_hover);
        }
        painter.line_segment(
            [
                Pos2::new(min_rect.center().x - 5.0, min_rect.center().y),
                Pos2::new(min_rect.center().x + 5.0, min_rect.center().y),
            ],
            Stroke::new(
                1.1_f32,
                if min_resp.hovered() {
                    pal.text_primary
                } else {
                    pal.text_secondary
                },
            ),
        );

        // Close (10px crisp ×)
        if close_resp.hovered() {
            painter.rect_filled(close_rect, CornerRadius::same(6), pal.surface_hover);
        }
        let x_col = if close_resp.hovered() {
            pal.text_primary
        } else {
            pal.text_secondary
        };
        let xc = close_rect.center();
        painter.line_segment(
            [Pos2::new(xc.x - 4.0, xc.y - 4.0), Pos2::new(xc.x + 4.0, xc.y + 4.0)],
            Stroke::new(1.15_f32, x_col),
        );
        painter.line_segment(
            [Pos2::new(xc.x + 4.0, xc.y - 4.0), Pos2::new(xc.x - 4.0, xc.y + 4.0)],
            Stroke::new(1.15_f32, x_col),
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
    // Left Pane (380×580 FULL HEIGHT): WGSL Glass Shader + Connect Orb + Pill
    // -------------------------------------------------------------------------

    fn draw_left_pane(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot, rect: Rect) {
        self.step_animation(ctx, snap, rect);

        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, CornerRadius::ZERO, pal.bg_canvas);

        // Full-height transparent blown-glass WGSL shader behind floating Titlebar/Orb/Pill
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
            painter.add(shader_view::glass_paint_callback(rect, params));
        }

        // Floating live connected app pills + animated Bezier traffic streams across ALL 9 visuals
        self.draw_app_flow_overlay(ctx, ui, &painter, pal, snap, rect);

        // Exact v0.2.2 geometry (harmoniously spaced on taller fullscreen windows):
        let pill_bottom_pad = if rect.height() > 740.0 { 26.0 } else { 20.0 };
        let orb_gap = if rect.height() > 740.0 { 36.0 } else { 18.0 };
        let pill_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 20.0, rect.bottom() - pill_bottom_pad - 42.0),
            Pos2::new(rect.right() - 20.0, rect.bottom() - pill_bottom_pad),
        );
        let orb_center = Pos2::new(rect.center().x, pill_rect.top() - orb_gap - 80.0);
        let outer_r = 62.0; // 124px outer specular rim
        let inner_r = 54.0; // 108px inner frosted disc
        let orb_rect = Rect::from_center_size(orb_center, Vec2::splat(outer_r * 2.0));
        let orb_resp = ui.interact(orb_rect, Id::new("connect_orb"), Sense::click());
        if orb_resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let is_connected = snap.connection_state == "connected";
        let is_connecting = snap.connection_state == "connecting";
        let is_disconnecting = snap.connection_state == "disconnecting";
        let is_active = is_connected || is_connecting;
        let hover_t = orb_resp.hovered();
        let down_t = orb_resp.is_pointer_button_down_on();
        let scale = if down_t { 0.965 } else { 1.0 };
        let draw_outer = outer_r * scale;
        let draw_inner = inner_r * scale;

        // Layer 1: Smooth radial ambient halo (single GPU texture, matches CSS radial-gradient)
        if let Some(tex) = &self.orb_halo_tex {
            let halo_alpha = if is_connected {
                0.78 + 0.22 * (self.sim_time * 1.3).sin().abs()
            } else if is_connecting {
                0.68 + 0.26 * (self.sim_time * 3.1).sin().abs()
            } else {
                0.38
            };
            let halo_rect = Rect::from_center_size(orb_center, Vec2::splat(draw_outer * 2.0 + 48.0));
            let tint = if pal.is_light {
                Color32::from_rgba_unmultiplied(18, 22, 34, (halo_alpha * 165.0).round() as u8)
            } else {
                Color32::from_rgba_unmultiplied(245, 247, 250, (halo_alpha * 255.0).round() as u8)
            };
            painter.image(
                tex.id(),
                halo_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );
        }

        // Layer 2: Outer 124px top-lit specular gradient rim (matches CSS linear-gradient 172deg)
        draw_specular_ring(
            &painter,
            orb_center,
            draw_outer,
            1.35,
            is_active || hover_t,
            pal.is_light,
        );

        // Layer 2b: Delicate rotating pearl conic shimmer arc while connecting
        if is_connecting || is_disconnecting {
            let start_ang = self.sim_time * 3.9;
            let segs = 28;
            let span = 2.4;
            for i in 0..segs {
                let f0 = i as f32 / segs as f32;
                let f1 = (i + 1) as f32 / segs as f32;
                let a0 = start_ang + span * f0;
                let a1 = start_ang + span * f1;
                let alpha = (f1 * f1 * 210.0).round() as u8;
                painter.line_segment(
                    [
                        Pos2::new(orb_center.x + a0.cos() * draw_outer, orb_center.y + a0.sin() * draw_outer),
                        Pos2::new(orb_center.x + a1.cos() * draw_outer, orb_center.y + a1.sin() * draw_outer),
                    ],
                    Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(244, 247, 252, alpha)),
                );
            }
        }

        // Layer 3: Recessed channel
        painter.circle_filled(
            orb_center,
            draw_outer - 1.2,
            pal.bg_canvas,
        );

        // Layer 4: Inner frosted disc (dark obsidian center + soft bottom pearl sheen)
        let inner_base = if pal.is_light {
            Color32::from_rgba_unmultiplied(244, 246, 250, if is_active { 232 } else { 205 })
        } else if is_active {
            Color32::from_rgba_unmultiplied(12, 13, 17, 232)
        } else {
            Color32::from_rgba_unmultiplied(9, 9, 13, 236)
        };
        painter.circle_filled(orb_center, draw_inner, inner_base);

        // Subtle radial bottom pearl sheen inside the orb (single clipped radial texture, zero stacking)
        if let Some(tex) = &self.orb_disc_tex {
            let disc_rect = Rect::from_center_size(orb_center, Vec2::splat(draw_inner * 2.0));
            let sheen_alpha: f32 = if is_active { 1.0 } else { 0.42 };
            let sheen_tint = if pal.is_light {
                Color32::from_rgba_unmultiplied(255, 255, 255, (sheen_alpha * 255.0).round() as u8)
            } else {
                Color32::from_rgba_unmultiplied(245, 247, 252, (sheen_alpha * 255.0).round() as u8)
            };
            painter.image(
                tex.id(),
                disc_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                sheen_tint,
            );
        }

        // Crisp inner hairline rim (bright top-edge specular inset)
        painter.circle_stroke(
            orb_center,
            draw_inner,
            Stroke::new(
                1.0_f32,
                if pal.is_light {
                    Color32::from_rgba_unmultiplied(18, 22, 34, if is_active { 48 } else { 26 })
                } else if is_active {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 58)
                } else if hover_t {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 34)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                },
            ),
        );

        // Layer 5: Pure monochrome label + tabular uptime (NO dot inside, NO "Tap to connect"!)
        let orb_label = match snap.connection_state.as_str() {
            "connected" => "Connected",
            "connecting" => "Connecting",
            "disconnecting" => "Disconnecting",
            _ => "Disconnected",
        };
        painter.text(
            Pos2::new(orb_center.x, orb_center.y - 6.0),
            Align2::CENTER_CENTER,
            orb_label,
            FontId::new(16.5, FontFamily::Proportional),
            if is_active || hover_t {
                pal.text_primary
            } else {
                pal.text_secondary
            },
        );

        let sub_text = if is_connected {
            format_uptime(snap.uptime_secs)
        } else if is_connecting {
            "Handshaking".to_string()
        } else if is_disconnecting {
            "Closing".to_string()
        } else {
            "Standby".to_string()
        };
        painter.text(
            Pos2::new(orb_center.x, orb_center.y + 16.0),
            Align2::CENTER_CENTER,
            sub_text,
            FontId::new(
                if is_connected { 11.5 } else { 10.5 },
                if is_connected {
                    FontFamily::Monospace
                } else {
                    FontFamily::Proportional
                },
            ),
            if is_connected {
                Color32::from_rgb(0x8A, 0x8A, 0x94)
            } else {
                Color32::from_rgb(0x5C, 0x5C, 0x66)
            },
        );

        if orb_resp.clicked() {
            self.trigger_pulse();
            self.engine.toggle_connection();
        }

        // Bottom Node Selector Pill (matches v0.2.2 pixel-for-pixel: h=42, mx=20, mb=20, zero border on Auto!)
        let auto_rect = Rect::from_center_size(
            Pos2::new(pill_rect.right() - 88.0, pill_rect.center().y),
            Vec2::new(48.0, 24.0),
        );

        let pill_resp = ui.interact(pill_rect, Id::new("node_selector_pill"), Sense::click());
        let auto_resp = ui.interact(auto_rect, Id::new("node_selector_auto"), Sense::click());
        if pill_resp.hovered() || auto_resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let pill_bg = if pill_resp.hovered() && !auto_resp.hovered() {
            pal.surface_hover
        } else {
            pal.surface_glass
        };
        painter.rect(
            pill_rect,
            CornerRadius::same(10),
            pill_bg,
            Stroke::new(
                1.0_f32,
                if pill_resp.hovered() {
                    pal.border_rim_bright
                } else {
                    pal.border_rim
                },
            ),
            StrokeKind::Inside,
        );

        let active_name = if !snap.active_profile_name.is_empty() {
            snap.active_profile_name.as_str()
        } else if snap.profiles.is_empty() {
            "No servers"
        } else {
            "Select server"
        };
        let lat_dot = latency_color(snap.active_latency_ms, &pal);
        painter.circle_filled(Pos2::new(pill_rect.left() + 14.0, pill_rect.center().y), 2.75, lat_dot);

        // Clip server name cleanly before the Auto button
        let name_clip = Rect::from_min_max(
            Pos2::new(pill_rect.left() + 26.0, pill_rect.top()),
            Pos2::new(auto_rect.left() - 6.0, pill_rect.bottom()),
        );
        painter.with_clip_rect(name_clip).text(
            Pos2::new(pill_rect.left() + 26.0, pill_rect.center().y),
            Align2::LEFT_CENTER,
            active_name,
            FontId::new(13.5, FontFamily::Proportional),
            with_alpha(pal.text_primary, if pill_resp.hovered() { 255 } else { 230 }),
        );

        // Borderless ⚡ Auto button inside pill (matches v0.2.2)
        if !snap.profiles.is_empty() {
            if auto_resp.hovered() {
                painter.rect_filled(auto_rect, CornerRadius::same(5), pal.surface_active);
            }
            painter.text(
                auto_rect.center(),
                Align2::CENTER_CENTER,
                if snap.testing_latency { "..." } else { "⚡ Auto" },
                FontId::new(10.5, FontFamily::Proportional),
                if auto_resp.hovered() {
                    pal.text_primary
                } else {
                    pal.text_muted
                },
            );
        }

        // Latency readout + thin chevron
        let ms_text = match snap.active_latency_ms {
            Some(ms) if ms > 0 => format!("{ms}ms"),
            _ if snap.profiles.is_empty() => "Import".to_string(),
            _ => "—".to_string(),
        };
        painter.text(
            Pos2::new(pill_rect.right() - 28.0, pill_rect.center().y),
            Align2::RIGHT_CENTER,
            ms_text,
            FontId::new(12.0, FontFamily::Proportional),
            pal.text_secondary,
        );
        let ch = Pos2::new(pill_rect.right() - 15.0, pill_rect.center().y);
        let ch_col = if pill_resp.hovered() {
            pal.text_primary
        } else {
            pal.text_muted
        };
        painter.line_segment(
            [Pos2::new(ch.x - 3.5, ch.y - 1.5), Pos2::new(ch.x, ch.y + 2.0)],
            Stroke::new(1.25_f32, ch_col),
        );
        painter.line_segment(
            [Pos2::new(ch.x, ch.y + 2.0), Pos2::new(ch.x + 3.5, ch.y - 1.5)],
            Stroke::new(1.25_f32, ch_col),
        );

        if auto_resp.clicked() && !snap.profiles.is_empty() {
            self.engine.auto_best();
        } else if pill_resp.clicked() {
            self.active_tab = ProTab::Nodes;
            self.set_pro_expanded(ctx, true);
        }
    }

    // Floating live connected app pills with Bezier traffic pulses across ALL 9 visuals.
    fn draw_app_flow_overlay(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        pal: ThemePalette,
        snap: &EngineSnapshot,
        rect: Rect,
    ) {
        if snap.connection_state != "connected" || snap.connections.is_empty() {
            return;
        }
        let area = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + TITLEBAR_HEIGHT + 6.0),
            Pos2::new(rect.right(), rect.bottom() - 210.0),
        );
        if area.height() < 120.0 {
            return;
        }

        // (is_left, pill_y_pct, target_x_pct, target_y_pct, bend_y) tailored to each of the 9 WGSL visuals
        let slots: [(bool, f32, f32, f32, f32); 6] = match self.theme.hero_mode {
            // 0/1/2: diagonal S-ribbon
            0 | 1 | 2 => [
                (true, 0.26, 0.36, 0.50, 0.10),
                (false, 0.18, 0.68, 0.26, -0.06),
                (true, 0.62, 0.48, 0.42, 0.04),
                (false, 0.50, 0.57, 0.36, 0.06),
                (true, 0.14, 0.58, 0.32, -0.04),
                (false, 0.68, 0.46, 0.50, 0.08),
            ],
            // 3: Trefoil Knot
            3 => [
                (true, 0.24, 0.44, 0.32, 0.03),
                (false, 0.26, 0.56, 0.33, 0.03),
                (true, 0.52, 0.41, 0.46, 0.04),
                (false, 0.54, 0.59, 0.45, 0.04),
                (true, 0.10, 0.49, 0.24, 0.02),
                (false, 0.12, 0.52, 0.25, 0.02),
            ],
            // 4: Orbital Rings
            4 => [
                (true, 0.22, 0.37, 0.34, -0.06),
                (false, 0.22, 0.63, 0.34, -0.06),
                (true, 0.48, 0.33, 0.42, 0.06),
                (false, 0.48, 0.67, 0.42, 0.06),
                (true, 0.66, 0.43, 0.50, 0.08),
                (false, 0.66, 0.57, 0.50, 0.08),
            ],
            // 5: Glass Horizon Wave
            5 => [
                (true, 0.18, 0.28, 0.42, 0.06),
                (false, 0.18, 0.72, 0.42, 0.06),
                (true, 0.64, 0.38, 0.44, -0.06),
                (false, 0.64, 0.62, 0.44, -0.06),
                (true, 0.08, 0.46, 0.40, 0.08),
                (false, 0.08, 0.54, 0.40, 0.08),
            ],
            // 6: Liquid Lens
            6 => [
                (true, 0.24, 0.37, 0.34, -0.03),
                (false, 0.24, 0.63, 0.34, -0.03),
                (true, 0.52, 0.36, 0.44, 0.03),
                (false, 0.52, 0.64, 0.44, 0.03),
                (true, 0.10, 0.44, 0.26, -0.02),
                (false, 0.10, 0.56, 0.26, -0.02),
            ],
            // 7: Mobius Glass
            7 => [
                (true, 0.22, 0.39, 0.34, 0.04),
                (false, 0.24, 0.62, 0.35, -0.04),
                (true, 0.54, 0.38, 0.46, -0.04),
                (false, 0.52, 0.61, 0.45, 0.04),
                (true, 0.10, 0.48, 0.26, 0.02),
                (false, 0.68, 0.51, 0.52, 0.05),
            ],
            // 8: Traffic Aurora
            8 => [
                (true, 0.18, 0.29, 0.30, -0.05),
                (false, 0.18, 0.71, 0.30, -0.05),
                (true, 0.40, 0.36, 0.41, -0.03),
                (false, 0.40, 0.64, 0.41, -0.03),
                (true, 0.62, 0.43, 0.50, 0.02),
                (false, 0.62, 0.57, 0.50, 0.02),
            ],
            // none: gently flows downward toward Connect Orb
            _ => [
                (true, 0.30, 0.48, 0.74, 0.12),
                (false, 0.30, 0.52, 0.74, 0.12),
                (true, 0.52, 0.46, 0.78, 0.08),
                (false, 0.52, 0.54, 0.78, 0.08),
                (true, 0.14, 0.49, 0.70, 0.14),
                (false, 0.14, 0.51, 0.70, 0.14),
            ],
        };

        let mut clicked_any = false;
        let flow_speed = 0.48 + self.smooth_traffic * 0.75;

        for (i, conn) in snap.connections.iter().take(slots.len()).enumerate() {
            let (is_left, y_pct, tx_pct, ty_pct, bend) = slots[i];
            let lower = conn.outbound.to_ascii_lowercase();
            let col = if lower.contains("direct") || lower.contains("bypass") || lower == "freedom"
            {
                Color32::from_rgb(0x4E, 0xA8, 0x85)
            } else if lower.contains("block") || lower.contains("reject") || lower == "blackhole" {
                Color32::from_rgb(0xC0, 0x6C, 0x6C)
            } else {
                Color32::from_rgb(0x7D, 0xD3, 0xFC)
            };

            let label = truncate_str(&conn.label, 13);
            let font = FontId::new(10.5, FontFamily::Proportional);
            let galley = painter.layout_no_wrap(label.clone(), font.clone(), pal.text_primary);
            let pill_w = (galley.size().x + 26.0).clamp(52.0, 118.0);
            let pill_h = 23.0;
            let py = area.top() + area.height() * y_pct;
            let pill_rect = if is_left {
                Rect::from_min_size(Pos2::new(area.left() + 14.0, py - pill_h * 0.5), Vec2::new(pill_w, pill_h))
            } else {
                Rect::from_min_size(
                    Pos2::new(area.right() - 14.0 - pill_w, py - pill_h * 0.5),
                    Vec2::new(pill_w, pill_h),
                )
            };

            let start = Pos2::new(
                if is_left { pill_rect.right() } else { pill_rect.left() },
                pill_rect.center().y,
            );
            let end = Pos2::new(area.left() + area.width() * tx_pct, area.top() + area.height() * ty_pct);
            let c1 = Pos2::new(
                start.x + if is_left { area.width() * 0.14 } else { -area.width() * 0.14 },
                start.y + area.height() * bend,
            );
            let c2 = Pos2::new(
                end.x + if is_left { -area.width() * 0.08 } else { area.width() * 0.08 },
                end.y - area.height() * bend * 0.4,
            );

            // Subtle curve track
            painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                [start, c1, c2, end],
                false,
                Color32::TRANSPARENT,
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 38),
                ),
            ));

            // Travelling glowing energy pulse along the cubic Bezier
            let t = (self.sim_time * flow_speed + i as f32 * 0.29).fract();
            let mt = 1.0 - t;
            let px = mt * mt * mt * start.x
                + 3.0 * mt * mt * t * c1.x
                + 3.0 * mt * t * t * c2.x
                + t * t * t * end.x;
            let py_dot = mt * mt * mt * start.y
                + 3.0 * mt * mt * t * c1.y
                + 3.0 * mt * t * t * c2.y
                + t * t * t * end.y;
            let dot_pos = Pos2::new(px, py_dot);
            painter.circle_filled(
                dot_pos,
                4.2,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 52),
            );
            painter.circle_filled(
                dot_pos,
                1.9,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 215),
            );
            painter.circle_filled(
                end,
                2.2,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 150),
            );

            // Frosted obsidian pill
            let resp = ui.interact(pill_rect, Id::new(("flow_pill", i, &conn.label)), Sense::click());
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                clicked_any = true;
            }
            let bg = if resp.hovered() {
                Color32::from_rgba_unmultiplied(20, 20, 28, 224)
            } else {
                Color32::from_rgba_unmultiplied(11, 11, 16, 188)
            };
            let border = if resp.hovered() {
                Color32::from_rgba_unmultiplied(255, 255, 255, 62)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 26)
            };
            painter.rect(pill_rect, CornerRadius::same(12), bg, Stroke::new(1.0_f32, border), StrokeKind::Inside);
            painter.circle_filled(Pos2::new(pill_rect.left() + 10.0, pill_rect.center().y), 2.5, col);
            painter.text(
                Pos2::new(pill_rect.left() + 18.0, pill_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                font,
                pal.text_primary,
            );
        }

        if clicked_any {
            self.active_tab = ProTab::Routing;
            self.set_pro_expanded(ctx, true);
        }
    }

    // -------------------------------------------------------------------------
    // Right Pane (600px, pure #060608 borderless Pro Mode matching v0.2.2)
    // -------------------------------------------------------------------------

    fn draw_pro_pane(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot, rect: Rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, pal.bg_canvas);
        painter.line_segment(
            [Pos2::new(rect.left() + 0.5, rect.top()), Pos2::new(rect.left() + 0.5, rect.bottom())],
            Stroke::new(1.0_f32, pal.border_hairline),
        );

        let content_w = (rect.width() - 48.0).min(920.0).max(200.0);
        let side_pad = ((rect.width() - content_w) * 0.5).max(24.0);
        let inner = Rect::from_min_max(
            Pos2::new(rect.left() + side_pad, rect.top() + TITLEBAR_HEIGHT),
            Pos2::new(rect.right() - side_pad, rect.bottom() - 44.0),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));

        // 48px underline tab bar matching v0.2.2
        let tab_bar_h = 48.0;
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
            let font = FontId::new(12.5, FontFamily::Proportional);
            let galley = child.painter().layout_no_wrap(
                label.to_string(),
                font.clone(),
                pal.text_primary,
            );
            let w = galley.size().x;
            let r = Rect::from_min_max(Pos2::new(tx, tb_rect.top()), Pos2::new(tx + w, tb_rect.bottom()));
            let resp = child.interact(r, Id::new(("pro_tab", label)), Sense::click());
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = self.active_tab == tab;
            let col = if active {
                pal.text_primary
            } else if resp.hovered() {
                pal.text_secondary
            } else {
                pal.text_muted
            };
            child.painter().text(
                Pos2::new(r.left(), r.center().y),
                Align2::LEFT_CENTER,
                label,
                font,
                col,
            );
            if active {
                child.painter().line_segment(
                    [
                        Pos2::new(r.left(), r.bottom() - 1.0),
                        Pos2::new(r.right(), r.bottom() - 1.0),
                    ],
                    Stroke::new(1.5_f32, pal.text_primary),
                );
            }
            if resp.clicked() {
                self.active_tab = tab;
            }
            tx += w + 20.0;
        }

        let body_rect = Rect::from_min_max(
            Pos2::new(inner.left(), tb_rect.bottom() + 12.0),
            Pos2::new(inner.right(), inner.bottom()),
        );
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));

        match self.active_tab {
            ProTab::Nodes => self.draw_nodes_tab(ctx, &mut body, pal, snap),
            ProTab::Routing => self.draw_routing_tab(&mut body, pal, snap),
            ProTab::Subscriptions => self.draw_subscriptions_tab(&mut body, pal, snap),
            ProTab::Logs => self.draw_logs_tab(&mut body, pal, snap),
            ProTab::Appearance => self.draw_appearance_tab(ctx, &mut body, pal),
            ProTab::Settings => self.draw_settings_tab(ctx, &mut body, pal, snap),
        }

        // Whisper-thin floating telemetry footer in right pane ONLY (zero divider line, matches v0.2.2)
        let foot_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 24.0, rect.bottom() - 44.0),
            Pos2::new(rect.right() - 28.0, rect.bottom()),
        );
        self.draw_pro_footer(ui, pal, snap, foot_rect);
    }

    fn draw_nodes_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot) {
        // Minimal borderless header row matching v0.2.2: "28 servers"   Автолучший   Тест пинга
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} servers", snap.profiles.len()))
                    .size(11.5)
                    .color(pal.text_muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let test_lbl = if snap.testing_latency {
                    "Тест..."
                } else {
                    "Тест пинга"
                };
                if text_action(ui, &pal, test_lbl, !snap.testing_latency, false).clicked() {
                    self.engine.test_latency();
                }
                ui.add_space(16.0);
                if text_action(ui, &pal, "Автолучший", !snap.testing_latency, true).clicked() {
                    self.engine.auto_best();
                }
                ui.add_space(16.0);
                let imp_lbl = if self.import_open { "Закрыть" } else { "+ Импорт" };
                if text_action(ui, &pal, imp_lbl, true, false).clicked() {
                    self.import_open = !self.import_open;
                }
            });
        });

        // Collapsible import URI row (hidden by default so server list matches v0.2.2's airy simplicity)
        if self.import_open {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let input_w = (ui.available_width() - 88.0).max(160.0);
                let resp = ui.add_sized(
                    Vec2::new(input_w, 30.0),
                    egui::TextEdit::singleline(&mut self.uri_input)
                        .hint_text("vless://, vmess://, trojan://, hysteria2://, https://..."),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ghost_button(ui, &pal, "Импорт", !self.uri_input.trim().is_empty()).clicked() || enter {
                    let uri = std::mem::take(&mut self.uri_input);
                    if !uri.trim().is_empty() {
                        self.engine.import_uri(uri);
                        self.import_open = false;
                    }
                }
            });
        }

        ui.add_space(10.0);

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
            ui.add_space(64.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("Нет серверов")
                        .size(13.5)
                        .color(pal.text_secondary),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Нажмите «+ Импорт», чтобы добавить ссылку или подписку")
                        .size(11.5)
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
                    let row_h = 46.0;
                    let (row_rect, row_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), row_h),
                        Sense::click(),
                    );
                    if row_resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let star_rect = Rect::from_center_size(
                        Pos2::new(row_rect.left() + 332.0, row_rect.center().y),
                        Vec2::new(22.0, 22.0),
                    );
                    let star_resp =
                        ui.interact(star_rect, Id::new(("fav_star", p.id)), Sense::click());

                    let painter = ui.painter();
                    if is_active || row_resp.hovered() {
                        painter.rect_filled(
                            row_rect,
                            CornerRadius::same(8),
                            if is_active {
                                pal.surface_hover
                            } else {
                                pal.surface_glass
                            },
                        );
                    }

                    // 5px latency dot
                    painter.circle_filled(
                        Pos2::new(row_rect.left() + 10.0, row_rect.center().y),
                        2.5,
                        latency_color(p.latency_ms, &pal),
                    );

                    // Node name (13.5px crisp Segoe UI, clipped cleanly before protocol column)
                    let name_clip = Rect::from_min_max(
                        Pos2::new(row_rect.left() + 24.0, row_rect.top()),
                        Pos2::new(row_rect.left() + 278.0, row_rect.bottom()),
                    );
                    painter.with_clip_rect(name_clip).text(
                        Pos2::new(row_rect.left() + 24.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        &p.name,
                        FontId::new(13.5, FontFamily::Proportional),
                        if is_active || row_resp.hovered() {
                            pal.text_primary
                        } else {
                            Color32::from_rgb(0xDC, 0xDC, 0xE2)
                        },
                    );

                    // Uppercase micro protocol tag aligned in clean column (matches v0.2.2)
                    painter.text(
                        Pos2::new(row_rect.left() + 286.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        p.protocol.to_uppercase(),
                        FontId::new(10.0, FontFamily::Proportional),
                        Color32::from_rgb(0x66, 0x66, 0x70),
                    );

                    // Favorite star — shown ONLY when favorited or hovering row (matches v0.2.2 restraint!)
                    if is_fav || row_resp.hovered() || star_resp.hovered() {
                        painter.text(
                            star_rect.center(),
                            Align2::CENTER_CENTER,
                            if is_fav { "★" } else { "☆" },
                            FontId::new(12.0, FontFamily::Proportional),
                            if is_fav {
                                pal.text_primary
                            } else if star_resp.hovered() {
                                pal.text_primary
                            } else {
                                pal.text_muted
                            },
                        );
                    }

                    // Right-aligned tabular latency
                    let ms = match p.latency_ms {
                        Some(ms) if ms > 0 => format!("{ms}ms"),
                        _ => "—".to_string(),
                    };
                    painter.text(
                        Pos2::new(row_rect.right() - 8.0, row_rect.center().y),
                        Align2::RIGHT_CENTER,
                        ms,
                        FontId::new(12.5, FontFamily::Proportional),
                        Color32::from_rgb(0x8E, 0x8E, 0x98),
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
                    "Aether Rust (Pure OpenGL · Zero WebView2)",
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
    // Floating Pro-Pane Telemetry Footer (44px, right pane ONLY, zero border)
    // -------------------------------------------------------------------------

    fn draw_pro_footer(&mut self, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot, foot_rect: Rect) {
        let painter = ui.painter();

        let left_text = if let Some(notice) = &snap.notice {
            truncate_str(notice, 52)
        } else if snap.core_state == "failed" {
            "Core error".to_string()
        } else if snap.core_state == "starting" {
            "Starting core...".to_string()
        } else {
            String::new()
        };

        if !left_text.is_empty() {
            let notice_rect = Rect::from_min_max(
                foot_rect.min,
                Pos2::new(foot_rect.center().x + 40.0, foot_rect.bottom()),
            );
            let n_resp = ui.interact(notice_rect, Id::new("footer_notice"), Sense::click());
            painter.text(
                Pos2::new(foot_rect.left(), foot_rect.center().y),
                Align2::LEFT_CENTER,
                left_text,
                FontId::new(11.0, FontFamily::Proportional),
                pal.text_muted,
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
        let speed_text = format!(
            "↓ {:.1} MB/s    ↑ {:.1} MB/s",
            snap.down_bps as f64 / (1024.0 * 1024.0),
            snap.up_bps as f64 / (1024.0 * 1024.0),
        );
        let badge_w = painter
            .layout_no_wrap(
                mode_badge.to_string(),
                FontId::new(11.0, FontFamily::Proportional),
                pal.text_primary,
            )
            .size()
            .x;
        painter.text(
            Pos2::new(foot_rect.right(), foot_rect.center().y),
            Align2::RIGHT_CENTER,
            mode_badge,
            FontId::new(11.0, FontFamily::Proportional),
            if snap.tun_enabled || snap.sysproxy_enabled {
                pal.text_primary
            } else {
                pal.text_muted
            },
        );
        painter.text(
            Pos2::new(foot_rect.right() - badge_w - 18.0, foot_rect.center().y),
            Align2::RIGHT_CENTER,
            speed_text,
            FontId::new(11.5, FontFamily::Proportional),
            pal.text_secondary,
        );
    }
}

impl eframe::App for AetherApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.theme.palette().bg_canvas.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Some(cmd) = self.tray.as_ref().and_then(|t| t.poll()) {
            match cmd {
                TrayCommand::ShowHide => {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayCommand::ToggleConnect => {
                    self.trigger_pulse();
                    self.engine.toggle_connection();
                }
                TrayCommand::AutoBest => {
                    self.engine.auto_best();
                }
                TrayCommand::Quit => {
                    self.shutdown_once();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            self.shutdown_once();
        }

        let pal = self.theme.palette();
        let snap = self.engine.snapshot();

        // Record latency history samples when a ping sweep finishes
        if self.prev_testing_latency && !snap.testing_latency {
            for p in &snap.profiles {
                if let Some(ms) = p.latency_ms {
                    self.ping_history.record(&p.id.to_string(), ms);
                }
            }
            self.ping_history.save();
        }
        self.prev_testing_latency = snap.testing_latency;

        // Poll clipboard ONLY when window gains focus (zero background polling)
        self.clipboard_toast.poll_on_focus(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg_canvas))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                let full = ui.max_rect();
                let _ = ui.allocate_exact_size(full.size(), Sense::hover());

                // Left pane spans FULL height (0..580) seamlessly behind floating Titlebar/Orb/Pill
                // Left hero pane scales harmoniously on wide fullscreen monitors
                let left_w = if self.pro_expanded && full.width() >= 1180.0 {
                    (full.width() * 0.31).clamp(COMPACT_WIDTH, 468.0)
                } else {
                    COMPACT_WIDTH
                };
                let left_rect = Rect::from_min_max(
                    full.min,
                    Pos2::new((full.left() + left_w).min(full.right()), full.bottom()),
                );
                self.draw_left_pane(ctx, ui, pal, &snap, left_rect);

                // Right Pro pane spans remaining width cleanly (centered editorial container inside!)
                if self.pro_expanded && full.width() > left_w + 20.0 {
                    let right_rect = Rect::from_min_max(
                        Pos2::new(left_rect.right(), full.top()),
                        Pos2::new(full.right(), full.bottom()),
                    );
                    self.draw_pro_pane(ctx, ui, pal, &snap, right_rect);
                }

                // Floating 38px Titlebar overlaid seamlessly across the top
                let bar_rect = Rect::from_min_max(full.min, Pos2::new(full.right(), full.top() + TITLEBAR_HEIGHT));
                self.draw_titlebar(ctx, ui, pal, &snap, bar_rect);

                // Subtle 1px outer hairline frame
                ui.painter().rect_stroke(
                    full.shrink(0.5),
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, pal.border_hairline),
                    StrokeKind::Inside,
                );
            });

        self.schedule_adaptive_repaint(ctx, &snap);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if let Some(gl) = gl {
            shader_view::destroy_glass_resources(gl);
        }
        self.shutdown_once();
    }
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
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
    }

    if let Some(segoe_sb) = read_win_font("seguisb.ttf") {
        fonts
            .font_data
            .insert("segoe_sb".to_owned(), Arc::new(segoe_sb));
        fonts
            .families
            .insert(FontFamily::Name("semibold".into()), vec!["segoe_sb".to_owned()]);
    } else {
        fonts
            .families
            .insert(FontFamily::Name("semibold".into()), vec!["segoe_ui".to_owned()]);
    }

    if let Some(consolas) = read_win_font("consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), Arc::new(consolas));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }

    if let Some(emoji) = read_win_font("seguiemj.ttf") {
        fonts.font_data.insert("segoe_emoji".to_owned(), Arc::new(emoji));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .push("segoe_emoji".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn make_radial_texture(
    ctx: &egui::Context,
    name: &str,
    size: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    falloff: impl Fn(f32) -> f32,
) -> egui::TextureHandle {
    let mut pixels = vec![Color32::TRANSPARENT; size * size];
    let inv = 1.0 / (size as f32);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) * inv;
            let v = (y as f32 + 0.5) * inv;
            // For inner disc texture (radius > 0.5? actually check name), mask to circle
            let dx_c = u - 0.5;
            let dy_c = v - 0.5;
            let dist_center = (dx_c * dx_c + dy_c * dy_c).sqrt();
            if name == "orb_disc" && dist_center > 0.495 {
                continue;
            }
            let dx = u - cx;
            let dy = v - cy;
            let t = ((dx * dx + dy * dy).sqrt() / radius).clamp(0.0, 1.0);
            let a = (falloff(t).clamp(0.0, 1.0) * 255.0).round() as u8;
            if a > 0 {
                pixels[y * size + x] = Color32::from_rgba_unmultiplied(255, 255, 255, a);
            }
        }
    }
    let img = egui::ColorImage {
        size: [size, size],
        pixels,
    };
    ctx.load_texture(name, img, egui::TextureOptions::LINEAR)
}

fn draw_specular_ring(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    stroke_w: f32,
    bright: bool,
    is_light: bool,
) {
    let segs = 72;
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let amid = 0.5 * (a0 + a1);
        // sin(amid) = -1 at top (12 o'clock), +1 at bottom (6 o'clock)
        let top_factor = ((-amid.sin()) * 0.5 + 0.5).powf(2.2);
        let bottom_bounce = (amid.sin().max(0.0)).powf(3.0) * 0.32;
        let alpha = if bright {
            (0.10 + top_factor * 0.78 + bottom_bounce).clamp(0.08, 0.92)
        } else {
            (0.06 + top_factor * 0.28 + bottom_bounce * 0.45).clamp(0.05, 0.38)
        };
        let col = if is_light {
            Color32::from_rgba_unmultiplied(18, 22, 34, (alpha * 165.0).round() as u8)
        } else {
            Color32::from_rgba_unmultiplied(245, 247, 250, (alpha * 255.0).round() as u8)
        };
        painter.line_segment(
            [
                Pos2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius),
                Pos2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius),
            ],
            Stroke::new(stroke_w, col),
        );
    }
}

fn text_action(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    label: &str,
    enabled: bool,
    primary: bool,
) -> egui::Response {
    let color = if !enabled {
        pal.text_dim
    } else if primary {
        pal.text_primary
    } else {
        pal.text_secondary
    };
    let resp = ui.add_enabled(
        enabled,
        egui::Label::new(egui::RichText::new(label).size(12.0).color(color))
            .sense(Sense::click()),
    );
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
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
