use crate::features_ui::{self, ClipboardToastAction, ClipboardToastState, PingHistory, SmartProfilesStore};
use crate::shader_view::{self, GlassUniformParams};
use crate::share_bundle::{encode_share_bundle, ShareBundle, ShareBundleSimple};
use crate::tray::{TrayCommand, TrayHandle};
use aether_core::{elevation, AetherEngine, EngineSnapshot, SimpleProfile, SimpleRoute};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Layout, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2, ViewportCommand,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const COMPACT_WIDTH: f32 = 380.0;
pub const EXPANDED_WIDTH: f32 = 980.0;
pub const WINDOW_HEIGHT: f32 = 580.0;
pub const MINI_WIDTH: f32 = 300.0;
pub const MINI_HEIGHT: f32 = 56.0;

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

const THEMES: [ThemePalette; 6] = [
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
        id: "frosted",
        label: "Frosted",
        bg_canvas: Color32::from_rgb(0x08, 0x09, 0x0D),
        bg_elevated: Color32::from_rgb(0x10, 0x12, 0x1A),
        bg_studio: Color32::from_rgb(0x0D, 0x0F, 0x16),
        is_light: false,
        surface_glass: Color32::from_rgba_premultiplied(10, 12, 16, 11),
        surface_hover: Color32::from_rgba_premultiplied(18, 22, 28, 18),
        surface_active: Color32::from_rgba_premultiplied(24, 30, 38, 26),
        border_hairline: Color32::from_rgba_premultiplied(18, 21, 28, 18),
        border_rim: Color32::from_rgba_premultiplied(36, 42, 54, 36),
        border_rim_bright: Color32::from_rgba_premultiplied(78, 88, 108, 76),
        text_primary: Color32::from_rgb(0xF4, 0xF6, 0xFA),
        text_secondary: Color32::from_rgb(0x98, 0xA2, 0xB4),
        text_muted: Color32::from_rgb(0x6A, 0x73, 0x84),
        text_dim: Color32::from_rgb(0x4C, 0x53, 0x62),
        status_low: Color32::from_rgb(0x4E, 0xA8, 0x85),
        status_mid: Color32::from_rgb(0xC4, 0x9B, 0x5F),
        status_high: Color32::from_rgb(0xC0, 0x6C, 0x6C),
        status_idle: Color32::from_rgb(0x5E, 0x64, 0x74),
    },
    ThemePalette {
        id: "frost",
        label: "Frost",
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
    label_ru: &'static str,
    subtitle_ru: &'static str,
    is_ribbon: bool,
}

const HERO_MODES: [HeroModeOption; 10] = [
    HeroModeOption {
        mode: 0,
        label: "Liquid Glass",
        subtitle: "Clear blown borosilicate",
        label_ru: "Жидкое стекло",
        subtitle_ru: "Прозрачный боросиликат",
        is_ribbon: true,
    },
    HeroModeOption {
        mode: 1,
        label: "Chrome Silk",
        subtitle: "Liquid mercury mirror",
        label_ru: "Хромовый шёлк",
        subtitle_ru: "Зеркальная ртутная лента",
        is_ribbon: true,
    },
    HeroModeOption {
        mode: 2,
        label: "Prism Crystal",
        subtitle: "Spectral dispersion",
        label_ru: "Призма-кристалл",
        subtitle_ru: "Спектральная дисперсия",
        is_ribbon: true,
    },
    HeroModeOption {
        mode: 3,
        label: "Obsidian Knot",
        subtitle: "Floating 3D glass",
        label_ru: "Обсидиановый узел",
        subtitle_ru: "Объёмное 3D-стекло",
        is_ribbon: false,
    },
    HeroModeOption {
        mode: 4,
        label: "Orbital Rings",
        subtitle: "Concentric gyro",
        label_ru: "Орбитальные кольца",
        subtitle_ru: "Концентрический гироскоп",
        is_ribbon: false,
    },
    HeroModeOption {
        mode: 5,
        label: "Glass Horizon",
        subtitle: "Minimal curved wave",
        label_ru: "Стеклянный горизонт",
        subtitle_ru: "Плавная световая волна",
        is_ribbon: false,
    },
    HeroModeOption {
        mode: 6,
        label: "Liquid Lens",
        subtitle: "Biconvex optical",
        label_ru: "Жидкая линза",
        subtitle_ru: "Двояковыпуклая оптика",
        is_ribbon: false,
    },
    HeroModeOption {
        mode: 7,
        label: "Mobius Glass",
        subtitle: "Seamless half-twist",
        label_ru: "Лента Мёбиуса",
        subtitle_ru: "Непрерывный полуоборот",
        is_ribbon: false,
    },
    HeroModeOption {
        mode: 8,
        label: "Traffic Aurora",
        subtitle: "Reactive glass arcs",
        label_ru: "Аврора трафика",
        subtitle_ru: "Реактивные световые дуги",
        is_ribbon: false,
    },
    HeroModeOption {
        mode: -1,
        label: "Minimal Off",
        subtitle: "Pure canvas, 0% GPU",
        label_ru: "Без визуала",
        subtitle_ru: "Чистый фон, 0% GPU",
        is_ribbon: false,
    },
];

const ACCENT_SWATCHES: [ColorSwatch; 7] = [
    ColorSwatch { label: "Pearl", hex: "#F4F4F6" },
    ColorSwatch { label: "Ice", hex: "#7DD3FC" },
    ColorSwatch { label: "Emerald", hex: "#4EA885" },
    ColorSwatch { label: "Cobalt", hex: "#60A5FA" },
    ColorSwatch { label: "Amethyst", hex: "#A78BFA" },
    ColorSwatch { label: "Amber", hex: "#E5A95C" },
    ColorSwatch { label: "Rose", hex: "#F06A9B" },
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
    accent_hex: String,
    tint_strength: f32,
    brightness: f32,
    speed: f32,
    ui_scale: f32,
    font_id: String,
    orb_style: String,
    row_density: String,
    backdrop: String,
    sound_enabled: bool,
    locale: String,
    auto_failover: bool,
    resume_reconnect: bool,
    clipboard_watcher: bool,
    auto_check_updates: bool,
    favorites: Vec<i64>,
    hud: crate::hud_overlay::HudConfig,
}

impl Default for NativeThemeConfig {
    fn default() -> Self {
        Self {
            theme_id: "obsidian".to_string(),
            hero_mode: 0,
            tint_hex: "#BFE6F2".to_string(),
            accent_hex: "#F4F4F6".to_string(),
            tint_strength: 0.14,
            brightness: 1.0,
            speed: 1.0,
            ui_scale: 1.0,
            font_id: "inter".to_string(),
            orb_style: "frosted".to_string(),
            row_density: "airy".to_string(),
            backdrop: "none".to_string(),
            sound_enabled: false,
            locale: "ru".to_string(),
            auto_failover: false,
            resume_reconnect: true,
            clipboard_watcher: true,
            auto_check_updates: true,
            favorites: Vec::new(),
            hud: crate::hud_overlay::HudConfig::default(),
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
        if !self.ui_scale.is_finite() {
            self.ui_scale = 1.0;
        }
        self.ui_scale = self.ui_scale.clamp(0.85, 1.5);
        if parse_hex_color(&self.tint_hex).is_none() {
            self.tint_hex = "#BFE6F2".to_string();
        }
        if parse_hex_color(&self.accent_hex).is_none() {
            self.accent_hex = "#F4F4F6".to_string();
        }
        if !matches!(self.orb_style.as_str(), "frosted" | "minimal" | "matte") {
            self.orb_style = "frosted".to_string();
        }
        if !matches!(self.backdrop.as_str(), "none" | "mica" | "acrylic") {
            self.backdrop = "none".to_string();
        }
        if !matches!(self.locale.as_str(), "en" | "ru") {
            self.locale = "ru".to_string();
        }
    }

    fn accent_color(&self, pal: &ThemePalette) -> Color32 {
        let col = parse_hex_color(&self.accent_hex).unwrap_or(pal.text_primary);
        let lum = (col.r() as f32 * 0.2126 + col.g() as f32 * 0.7152 + col.b() as f32 * 0.0722) / 255.0;
        if pal.is_light && lum > 0.72 {
            Color32::from_rgb(0x1C, 0x1E, 0x26)
        } else if !pal.is_light && lum < 0.08 {
            Color32::from_rgb(0xF4, 0xF4, 0xF6)
        } else {
            col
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
    mini_mode: bool,
    active_tab: ProTab,
    last_tab: ProTab,
    selected_route_id: Option<i64>,

    // Inputs
    uri_input: String,
    sub_name_input: String,
    sub_url_input: String,
    sub_form_open: bool,
    node_filter: String,
    import_open: bool,
    log_auto_scroll: bool,
    log_filter: usize, // 0=ALL, 1=INFO, 2=WARN, 3=ERR
    frozen_logs: Vec<String>,
    logs_cleared_len: usize,
    route_bucket: usize, // 0=Direct, 1=Proxy, 2=Block
    route_sub_tab: usize, // 0=Simple, 1=Flow, 2=Connections
    route_check_query: String,
    route_default_proxy: bool,
    route_quick_input: String,
    route_quick_bucket: usize, // 0=Direct, 1=Proxy, 2=Block
    route_raw_mode: bool,
    route_edit_buf: String,
    route_edit_loaded: (i64, usize),
    route_edit_src: String,
    route_dirty: bool,
    route_reset_confirm: bool,
    last_applied_ui_scale: f32,
    pending_scale_resize: bool,
    installed_apps: Vec<aether_core::apps::InstalledApp>,
    apps_loaded: bool,
    apps_loading: bool,
    apps_rx: Option<std::sync::mpsc::Receiver<Vec<aether_core::apps::InstalledApp>>>,
    apps_search: String,
    apps_only_running: bool,
    app_buckets: HashMap<String, usize>,
    preset_name_input: String,
    theme_code_input: String,
    smart_draft_exe: String,
    smart_draft_action: usize,
    local_notice: Option<(String, Instant)>,
    qr_scanning: bool,
    qr_rx: Option<std::sync::mpsc::Receiver<crate::qr_screen::QrScanOutcome>>,
    app_icons: crate::app_icons::AppIconCache,
    flow_stats_period: usize, // 0=Потоки, 1=Сессия, 2=День, 3=Неделя
    last_tray_tooltip_at: Instant,
    last_tray_tooltip: String,
    last_fg_poll_at: Instant,
    active_smart_exe: Option<String>,
    pre_smart_action: Option<String>,

    // Shader animation state (smoothly damped on CPU)
    last_frame: Instant,
    last_dt: f32,
    sim_time: f32,
    smooth_state: f32,
    smooth_energy: f32,
    smooth_traffic: f32,
    smooth_ptr_x: f32,
    smooth_ptr_y: f32,
    pulse_progress: f32,
    pulse_active: bool,
    prev_conn_state: String,

    // Luxury UI motion states (60fps spring-damped, zero abrupt snaps!)
    tab_ind_x: f32,
    tab_ind_w: f32,
    tab_ind_init: bool,
    tab_fade: f32,
    pro_reveal: f32,
    route_sub_ind_x: f32,
    route_sub_ind_w: f32,
    route_sub_init: bool,
    bucket_ind_x: f32,
    bucket_ind_w: f32,
    bucket_init: bool,
    orb_mag_x: f32,
    orb_mag_y: f32,
    orb_scale: f32,
    orb_halo_alpha: f32,
    orb_ring_t: f32,
    orb_conn_arc_alpha: f32,
    orb_label_prev: String,
    orb_label_cur: String,
    orb_label_t: f32,
    uptime_prev: String,
    uptime_cur: String,
    uptime_t: f32,
    toggle_anims: HashMap<&'static str, f32>,
    row_hover_anims: HashMap<i64, f32>,
    sweep_phase: f32,

    // Cached smooth CSS-equivalent radial gradient & specular ring textures (zero banding / zero dotted stepping!)
    orb_halo_tex: Option<egui::TextureHandle>,
    orb_disc_tex: Option<egui::TextureHandle>,
    orb_ring_tex: Option<egui::TextureHandle>,

    // Lifecycle
    shutdown_done: bool,
    quitting: bool,
    hidden_to_tray: bool,
    main_hwnd: isize,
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
        let initial_scale = theme.ui_scale.clamp(0.85, 1.5);
        cc.egui_ctx.set_zoom_factor(initial_scale);
        apply_egui_visuals(&cc.egui_ctx, theme.palette());

        let engine = AetherEngine::with_edition("native");
        let wake_ctx = cc.egui_ctx.clone();
        engine.set_wake_callback(Arc::new(move || {
            wake_ctx.request_repaint();
        }));
        engine.start_background();
        if theme.auto_check_updates {
            engine.check_updates_silent();
        }

        let snap = engine.snapshot();

        let tray = TrayHandle::start();
        let main_hwnd = extract_win32_hwnd(cc);
        if let Some(t) = tray.as_ref() {
            t.set_main_hwnd(main_hwnd);
            let tray_wake_ctx = cc.egui_ctx.clone();
            t.set_wake_callback(Arc::new(move || {
                tray_wake_ctx.request_repaint();
            }));
        }

        Self {
            engine,
            theme,
            tray,
            ping_history: PingHistory::load(),
            clipboard_toast: ClipboardToastState::default(),
            smart_profiles: SmartProfilesStore::load(),
            prev_testing_latency: false,
            pro_expanded: false,
            mini_mode: false,
            active_tab: ProTab::Nodes,
            last_tab: ProTab::Nodes,
            selected_route_id: None,
            uri_input: String::new(),
            sub_name_input: String::new(),
            sub_url_input: String::new(),
            sub_form_open: false,
            node_filter: String::new(),
            import_open: false,
            log_auto_scroll: true,
            log_filter: 0,
            frozen_logs: Vec::new(),
            logs_cleared_len: 0,
            route_bucket: 0,
            route_sub_tab: 0,
            route_check_query: String::new(),
            route_default_proxy: true,
            route_quick_input: String::new(),
            route_quick_bucket: 0,
            route_raw_mode: false,
            route_edit_buf: String::new(),
            route_edit_loaded: (-1, 99),
            route_edit_src: String::new(),
            route_dirty: false,
            route_reset_confirm: false,
            last_applied_ui_scale: initial_scale,
            pending_scale_resize: false,
            installed_apps: Vec::new(),
            apps_loaded: false,
            apps_loading: false,
            apps_rx: None,
            apps_search: String::new(),
            apps_only_running: false,
            app_buckets: HashMap::new(),
            preset_name_input: String::new(),
            theme_code_input: String::new(),
            smart_draft_exe: String::new(),
            smart_draft_action: 0,
            local_notice: None,
            qr_scanning: false,
            qr_rx: None,
            app_icons: crate::app_icons::AppIconCache::new(),
            flow_stats_period: 0,
            last_tray_tooltip_at: Instant::now(),
            last_tray_tooltip: String::new(),
            last_fg_poll_at: Instant::now(),
            active_smart_exe: None,
            pre_smart_action: None,
            last_frame: Instant::now(),
            last_dt: 0.016,
            sim_time: 0.0,
            smooth_state: 0.0,
            smooth_energy: 0.24,
            smooth_traffic: 0.0,
            smooth_ptr_x: 0.0,
            smooth_ptr_y: 0.0,
            pulse_progress: 0.0,
            pulse_active: false,
            prev_conn_state: snap.connection_state,
            tab_ind_x: 0.0,
            tab_ind_w: 50.0,
            tab_ind_init: false,
            tab_fade: 1.0,
            pro_reveal: 0.0,
            route_sub_ind_x: 0.0,
            route_sub_ind_w: 96.0,
            route_sub_init: false,
            bucket_ind_x: 0.0,
            bucket_ind_w: 88.0,
            bucket_init: false,
            orb_mag_x: 0.0,
            orb_mag_y: 0.0,
            orb_scale: 1.0,
            orb_halo_alpha: 0.38,
            orb_ring_t: 0.0,
            orb_conn_arc_alpha: 0.0,
            orb_label_prev: "Disconnected".to_string(),
            orb_label_cur: "Disconnected".to_string(),
            orb_label_t: 1.0,
            uptime_prev: "00:00:00".to_string(),
            uptime_cur: "00:00:00".to_string(),
            uptime_t: 1.0,
            toggle_anims: HashMap::new(),
            row_hover_anims: HashMap::new(),
            sweep_phase: 0.0,
            orb_halo_tex: Some(make_radial_texture(
                &cc.egui_ctx,
                "orb_halo",
                192,
                0.5,
                0.5,
                0.5,
                |t| (1.0 - t).powf(2.6) * 0.16,
            )),
            orb_disc_tex: Some(make_radial_texture(
                &cc.egui_ctx,
                "orb_disc",
                192,
                0.5,
                0.92,
                0.85,
                |t| (1.0 - t).powf(2.4) * 0.085,
            )),
            orb_ring_tex: Some(make_specular_ring_texture(&cc.egui_ctx, "orb_ring", 256)),
            shutdown_done: false,
            quitting: false,
            hidden_to_tray: false,
            main_hwnd,
        }
    }

    fn push_local_notice(&mut self, msg: impl Into<String>) {
        self.local_notice = Some((msg.into(), Instant::now()));
    }

    fn start_qr_scan(&mut self, ctx: &egui::Context) {
        if self.qr_scanning {
            return;
        }
        self.qr_scanning = true;
        let hwnd = self.main_hwnd;
        let (tx, rx) = std::sync::mpsc::channel();
        self.qr_rx = Some(rx);
        let wake_ctx = ctx.clone();
        self.push_local_notice("Сканирование QR с экрана...");
        std::thread::spawn(move || {
            let outcome = crate::qr_screen::scan_screen_qr_blocking(hwnd);
            let _ = tx.send(outcome);
            wake_ctx.request_repaint();
        });
    }

    fn poll_qr_scan(&mut self, snap: &EngineSnapshot) {
        let Some(ref rx) = self.qr_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(outcome) => {
                self.qr_scanning = false;
                self.qr_rx = None;
                match outcome {
                    crate::qr_screen::QrScanOutcome::Subscription { name, url } => {
                        self.engine.add_group(name.clone(), Some(url));
                        self.sub_form_open = false;
                        self.push_local_notice(format!("Подписка добавлена по QR: {name}"));
                    }
                    crate::qr_screen::QrScanOutcome::Profile { uri } => {
                        self.engine.import_uri(uri);
                        self.import_open = false;
                        self.push_local_notice("Сервер импортирован по QR");
                    }
                    crate::qr_screen::QrScanOutcome::Bundle(b) => {
                        if let Some(sub_url) = b.sub_url.clone() {
                            self.engine.add_group(b.name.clone(), Some(sub_url));
                        } else if let Some(node_uri) = b.node_uri.clone() {
                            self.engine.import_uri(node_uri);
                        }
                        if let Some(simple) = b.simple {
                            if let Some(rt) = snap
                                .routes
                                .iter()
                                .find(|r| r.active)
                                .or_else(|| snap.routes.first())
                            {
                                let def_out = b.default_outbound.unwrap_or(rt.default_outbound);
                                self.engine.update_route_simple(
                                    rt.id,
                                    simple.direct,
                                    simple.proxy,
                                    simple.block,
                                    def_out.into(),
                                );
                            }
                        }
                        self.sub_form_open = false;
                        self.import_open = false;
                        self.push_local_notice(format!("Пакет импортирован: {}", b.name));
                    }
                    crate::qr_screen::QrScanOutcome::NotFound => {
                        self.push_local_notice("QR-код на экране не найден");
                    }
                    crate::qr_screen::QrScanOutcome::Error(msg) => {
                        self.push_local_notice(msg);
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.qr_scanning = false;
                self.qr_rx = None;
            }
        }
    }

    fn start_apps_load(&mut self, ctx: &egui::Context) {
        if self.apps_loading {
            return;
        }
        self.apps_loading = true;
        let (tx, rx) = std::sync::mpsc::channel();
        self.apps_rx = Some(rx);
        let wake_ctx = ctx.clone();
        std::thread::spawn(move || {
            let apps = aether_core::apps::list_installed_apps();
            let _ = tx.send(apps);
            wake_ctx.request_repaint();
        });
    }

    fn poll_apps_load(&mut self) {
        let Some(ref rx) = self.apps_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(apps) => {
                self.installed_apps = apps;
                self.apps_loaded = true;
                self.apps_loading = false;
                self.apps_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.apps_loaded = true;
                self.apps_loading = false;
                self.apps_rx = None;
            }
        }
    }

    fn apply_rule_to_active_route(&mut self, snap: &EngineSnapshot, rule_token: &str, target_bucket: usize) {
        let Some(rt) = self
            .selected_route_id
            .and_then(|id| snap.routes.iter().find(|r| r.id == id))
            .or_else(|| snap.routes.iter().find(|r| r.active))
            .or_else(|| snap.routes.first())
        else {
            self.push_local_notice("No active routing profile");
            return;
        };

        let token = rule_token.trim();
        let append = |mut s: String| -> String {
            if !s.is_empty() {
                s.push('\n');
            }
            s.push_str(token);
            s.push('\n');
            s
        };

        let mut next_proxy = strip_rule_line(&rt.proxy, token);
        let mut next_direct = strip_rule_line(&rt.direct, token);
        let mut next_block = strip_rule_line(&rt.block, token);
        match target_bucket {
            1 => next_direct = append(next_direct),
            2 => next_block = append(next_block),
            _ => next_proxy = append(next_proxy),
        }

        self.engine.update_route_simple(
            rt.id,
            next_direct,
            next_proxy,
            next_block,
            rt.default_outbound,
        );
    }

    fn remove_rule_from_active_route(&mut self, snap: &EngineSnapshot, rule_token: &str) {
        let Some(rt) = self
            .selected_route_id
            .and_then(|id| snap.routes.iter().find(|r| r.id == id))
            .or_else(|| snap.routes.iter().find(|r| r.active))
            .or_else(|| snap.routes.first())
        else {
            self.push_local_notice("No active routing profile");
            return;
        };

        let token = rule_token.trim();
        let next_proxy = strip_rule_line(&rt.proxy, token);
        let next_direct = strip_rule_line(&rt.direct, token);
        let next_block = strip_rule_line(&rt.block, token);

        self.engine.update_route_simple(
            rt.id,
            next_direct,
            next_proxy,
            next_block,
            rt.default_outbound,
        );
    }

    fn draw_app_split_mode_strip(
        &mut self,
        ui: &mut egui::Ui,
        pal: ThemePalette,
        current: Option<&SimpleRoute>,
    ) {
        let default_outbound = current
            .map(|r| r.default_outbound)
            .unwrap_or(if self.route_default_proxy { -1 } else { -2 });
        let is_selected_only = default_outbound == -2;
        let mode_dot_col = if is_selected_only {
            Color32::from_rgb(0x7D, 0xD3, 0xFC)
        } else {
            pal.status_low
        };
        let explanation = if is_selected_only {
            "Только приложения из «Через VPN» идут через VPN, остальные мимо. Блок работает всегда."
        } else {
            "Все приложения идут через VPN, кроме указанных в «Напрямую». Блок работает всегда."
        };

        let mut next_def_out: Option<i32> = None;
        let mut do_reset: Option<i64> = None;
        let has_route = current.is_some();
        let reset_confirm = self.route_reset_confirm;
        let mut next_reset_confirm = reset_confirm;
        egui::Frame::new()
            .fill(pal.surface_glass)
            .stroke(Stroke::new(1.0_f32, pal.border_hairline))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.2, mode_dot_col);
                    ui.label(
                        egui::RichText::new("Режим разделения приложений")
                            .size(11.0)
                            .color(pal.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if chip_button(ui, &pal, "Только выбранные (через VPN)", is_selected_only)
                            .clicked()
                            && !is_selected_only
                        {
                            next_def_out = Some(-2);
                        }
                        ui.add_space(4.0);
                        if chip_button(ui, &pal, "Обход (мимо VPN)", !is_selected_only).clicked()
                            && is_selected_only
                        {
                            next_def_out = Some(-1);
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(explanation)
                        .size(10.2)
                        .color(pal.text_muted),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if reset_confirm {
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Отмена")
                                            .size(10.2)
                                            .color(pal.text_secondary),
                                    )
                                    .fill(pal.surface_glass)
                                    .stroke(Stroke::new(1.0_f32, pal.border_hairline))
                                    .corner_radius(CornerRadius::same(5))
                                    .min_size(Vec2::new(0.0, 20.0)),
                                )
                                .clicked()
                            {
                                next_reset_confirm = false;
                            }
                            ui.add_space(4.0);
                            if ui
                                .add_enabled(
                                    has_route,
                                    egui::Button::new(
                                        egui::RichText::new("Да")
                                            .size(10.2)
                                            .color(pal.status_high),
                                    )
                                    .fill(with_alpha(pal.status_high, if pal.is_light { 26 } else { 28 }))
                                    .stroke(Stroke::new(1.0_f32, with_alpha(pal.status_high, 130)))
                                    .corner_radius(CornerRadius::same(5))
                                    .min_size(Vec2::new(0.0, 20.0)),
                                )
                                .clicked()
                            {
                                if let Some(rt) = current {
                                    do_reset = Some(rt.id);
                                }
                            }
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new("Точно сбросить?")
                                    .size(10.2)
                                    .color(pal.status_high),
                            );
                        } else if ui
                            .add_enabled(
                                has_route,
                                egui::Button::new(
                                    egui::RichText::new("Сбросить маршруты")
                                        .size(10.2)
                                        .color(if has_route { pal.text_muted } else { pal.text_dim }),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::new(1.0_f32, pal.border_hairline))
                                .corner_radius(CornerRadius::same(5))
                                .min_size(Vec2::new(0.0, 20.0)),
                            )
                            .clicked()
                        {
                            next_reset_confirm = true;
                        }
                    });
                });
            });
        self.route_reset_confirm = next_reset_confirm;

        if let Some(rt_id) = do_reset {
            self.engine
                .update_route_simple(rt_id, String::new(), String::new(), String::new(), -1);
            self.route_default_proxy = true;
            self.route_dirty = false;
            self.route_edit_buf.clear();
            self.route_quick_input.clear();
            self.app_buckets.clear();
            self.route_reset_confirm = false;
            self.push_local_notice("Настройки маршрутизации сброшены");
        }

        if let Some(def_out) = next_def_out {
            self.route_default_proxy = def_out != -2;
            if let Some(rt) = current {
                self.engine.update_route_simple(
                    rt.id,
                    rt.direct.clone(),
                    rt.proxy.clone(),
                    rt.block.clone(),
                    def_out.into(),
                );
            }
            self.push_local_notice(if def_out == -2 {
                "Режим: Только выбранные (через VPN)"
            } else {
                "Режим: Обход (мимо VPN)"
            });
        }

        if let Some(rt) = current {
            let has_direct_apps = rt.direct.lines().any(is_process_rule_line);
            let has_proxy_apps = rt.proxy.lines().any(is_process_rule_line);
            if has_direct_apps && has_proxy_apps {
                ui.add_space(8.0);
                let mut resolve_mode: Option<i32> = None;
                egui::Frame::new()
                    .fill(with_alpha(pal.status_mid, if pal.is_light { 28 } else { 22 }))
                    .stroke(Stroke::new(1.0_f32, with_alpha(pal.status_mid, if pal.is_light { 130 } else { 110 })))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("⚠ Одновременно заданы приложения и в «Напрямую», и в «Через VPN» — правила могут конфликтовать и часть программ может работать нестабильно.")
                                .size(10.5)
                                .color(pal.status_mid),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Только обход (Direct)")
                                            .size(10.5)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.surface_active)
                                    .stroke(Stroke::new(1.0_f32, with_alpha(pal.status_mid, 140)))
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                resolve_mode = Some(-1);
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Только выбранные (VPN)")
                                            .size(10.5)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.surface_active)
                                    .stroke(Stroke::new(1.0_f32, with_alpha(pal.status_mid, 140)))
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                resolve_mode = Some(-2);
                            }
                        });
                    });

                if let Some(target_def_out) = resolve_mode {
                    let (next_direct, next_proxy, notice) = if target_def_out == -1 {
                        (
                            rt.direct.clone(),
                            strip_process_rules(&rt.proxy),
                            "Конфликт устранён: оставлен режим «Обход (Direct)»",
                        )
                    } else {
                        (
                            strip_process_rules(&rt.direct),
                            rt.proxy.clone(),
                            "Конфликт устранён: оставлен режим «Только выбранные (VPN)»",
                        )
                    };
                    self.route_default_proxy = target_def_out != -2;
                    self.route_dirty = false;
                    self.engine.update_route_simple(
                        rt.id,
                        next_direct,
                        next_proxy,
                        rt.block.clone(),
                        target_def_out.into(),
                    );
                    self.push_local_notice(notice);
                }
            }
        }
    }

    fn set_mini_mode(&mut self, ctx: &egui::Context, mini: bool) {
        if self.mini_mode != mini {
            self.mini_mode = mini;
            if mini {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(MINI_WIDTH, MINI_HEIGHT)));
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(MINI_WIDTH, MINI_HEIGHT)));
            } else {
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(COMPACT_WIDTH, WINDOW_HEIGHT)));
                let width = if self.pro_expanded { EXPANDED_WIDTH } else { COMPACT_WIDTH };
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, WINDOW_HEIGHT)));
            }
        }
    }

    fn set_pro_expanded(&mut self, ctx: &egui::Context, expanded: bool) {
        if self.mini_mode {
            self.mini_mode = false;
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(COMPACT_WIDTH, WINDOW_HEIGHT)));
        }
        if self.pro_expanded != expanded {
            self.pro_expanded = expanded;
            if expanded {
                self.pro_reveal = 0.0;
            }
            let width = if expanded {
                EXPANDED_WIDTH
            } else {
                COMPACT_WIDTH
            };
            let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if !is_maximized {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, WINDOW_HEIGHT)));
            }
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
            .clamp(0.0005, 0.05);
        self.last_frame = now;
        self.last_dt = dt;

        // Clear transient local toast after 2.6s
        if let Some((_, at)) = &self.local_notice {
            if at.elapsed() > Duration::from_millis(2600) {
                self.local_notice = None;
            }
        }

        if snap.connection_state != self.prev_conn_state {
            if snap.connection_state == "connected"
                || snap.connection_state == "connecting"
                || snap.connection_state == "disconnected"
            {
                self.trigger_pulse();
            }
            self.prev_conn_state = snap.connection_state.clone();
        }

        let total_bps = snap.down_bps.saturating_add(snap.up_bps) as f32;
        let target_traffic = (total_bps / (12.0 * 1024.0 * 1024.0)).clamp(0.0, 1.0);

        // Exact flow speeds matched 1:1 with src/shaders/useRibbonShader.ts!
        let (target_state, target_energy, flow_mult) = match snap.connection_state.as_str() {
            "connected" => (2.0, 1.0, 0.78 + 0.36 * target_traffic),
            "connecting" => (1.0, 0.80, 1.32),
            "disconnecting" => (0.35, 0.34, 0.50),
            _ => (0.0, 0.24, 0.34),
        };

        let (target_px, target_py) = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|p| left_rect.contains(*p))
            .map(|p| {
                let nx = ((p.x - left_rect.left()) / left_rect.width().max(1.0)) * 2.0 - 1.0;
                let ny = 1.0 - ((p.y - left_rect.top()) / left_rect.height().max(1.0)) * 2.0;
                (nx.clamp(-1.0, 1.0), ny.clamp(-1.0, 1.0))
            })
            .unwrap_or((0.0, 0.0));

        let k_ptr = 1.0 - (-dt * 3.2).exp();
        let k_state = 1.0 - (-dt * 2.2).exp();
        let k_energy = 1.0 - (-dt * if target_energy > self.smooth_energy { 1.8 } else { 1.2 }).exp();
        let k_traffic = 1.0 - (-dt * 1.4).exp();
        self.smooth_state += (target_state - self.smooth_state) * k_state;
        self.smooth_energy += (target_energy - self.smooth_energy) * k_energy;
        self.smooth_traffic += (target_traffic - self.smooth_traffic) * k_traffic;
        self.smooth_ptr_x += (target_px - self.smooth_ptr_x) * k_ptr;
        self.smooth_ptr_y += (target_py - self.smooth_ptr_y) * k_ptr;

        let pulse_boost = if self.pulse_active {
            0.25 * (self.pulse_progress * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        let speed = self.theme.speed.clamp(0.2, 2.0);
        self.sim_time += dt * speed * (flow_mult + pulse_boost);

        if self.pulse_active {
            self.pulse_progress += dt / 1.15;
            if self.pulse_progress >= 1.0 {
                self.pulse_progress = 0.0;
                self.pulse_active = false;
            }
        }

        // Smooth UI transition clocks (tab fade, pro reveal, latency sweep)
        if self.active_tab != self.last_tab {
            self.last_tab = self.active_tab;
            self.tab_fade = 0.0;
        }
        self.tab_fade = (self.tab_fade + dt / 0.22).min(1.0);
        if self.pro_expanded {
            self.pro_reveal = (self.pro_reveal + dt / 0.28).min(1.0);
        }
        if snap.testing_latency {
            self.sweep_phase = (self.sweep_phase + dt * 1.35).fract();
        }
        self.orb_label_t = (self.orb_label_t + dt / 0.24).min(1.0);
        self.uptime_t = (self.uptime_t + dt / 0.22).min(1.0);
    }

    fn schedule_adaptive_repaint(&self, ctx: &egui::Context, snap: &EngineSnapshot) {
        let focused = ctx.input(|i| i.focused);
        let hero_active = self.theme.hero_mode >= 0;
        if self.hidden_to_tray {
            ctx.request_repaint_after(Duration::from_millis(500));
            return;
        }
        let ui_animating = self.tab_fade < 0.999
            || (self.pro_expanded && self.pro_reveal < 0.999)
            || self.orb_label_t < 0.999
            || self.uptime_t < 0.999
            || self.pulse_active
            || self.local_notice.is_some();
        let busy = snap.connection_state == "connecting"
            || snap.connection_state == "disconnecting"
            || snap.core_state == "starting"
            || snap.testing_latency;
        let connected = snap.connection_state == "connected";

        let delay = if ui_animating {
            Duration::from_millis(16)
        } else if !hero_active {
            if busy {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(1)
            }
        } else if focused && (connected || busy) {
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

        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        // Right controls: [mini capsule] [pro dot] [□/❐] [—] [×]
        let accent = self.theme.accent_color(&pal);
        let close_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 26.0, bar_rect.center().y),
            Vec2::new(28.0, 26.0),
        );
        let min_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 56.0, bar_rect.center().y),
            Vec2::new(28.0, 26.0),
        );
        let max_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 86.0, bar_rect.center().y),
            Vec2::new(28.0, 26.0),
        );
        let pro_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 116.0, bar_rect.center().y),
            Vec2::new(28.0, 26.0),
        );
        let mini_rect = Rect::from_center_size(
            Pos2::new(bar_rect.right() - 146.0, bar_rect.center().y),
            Vec2::new(28.0, 26.0),
        );

        // Compact mode: optional whisper-quiet centered status notice clipped cleanly away from buttons
        if !self.pro_expanded {
            let notice = snap
                .notice
                .as_deref()
                .filter(|s| !s.trim().is_empty());
            if let Some(text) = notice {
                let notice_left = bar_rect.left() + 74.0;
                let notice_right = (mini_rect.left() - 8.0).max(notice_left);
                if notice_right > notice_left + 20.0 {
                    let notice_clip = Rect::from_min_max(
                        Pos2::new(notice_left, bar_rect.top()),
                        Pos2::new(notice_right, bar_rect.bottom()),
                    );
                    painter.with_clip_rect(notice_clip).text(
                        Pos2::new((notice_left + notice_right) * 0.5, bar_rect.center().y),
                        Align2::CENTER_CENTER,
                        truncate_str(text, 24),
                        FontId::new(11.0, FontFamily::Proportional),
                        pal.text_secondary,
                    );
                }
            }
        }

        let close_resp = ui.interact(close_rect, Id::new("tb_close"), Sense::click());
        let min_resp = ui.interact(min_rect, Id::new("tb_min"), Sense::click());
        let max_resp = ui.interact(max_rect, Id::new("tb_max"), Sense::click());
        let pro_resp = ui.interact(pro_rect, Id::new("tb_pro"), Sense::click());
        let mini_resp = ui.interact(mini_rect, Id::new("tb_mini"), Sense::click());
        let over_btn = close_resp.hovered()
            || min_resp.hovered()
            || max_resp.hovered()
            || pro_resp.hovered()
            || mini_resp.hovered();
        if over_btn {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // Mini Pill capsule (12x6 rounded pill outline)
        if mini_resp.hovered() {
            painter.rect_filled(mini_rect, CornerRadius::same(6), pal.surface_hover);
        }
        painter.rect_stroke(
            Rect::from_center_size(mini_rect.center(), Vec2::new(12.0, 6.0)),
            CornerRadius::same(3),
            Stroke::new(
                1.0_f32,
                if mini_resp.hovered() {
                    pal.text_primary
                } else {
                    pal.text_muted
                },
            ),
            StrokeKind::Inside,
        );

        // Pro dot toggle (12px outer ring when Pro is active, crisp 4.5px accent dot)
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
                accent
            } else if pro_resp.hovered() {
                pal.text_primary
            } else {
                pal.text_muted
            },
        );

        // Maximize / Restore (□ when normal, overlapping ❐ when maximized)
        if max_resp.hovered() {
            painter.rect_filled(max_rect, CornerRadius::same(6), pal.surface_hover);
        }
        let max_stroke = Stroke::new(
            1.1_f32,
            if max_resp.hovered() {
                pal.text_primary
            } else {
                pal.text_secondary
            },
        );
        let mc = max_rect.center();
        if is_maximized {
            let front = Rect::from_center_size(Pos2::new(mc.x - 1.2, mc.y + 1.2), Vec2::splat(7.5));
            let bx0 = front.left() + 2.5;
            let by0 = front.top() - 2.5;
            let bx1 = front.right() + 2.5;
            let by1 = front.bottom() - 2.5;
            painter.line_segment([Pos2::new(bx0, front.top()), Pos2::new(bx0, by0)], max_stroke);
            painter.line_segment([Pos2::new(bx0, by0), Pos2::new(bx1, by0)], max_stroke);
            painter.line_segment([Pos2::new(bx1, by0), Pos2::new(bx1, by1)], max_stroke);
            painter.line_segment([Pos2::new(bx1, by1), Pos2::new(front.right(), by1)], max_stroke);
            painter.rect_stroke(front, CornerRadius::same(1), max_stroke, StrokeKind::Inside);
        } else {
            painter.rect_stroke(
                Rect::from_center_size(mc, Vec2::splat(9.0)),
                CornerRadius::same(1),
                max_stroke,
                StrokeKind::Inside,
            );
        }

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
        if mini_resp.clicked() {
            self.set_mini_mode(ctx, true);
        } else if pro_resp.clicked() {
            self.set_pro_expanded(ctx, !self.pro_expanded);
        } else if max_resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
        } else if min_resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        } else if close_resp.clicked() {
            if self.tray.is_some() && self.main_hwnd != 0 {
                self.hidden_to_tray = true;
                hide_win32_hwnd(self.main_hwnd);
            } else if self.tray.is_some() {
                self.hidden_to_tray = true;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            } else {
                self.quitting = true;
                self.shutdown_once();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        } else if bar_resp.double_clicked() && !over_btn {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
        } else if bar_resp.drag_started() && !over_btn {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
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
        let dt = self.last_dt;
        let accent = self.theme.accent_color(&pal);
        let orb_style = self.theme.orb_style.as_str();

        // Magnetic hover cursor pull (exact ConnectOrb.tsx physics: ±5px spring damped!)
        let (mag_tx, mag_ty) = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|_| hover_t)
            .map(|p| {
                let rx = ((p.x - orb_center.x) / outer_r).clamp(-1.0, 1.0) * 5.0;
                let ry = ((p.y - orb_center.y) / outer_r).clamp(-1.0, 1.0) * 5.0;
                (rx, ry)
            })
            .unwrap_or((0.0, 0.0));
        let k_mag = 1.0 - (-dt * 12.0).exp();
        self.orb_mag_x += (mag_tx - self.orb_mag_x) * k_mag;
        self.orb_mag_y += (mag_ty - self.orb_mag_y) * k_mag;
        let oc = Pos2::new(orb_center.x + self.orb_mag_x, orb_center.y + self.orb_mag_y);

        // Smooth spring scale on hover / press
        let target_scale = if down_t { 0.96 } else if hover_t { 1.015 } else { 1.0 };
        self.orb_scale += (target_scale - self.orb_scale) * (1.0 - (-dt * 18.0).exp());
        let draw_outer = outer_r * self.orb_scale;
        let draw_inner = inner_r * self.orb_scale;

        // Smooth ring brightness & connecting shimmer fade
        let k_ui = 1.0 - (-dt * 6.5).exp();
        self.orb_ring_t += ((if is_active || hover_t { 1.0 } else { 0.0 }) - self.orb_ring_t) * k_ui;
        self.orb_conn_arc_alpha += ((if is_connecting || is_disconnecting { 1.0 } else { 0.0 }) - self.orb_conn_arc_alpha) * k_ui;

        // Smooth halo breathing
        let halo_target = if is_connected {
            0.72 + 0.28 * (self.sim_time * 1.35).sin().abs()
        } else if is_connecting {
            0.62 + 0.34 * (self.sim_time * 3.1).sin().abs()
        } else if hover_t {
            0.52
        } else {
            0.36
        };
        self.orb_halo_alpha += (halo_target - self.orb_halo_alpha) * (1.0 - (-dt * 4.5).exp());

        // Layer 1: Smooth radial ambient halo (hidden in minimal style)
        if orb_style != "minimal" {
            if let Some(tex) = &self.orb_halo_tex {
                let halo_center = Pos2::new(orb_center.x + self.orb_mag_x * 0.45, orb_center.y + self.orb_mag_y * 0.45);
                let breath = if is_connected { 1.0 + 0.025 * (self.sim_time * 1.35).sin() } else { 1.0 };
                let halo_rect = Rect::from_center_size(halo_center, Vec2::splat((draw_outer * 2.0 + 52.0) * breath));
                let tint = if pal.is_light {
                    Color32::from_rgba_unmultiplied(18, 22, 34, (self.orb_halo_alpha * 165.0).round() as u8)
                } else if is_active {
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (self.orb_halo_alpha * 255.0).round() as u8)
                } else {
                    Color32::from_rgba_unmultiplied(245, 247, 250, (self.orb_halo_alpha * 255.0).round() as u8)
                };
                painter.image(
                    tex.id(),
                    halo_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    tint,
                );
            }
        }

        // Layer 2: Silky smooth anti-aliased specular ring texture (ZERO dotted stepping!)
        if let Some(ring_tex) = &self.orb_ring_tex {
            let r_rect = Rect::from_center_size(oc, Vec2::splat(draw_outer * 2.0 + 3.0));
            let base_alpha = 0.34 + 0.66 * self.orb_ring_t;
            let ring_col = if pal.is_light {
                Color32::from_rgba_unmultiplied(18, 22, 34, (base_alpha * 165.0).round() as u8)
            } else if is_active {
                Color32::from_rgba_unmultiplied(
                    ((accent.r() as f32 * 0.75 + 255.0 * 0.25).round()) as u8,
                    ((accent.g() as f32 * 0.75 + 255.0 * 0.25).round()) as u8,
                    ((accent.b() as f32 * 0.75 + 255.0 * 0.25).round()) as u8,
                    (base_alpha * 255.0).round() as u8,
                )
            } else {
                Color32::from_rgba_unmultiplied(245, 247, 250, (base_alpha * 235.0).round() as u8)
            };
            painter.image(
                ring_tex.id(),
                r_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                ring_col,
            );
        }

        // Layer 2b: Delicate rotating pearl conic shimmer arc while connecting (smooth fade!)
        if self.orb_conn_arc_alpha > 0.02 {
            let start_ang = self.sim_time * 3.9;
            let segs = 36;
            let span = 2.5;
            for i in 0..segs {
                let f0 = i as f32 / segs as f32;
                let f1 = (i + 1) as f32 / segs as f32;
                let a0 = start_ang + span * f0;
                let a1 = start_ang + span * f1;
                let alpha = (f1 * f1 * 220.0 * self.orb_conn_arc_alpha).round() as u8;
                painter.line_segment(
                    [
                        Pos2::new(oc.x + a0.cos() * draw_outer, oc.y + a0.sin() * draw_outer),
                        Pos2::new(oc.x + a1.cos() * draw_outer, oc.y + a1.sin() * draw_outer),
                    ],
                    Stroke::new(1.25_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha)),
                );
            }
        }

        // Layer 3: Recessed channel (frosted mode only, matches ConnectOrb.tsx)
        if orb_style == "frosted" {
            painter.circle_filled(oc, draw_outer - 1.2, with_alpha(pal.bg_canvas, 175));
        }

        // Layer 4: Inner disc
        let inner_base = match orb_style {
            "minimal" => {
                if pal.is_light {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 92)
                } else {
                    Color32::from_rgba_unmultiplied(6, 6, 8, 72)
                }
            }
            "matte" => {
                if pal.is_light {
                    Color32::from_rgba_unmultiplied(242, 244, 248, 244)
                } else {
                    Color32::from_rgba_unmultiplied(18, 19, 24, 246)
                }
            }
            _ => {
                if pal.is_light {
                    Color32::from_rgba_unmultiplied(244, 246, 250, if is_active { 232 } else { 205 })
                } else if is_active {
                    Color32::from_rgba_unmultiplied(12, 13, 17, 224)
                } else {
                    Color32::from_rgba_unmultiplied(9, 9, 13, 230)
                }
            }
        };
        painter.circle_filled(oc, draw_inner, inner_base);

        // Subtle radial bottom pearl sheen inside the orb (frosted mode)
        if orb_style == "frosted" {
            if let Some(tex) = &self.orb_disc_tex {
                let disc_rect = Rect::from_center_size(oc, Vec2::splat(draw_inner * 2.0));
                let sheen_alpha: f32 = 0.42 + 0.58 * self.orb_ring_t;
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
        }

        // Crisp inner hairline rim
        painter.circle_stroke(
            oc,
            draw_inner,
            Stroke::new(
                1.0_f32,
                if pal.is_light {
                    Color32::from_rgba_unmultiplied(18, 22, 34, (26.0 + 22.0 * self.orb_ring_t) as u8)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, (18.0 + 40.0 * self.orb_ring_t) as u8)
                },
            ),
        );

        // Layer 5: Crossfading state label + vertically rolling tabular uptime digits!
        let orb_label = match snap.connection_state.as_str() {
            "connected" => "Connected",
            "connecting" => "Connecting",
            "disconnecting" => "Disconnecting",
            _ => "Disconnected",
        };
        if self.orb_label_cur != orb_label {
            self.orb_label_prev = self.orb_label_cur.clone();
            self.orb_label_cur = orb_label.to_string();
            self.orb_label_t = 0.0;
        }
        let ease_lbl = ease_velvet(self.orb_label_t);
        let lbl_col = lerp_color(pal.text_secondary, pal.text_primary, self.orb_ring_t);
        if self.orb_label_t < 0.99 && !self.orb_label_prev.is_empty() {
            painter.text(
                Pos2::new(oc.x, oc.y - 6.0 - 5.0 * ease_lbl),
                Align2::CENTER_CENTER,
                &self.orb_label_prev,
                FontId::new(16.5, FontFamily::Proportional),
                with_alpha(lbl_col, ((1.0 - ease_lbl) * 255.0).round() as u8),
            );
        }
        painter.text(
            Pos2::new(oc.x, oc.y - 6.0 + 5.0 * (1.0 - ease_lbl)),
            Align2::CENTER_CENTER,
            &self.orb_label_cur,
            FontId::new(16.5, FontFamily::Proportional),
            with_alpha(lbl_col, (ease_lbl * 255.0).round() as u8),
        );

        if is_connected {
            let cur_up = format_uptime(snap.uptime_secs);
            if self.uptime_cur != cur_up {
                self.uptime_prev = self.uptime_cur.clone();
                self.uptime_cur = cur_up;
                self.uptime_t = 0.0;
            }
            let ease_up = ease_velvet(self.uptime_t);
            let up_font = FontId::new(11.5, FontFamily::Monospace);
            let up_col = Color32::from_rgb(0x8A, 0x8A, 0x94);
            let char_w = 7.4;
            let total_w = self.uptime_cur.chars().count() as f32 * char_w;
            let start_x = oc.x - total_w * 0.5 + char_w * 0.5;
            let up_clip = Rect::from_center_size(Pos2::new(oc.x, oc.y + 16.0), Vec2::new(total_w + 8.0, 15.0));
            let up_painter = painter.with_clip_rect(up_clip);
            let prev_chars: Vec<char> = self.uptime_prev.chars().collect();
            for (ci, ch) in self.uptime_cur.chars().enumerate() {
                let x = start_x + ci as f32 * char_w;
                let pch = prev_chars.get(ci).copied().unwrap_or(ch);
                if pch != ch && self.uptime_t < 0.99 {
                    up_painter.text(
                        Pos2::new(x, oc.y + 16.0 - 9.0 * ease_up),
                        Align2::CENTER_CENTER,
                        pch.to_string(),
                        up_font.clone(),
                        with_alpha(up_col, ((1.0 - ease_up) * 255.0).round() as u8),
                    );
                    up_painter.text(
                        Pos2::new(x, oc.y + 16.0 + 9.0 * (1.0 - ease_up)),
                        Align2::CENTER_CENTER,
                        ch.to_string(),
                        up_font.clone(),
                        with_alpha(up_col, (ease_up * 255.0).round() as u8),
                    );
                } else {
                    up_painter.text(
                        Pos2::new(x, oc.y + 16.0),
                        Align2::CENTER_CENTER,
                        ch.to_string(),
                        up_font.clone(),
                        up_col,
                    );
                }
            }
        } else {
            let sub_text = if is_connecting {
                "Handshaking"
            } else if is_disconnecting {
                "Closing"
            } else {
                "Standby"
            };
            painter.text(
                Pos2::new(oc.x, oc.y + 16.0),
                Align2::CENTER_CENTER,
                sub_text,
                FontId::new(10.5, FontFamily::Proportional),
                Color32::from_rgb(0x5C, 0x5C, 0x66),
            );
        }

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

        // 48px underline tab bar with smooth layoutId-style sliding indicator!
        let accent = self.theme.accent_color(&pal);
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
        let mut target_ind_x = tx;
        let mut target_ind_w = 48.0;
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
                target_ind_x = r.left();
                target_ind_w = r.width();
            }
            if resp.clicked() {
                self.active_tab = tab;
            }
            tx += w + 20.0;
        }

        // Critically-damped sliding hairline underline (matches Framer Motion layoutId!)
        if !self.tab_ind_init {
            self.tab_ind_x = target_ind_x;
            self.tab_ind_w = target_ind_w;
            self.tab_ind_init = true;
        } else {
            let k_ind = 1.0 - (-self.last_dt * 18.0).exp();
            self.tab_ind_x += (target_ind_x - self.tab_ind_x) * k_ind;
            self.tab_ind_w += (target_ind_w - self.tab_ind_w) * k_ind;
        }
        child.painter().line_segment(
            [
                Pos2::new(self.tab_ind_x, tb_rect.bottom() - 1.0),
                Pos2::new(self.tab_ind_x + self.tab_ind_w, tb_rect.bottom() - 1.0),
            ],
            Stroke::new(1.5_f32, accent),
        );

        // Contextual right action inside main tab bar (exact ProWorkspace.tsx parity!)
        match self.active_tab {
            ProTab::Subscriptions => {
                let sa_rect = Rect::from_min_max(
                    Pos2::new(tb_rect.right() - 62.0, tb_rect.top()),
                    Pos2::new(tb_rect.right(), tb_rect.bottom()),
                );
                let sa_resp = child.interact(sa_rect, Id::new("tb_sync_all"), Sense::click());
                if sa_resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                child.painter().text(
                    Pos2::new(sa_rect.right(), sa_rect.center().y),
                    Align2::RIGHT_CENTER,
                    "Sync All",
                    FontId::new(12.0, FontFamily::Proportional),
                    if sa_resp.hovered() { pal.text_primary } else { pal.text_secondary },
                );
                if sa_resp.clicked() {
                    self.engine.sync_subscriptions();
                }
            }
            ProTab::Logs => {
                let cl_rect = Rect::from_min_max(
                    Pos2::new(tb_rect.right() - 48.0, tb_rect.top()),
                    Pos2::new(tb_rect.right(), tb_rect.bottom()),
                );
                let has_logs = snap.logs.len() > self.logs_cleared_len;
                let cl_resp = child.interact(cl_rect, Id::new("tb_clear_logs"), Sense::click());
                if cl_resp.hovered() && has_logs {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                child.painter().text(
                    Pos2::new(cl_rect.right(), cl_rect.center().y),
                    Align2::RIGHT_CENTER,
                    "Clear",
                    FontId::new(12.0, FontFamily::Proportional),
                    if !has_logs { pal.text_dim } else if cl_resp.hovered() { pal.text_primary } else { pal.text_secondary },
                );
                if cl_resp.clicked() && has_logs {
                    self.engine.clear_logs();
                    self.logs_cleared_len = 0;
                    self.frozen_logs.clear();
                }
            }
            _ => {}
        }

        // Smooth tab content crossfade + subtle vertical glide (opacity + 8px -> 0px)
        let fade_e = ease_velvet(self.tab_fade) * ease_velvet(self.pro_reveal);
        let y_shift = (1.0 - ease_velvet(self.tab_fade)) * 8.0;
        let body_rect = Rect::from_min_max(
            Pos2::new(inner.left(), tb_rect.bottom() + 12.0 + y_shift),
            Pos2::new(inner.right(), inner.bottom()),
        );
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
        body.multiply_opacity(fade_e.clamp(0.0, 1.0));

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
                let input_w = (ui.available_width() - 156.0).max(120.0);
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
                let qr_lbl = if self.qr_scanning { "..." } else { "QR" };
                if ghost_button(ui, &pal, qr_lbl, !self.qr_scanning).clicked() {
                    let ctx = ui.ctx().clone();
                    self.start_qr_scan(&ctx);
                }
            });
        }

        // Sweeping luminous progress line underneath header while testing latency
        if snap.testing_latency {
            let track_y = ui.cursor().top() + 3.0;
            let track_l = ui.min_rect().left();
            let track_w = ui.available_width();
            let accent = self.theme.accent_color(&pal);
            ui.painter().line_segment(
                [Pos2::new(track_l, track_y), Pos2::new(track_l + track_w, track_y)],
                Stroke::new(1.0_f32, pal.border_hairline),
            );
            let seg_w = track_w * 0.28;
            let sx = track_l + (track_w + seg_w) * self.sweep_phase - seg_w;
            let c_l = sx.max(track_l);
            let c_r = (sx + seg_w).min(track_l + track_w);
            if c_r > c_l {
                ui.painter().line_segment(
                    [Pos2::new(c_l, track_y), Pos2::new(c_r, track_y)],
                    Stroke::new(1.5_f32, with_alpha(accent, 210)),
                );
            }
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
            ui.add_space(132.0);
            ui.vertical_centered(|ui| {
                let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(dr.center(), 3.0, pal.status_idle);
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("No servers yet")
                        .size(13.5)
                        .color(pal.text_primary),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Import link or subscription")
                        .size(11.5)
                        .color(pal.text_muted),
                );
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    let center_pad = ((ui.available_width() - 196.0) * 0.5).max(0.0);
                    ui.add_space(center_pad);
                    if underlined_action(ui, &pal, "Import link", true).clicked() {
                        self.import_open = true;
                    }
                    ui.add_space(20.0);
                    if underlined_action(ui, &pal, "Add subscription", false).clicked() {
                        self.active_tab = ProTab::Subscriptions;
                        self.sub_form_open = true;
                    }
                });
            });
            return;
        }

        let mut toggle_fav: Option<i64> = None;
        let mut connect_id: Option<i64> = None;
        let dt = self.last_dt;
        let accent = self.theme.accent_color(&pal);
        let k_hov = 1.0 - (-dt * 14.0).exp();

        egui::ScrollArea::vertical()
            .id_salt("nodes_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for p in profiles {
                    let is_active = snap.active_profile_id == Some(p.id);
                    let is_fav = self.theme.is_favorite(p.id);
                    let row_h = if self.theme.row_density == "compact" { 36.0 } else { 46.0 };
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

                    let hov_entry = self.row_hover_anims.entry(p.id).or_insert(0.0);
                    let hov_target = if row_resp.hovered() { 1.0 } else { 0.0 };
                    *hov_entry += (hov_target - *hov_entry) * k_hov;
                    let hov = *hov_entry;

                    let painter = ui.painter();
                    if is_active {
                        painter.rect_filled(row_rect, CornerRadius::same(8), pal.surface_hover);
                    } else if hov > 0.01 {
                        painter.rect_filled(
                            row_rect,
                            CornerRadius::same(8),
                            with_alpha(pal.surface_hover, (hov * 185.0).round() as u8),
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
                        if is_active || hov > 0.3 {
                            pal.text_primary
                        } else {
                            Color32::from_rgb(0xDC, 0xDC, 0xE2)
                        },
                    );

                    // Uppercase micro protocol tag aligned in clean column
                    painter.text(
                        Pos2::new(row_rect.left() + 286.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        p.protocol.to_uppercase(),
                        FontId::new(10.0, FontFamily::Proportional),
                        Color32::from_rgb(0x66, 0x66, 0x70),
                    );

                    // Inline ping sparkline when >= 2 samples recorded
                    let samples = self.ping_history.samples(&p.id.to_string());
                    if samples.len() >= 2 && row_rect.width() > 440.0 {
                        let spark_rect = Rect::from_center_size(
                            Pos2::new(row_rect.right() - 88.0, row_rect.center().y),
                            Vec2::new(52.0, 18.0),
                        );
                        features_ui::draw_ping_sparkline(
                            painter,
                            spark_rect,
                            samples,
                            pal.status_low,
                            pal.status_mid,
                            pal.status_high,
                        );
                    }

                    // Favorite star — shown ONLY when favorited or hovering row
                    if is_fav || hov > 0.08 || star_resp.hovered() {
                        painter.text(
                            star_rect.center(),
                            Align2::CENTER_CENTER,
                            if is_fav { "★" } else { "☆" },
                            FontId::new(12.0, FontFamily::Proportional),
                            with_alpha(
                                if is_fav || star_resp.hovered() {
                                    accent
                                } else {
                                    pal.text_muted
                                },
                                (if is_fav { 255.0 } else { hov.max(0.25) * 255.0 }).round() as u8,
                            ),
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
        let accent = self.theme.accent_color(&pal);
        let k_ind = 1.0 - (-self.last_dt * 18.0).exp();

        // Exact 4 sub-tabs (merged Соединения into Поток!) + Share pill on right
        let mut target_sub_x = ui.min_rect().left();
        let mut target_sub_w = 90.0;
        let mut sub_bottom_y = ui.cursor().top() + 34.0;
        let total_conns: usize = snap.connections.iter().map(|c| c.count).sum();
        let flow_lbl = if total_conns > 0 {
            format!("Поток ({total_conns})")
        } else {
            "Поток".to_string()
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let sub_items = [
                "Простые правила",
                flow_lbl.as_str(),
                "Все правила",
                "Приложения",
            ];
            for (idx, lbl) in sub_items.iter().enumerate() {
                let active = self.route_sub_tab == idx;
                let font = FontId::new(11.5, FontFamily::Proportional);
                let galley = ui.painter().layout_no_wrap((*lbl).to_string(), font.clone(), pal.text_primary);
                let (r, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 2.0, 32.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let col = if active { pal.text_primary } else if resp.hovered() { pal.text_secondary } else { pal.text_muted };
                ui.painter().text(Pos2::new(r.left(), r.center().y), Align2::LEFT_CENTER, *lbl, font, col);
                if active {
                    target_sub_x = r.left();
                    target_sub_w = r.width();
                    sub_bottom_y = r.bottom();
                }
                if resp.clicked() {
                    self.route_sub_tab = idx;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chip_button(ui, &pal, "Поделиться", true).clicked() {
                    let cur = self
                        .selected_route_id
                        .and_then(|id| snap.routes.iter().find(|r| r.id == id))
                        .or_else(|| snap.routes.iter().find(|r| r.active))
                        .or_else(|| snap.routes.first());
                    let bundle = ShareBundle {
                        v: 1,
                        name: if snap.active_profile_name.is_empty() {
                            "Aether Bundle".to_string()
                        } else {
                            snap.active_profile_name.clone()
                        },
                        node_uri: None,
                        sub_url: None,
                        route_name: cur.map(|r| r.name.clone()),
                        default_outbound: Some(if self.route_default_proxy { -1 } else { -2 }),
                        simple: cur.map(|r| ShareBundleSimple {
                            proxy: r.proxy.clone(),
                            direct: r.direct.clone(),
                            block: r.block.clone(),
                            warp_bypass: String::new(),
                        }),
                    };
                    if let Ok(uri) = encode_share_bundle(&bundle) {
                        ui.ctx().copy_text(uri);
                        self.push_local_notice("Share link copied");
                    }
                }
            });
        });

        // Sliding underline for Routing sub-tabs
        if !self.route_sub_init {
            self.route_sub_ind_x = target_sub_x;
            self.route_sub_ind_w = target_sub_w;
            self.route_sub_init = true;
        } else {
            self.route_sub_ind_x += (target_sub_x - self.route_sub_ind_x) * k_ind;
            self.route_sub_ind_w += (target_sub_w - self.route_sub_ind_w) * k_ind;
        }
        ui.painter().line_segment(
            [Pos2::new(ui.min_rect().left(), sub_bottom_y), Pos2::new(ui.min_rect().left() + ui.available_width(), sub_bottom_y)],
            Stroke::new(1.0_f32, pal.border_hairline),
        );
        ui.painter().line_segment(
            [Pos2::new(self.route_sub_ind_x, sub_bottom_y - 0.5), Pos2::new(self.route_sub_ind_x + self.route_sub_ind_w, sub_bottom_y - 0.5)],
            Stroke::new(1.5_f32, accent),
        );

        // Profile row: right-aligned "+ New Profile" matching reference screenshots!
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if let Some(rt) = snap.routes.iter().find(|r| r.active).or_else(|| snap.routes.first()) {
                ui.label(egui::RichText::new(&rt.name).size(11.5).color(pal.text_secondary));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if text_action(ui, &pal, "+ New Profile", true, false).clicked() {
                    let next_num = snap.routes.len() + 1;
                    self.engine.create_route_profile(format!("Profile {next_num}"));
                }
            });
        });
        let psep_y = ui.cursor().top() + 6.0;
        ui.painter().line_segment(
            [Pos2::new(ui.min_rect().left(), psep_y), Pos2::new(ui.min_rect().left() + ui.available_width(), psep_y)],
            Stroke::new(1.0_f32, pal.border_hairline),
        );
        ui.add_space(12.0);

        // Sub-tab 1: Поток (merged live connections Bezier flow diagram + per-app traffic stats!)
        if self.route_sub_tab == 1 {
            // Compact view toggle: Потоки | Сессия | День | Неделя
            ui.horizontal(|ui| {
                for (pi, plbl) in ["Потоки", "Сессия", "День", "Неделя"].iter().enumerate() {
                    let active = self.flow_stats_period == pi;
                    let col = if active { pal.text_primary } else { pal.text_muted };
                    let (cr, resp) = ui.allocate_exact_size(Vec2::new(56.0, 20.0), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if active {
                        ui.painter().rect_filled(cr, CornerRadius::same(5), pal.surface_active);
                    }
                    ui.painter().text(
                        cr.center(),
                        Align2::CENTER_CENTER,
                        *plbl,
                        FontId::new(10.5, FontFamily::Proportional),
                        col,
                    );
                    if resp.clicked() {
                        self.flow_stats_period = pi;
                    }
                    ui.add_space(4.0);
                }
            });
            ui.add_space(8.0);

            if self.flow_stats_period > 0 {
                let current_rt: Option<&SimpleRoute> = self
                    .selected_route_id
                    .and_then(|id| snap.routes.iter().find(|r| r.id == id))
                    .or_else(|| snap.routes.iter().find(|r| r.active))
                    .or_else(|| snap.routes.first());
                let mut rows: Vec<(&str, u64, &str)> = snap
                    .app_traffic
                    .iter()
                    .map(|a| {
                        let bytes = match self.flow_stats_period {
                            1 => a.session_bytes,
                            2 => a.day_bytes,
                            _ => a.week_bytes,
                        };
                        (a.label.as_str(), bytes, a.last_outbound.as_str())
                    })
                    .filter(|(_, b, _)| *b > 0)
                    .collect();
                rows.sort_by(|a, b| b.1.cmp(&a.1));
                let total: u64 = rows.iter().map(|(_, b, _)| *b).sum();
                if rows.is_empty() {
                    ui.add_space(64.0);
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("Нет данных о трафике за выбранный период.").size(12.5).color(pal.text_secondary));
                    });
                } else {
                    let period_label = match self.flow_stats_period {
                        1 => "за сессию",
                        2 => "за 24 часа",
                        _ => "за 7 дней",
                    };
                    ui.label(
                        egui::RichText::new(format!("Всего {period_label}: {} · {} прилож.", format_bytes_short(total), rows.len()))
                            .font(FontId::monospace(10.5))
                            .color(pal.text_muted),
                    );
                    ui.add_space(10.0);
                    let c_vpn = Color32::from_rgb(0x7D, 0xD3, 0xFC);
                    egui::ScrollArea::vertical()
                        .id_salt("app_traffic_stats_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let avail_w = (ui.available_width() - 8.0).max(240.0);
                            let icon_ctx = ui.ctx().clone();
                            let app_icons = &mut self.app_icons;
                            for (label, bytes, last_outbound) in rows {
                                let (badge_text, badge_col, has_badge_pill) = {
                                    let tag = last_outbound.trim().to_ascii_lowercase();
                                    if !tag.is_empty() {
                                        if tag.contains("direct") || tag.contains("bypass") || tag == "freedom" {
                                            ("Напрямую", pal.status_low, true)
                                        } else if tag.contains("block") || tag.contains("reject") || tag == "blackhole" {
                                            ("Блок", pal.status_high, true)
                                        } else {
                                            ("VPN", c_vpn, true)
                                        }
                                    } else if let Some(rt) = current_rt {
                                        let label_lc = label.trim().to_ascii_lowercase();
                                        let tok_raw = format!("processname:{label_lc}");
                                        let tok_exe = if label_lc.ends_with(".exe") {
                                            None
                                        } else {
                                            Some(format!("processname:{label_lc}.exe"))
                                        };
                                        let matches = |bucket: &str| {
                                            has_rule_line(bucket, &tok_raw)
                                                || tok_exe.as_deref().is_some_and(|t| has_rule_line(bucket, t))
                                        };
                                        if matches(&rt.block) {
                                            ("Блок", pal.status_high, true)
                                        } else if matches(&rt.direct) {
                                            ("Напрямую", pal.status_low, true)
                                        } else if matches(&rt.proxy) {
                                            ("VPN", c_vpn, true)
                                        } else {
                                            ("—", pal.text_muted, false)
                                        }
                                    } else {
                                        ("—", pal.text_muted, false)
                                    }
                                };

                                let (rr, _) = ui.allocate_exact_size(Vec2::new(avail_w, 40.0), Sense::hover());
                                let frac = if total > 0 { (bytes as f32 / total as f32).clamp(0.02, 1.0) } else { 0.0 };
                                let tex_id = app_icons.get_or_load(&icon_ctx, label).map(|t| t.id());
                                let p = ui.painter();
                                let row_cy = rr.center().y - 3.0;
                                p.line_segment(
                                    [Pos2::new(rr.left(), rr.bottom()), Pos2::new(rr.right(), rr.bottom())],
                                    Stroke::new(0.5_f32, pal.border_hairline),
                                );
                                if let Some(tid) = tex_id {
                                    let ir = Rect::from_center_size(Pos2::new(rr.left() + 10.0, row_cy), Vec2::splat(16.0));
                                    p.image(tid, ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                } else {
                                    p.circle_filled(Pos2::new(rr.left() + 8.0, row_cy), 3.0, pal.text_muted);
                                }

                                let bytes_str = format!("{} ({:.0}%)", format_bytes_short(bytes), frac * 100.0);
                                let bytes_font = FontId::monospace(10.5);
                                let bytes_w = p.layout_no_wrap(bytes_str.clone(), bytes_font.clone(), pal.text_secondary).size().x;
                                p.text(
                                    Pos2::new(rr.right(), row_cy),
                                    Align2::RIGHT_CENTER,
                                    bytes_str,
                                    bytes_font,
                                    pal.text_secondary,
                                );

                                let pill_right = (rr.right() - bytes_w - 10.0).max(rr.left() + 90.0);
                                let badge_font = FontId::new(9.5, FontFamily::Proportional);
                                let pill_left = if has_badge_pill {
                                    let bgal = p.layout_no_wrap(badge_text.to_string(), badge_font.clone(), badge_col);
                                    let pill_w = (bgal.size().x + 12.0).max(38.0);
                                    let pill = Rect::from_min_size(
                                        Pos2::new(pill_right - pill_w, row_cy - 8.5),
                                        Vec2::new(pill_w, 17.0),
                                    );
                                    p.rect(
                                        pill,
                                        CornerRadius::same(5),
                                        with_alpha(badge_col, if pal.is_light { 24 } else { 20 }),
                                        Stroke::new(1.0_f32, with_alpha(badge_col, if pal.is_light { 90 } else { 70 })),
                                        StrokeKind::Inside,
                                    );
                                    p.text(pill.center(), Align2::CENTER_CENTER, badge_text, badge_font, badge_col);
                                    pill.left()
                                } else {
                                    p.text(
                                        Pos2::new(pill_right - 4.0, row_cy),
                                        Align2::RIGHT_CENTER,
                                        badge_text,
                                        badge_font,
                                        badge_col,
                                    );
                                    pill_right - 18.0
                                };

                                let label_clip = Rect::from_min_max(
                                    Pos2::new(rr.left() + 26.0, rr.top()),
                                    Pos2::new((pill_left - 8.0).max(rr.left() + 30.0), rr.bottom()),
                                );
                                p.with_clip_rect(label_clip).text(
                                    Pos2::new(rr.left() + 26.0, row_cy),
                                    Align2::LEFT_CENTER,
                                    label,
                                    FontId::new(12.0, FontFamily::Name("semibold".into())),
                                    pal.text_primary,
                                );

                                let bar_y = rr.bottom() - 6.0;
                                let bar_w = (avail_w - 26.0) * frac;
                                p.line_segment(
                                    [Pos2::new(rr.left() + 26.0, bar_y), Pos2::new(rr.left() + 26.0 + bar_w, bar_y)],
                                    Stroke::new(2.0_f32, with_alpha(pal.text_primary, 130)),
                                );
                            }
                        });
                }
            } else if snap.connections.is_empty() {
                ui.add_space(104.0);
                ui.vertical_centered(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::new(22.0, 18.0), Sense::hover());
                    let ic = ir.center();
                    let s = Stroke::new(1.3_f32, pal.text_dim);
                    ui.painter().line_segment([Pos2::new(ic.x - 9.0, ic.y), Pos2::new(ic.x - 4.0, ic.y)], s);
                    ui.painter().line_segment([Pos2::new(ic.x - 4.0, ic.y), Pos2::new(ic.x - 1.5, ic.y - 6.0)], s);
                    ui.painter().line_segment([Pos2::new(ic.x - 1.5, ic.y - 6.0), Pos2::new(ic.x + 2.0, ic.y + 6.0)], s);
                    ui.painter().line_segment([Pos2::new(ic.x + 2.0, ic.y + 6.0), Pos2::new(ic.x + 4.5, ic.y)], s);
                    ui.painter().line_segment([Pos2::new(ic.x + 4.5, ic.y), Pos2::new(ic.x + 9.0, ic.y)], s);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Нет активных потоков трафика.").size(13.0).color(pal.text_secondary));
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Подключитесь, чтобы увидеть карту маршрутизации в реальном времени.").size(11.0).color(pal.text_muted));
                });
            } else {
                // Classify each source (respecting 1-click user override in app_buckets)
                let classify = |label: &str, outbound: &str| -> usize {
                    if let Some(&b) = self.app_buckets.get(&label.to_ascii_lowercase()) {
                        return b;
                    }
                    let lo = outbound.to_ascii_lowercase();
                    if lo.contains("direct") || lo.contains("bypass") || lo == "freedom" {
                        1
                    } else if lo.contains("block") || lo.contains("reject") || lo == "blackhole" {
                        2
                    } else {
                        0
                    }
                };

                let mut bucket_conns = [0usize; 3];
                let mut bucket_bytes = [0u64; 3];
                let mut sum_bytes: u64 = 0;
                for c in &snap.connections {
                    let b = classify(&c.label, &c.outbound);
                    bucket_conns[b] += c.count;
                    bucket_bytes[b] = bucket_bytes[b].saturating_add(c.bytes);
                    sum_bytes = sum_bytes.saturating_add(c.bytes);
                }
                let sum_conns: usize = bucket_conns.iter().sum();

                // Summary bar matching screenshot pixel-for-pixel
                let (sb_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
                let sbp = ui.painter();
                let c_vpn = Color32::from_rgb(0x7D, 0xD3, 0xFC);
                let c_dir = pal.status_low;
                let c_blk = pal.status_high;
                sbp.circle_filled(Pos2::new(sb_rect.left() + 4.0, sb_rect.center().y), 2.5, c_vpn);
                sbp.text(
                    Pos2::new(sb_rect.left() + 14.0, sb_rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("{sum_conns} соед. · {} источн.  ·  {}", snap.connections.len(), format_bytes_short(sum_bytes)),
                    FontId::monospace(10.5),
                    pal.text_secondary,
                );
                sbp.text(
                    Pos2::new(sb_rect.right(), sb_rect.center().y),
                    Align2::RIGHT_CENTER,
                    "Клик по сегменту меняет маршрут в 1 нажатие",
                    FontId::new(10.0, FontFamily::Proportional),
                    pal.text_muted,
                );
                sbp.line_segment(
                    [Pos2::new(sb_rect.left(), sb_rect.bottom() + 2.0), Pos2::new(sb_rect.right(), sb_rect.bottom() + 2.0)],
                    Stroke::new(0.5_f32, pal.border_hairline),
                );
                ui.add_space(16.0);

                // 2-column Bezier flow diagram inside ScrollArea
                let mut changed_rule_out: Option<(String, String, usize)> = None;
                let bucket_meta = [
                    ("VPN", c_vpn),
                    ("Напрямую", c_dir),
                    ("Блок", c_blk),
                ];
                let active_rt_opt = self
                    .selected_route_id
                    .and_then(|id| snap.routes.iter().find(|r| r.id == id))
                    .or_else(|| snap.routes.iter().find(|r| r.active))
                    .or_else(|| snap.routes.first());
                let app_buckets_ref = &self.app_buckets;
                let classify_row = |label: &str, rule_token: &str, outbound: &str| -> usize {
                    let tok_lc = rule_token.trim().to_ascii_lowercase();
                    if let Some(rt) = active_rt_opt {
                        if has_rule_line(&rt.block, &tok_lc) {
                            return 2;
                        }
                        if has_rule_line(&rt.direct, &tok_lc) {
                            return 1;
                        }
                        if has_rule_line(&rt.proxy, &tok_lc) {
                            return 0;
                        }
                    }
                    if let Some(&b) = app_buckets_ref.get(&label.to_ascii_lowercase()) {
                        return b;
                    }
                    let lo = outbound.to_ascii_lowercase();
                    if lo.contains("direct") || lo.contains("bypass") || lo == "freedom" {
                        1
                    } else if lo.contains("block") || lo.contains("reject") || lo == "blackhole" {
                        2
                    } else {
                        0
                    }
                };
                egui::ScrollArea::vertical()
                    .id_salt("flow_diagram_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = (ui.available_width() - 8.0).max(320.0);
                        let row_h = 48.0;
                        let gap_y = 6.0;
                        let right_w = 166.0_f32.min(avail_w * 0.31);
                        let mid_w = 64.0_f32.min(avail_w * 0.14).max(40.0);
                        let left_w = (avail_w - right_w - mid_w).max(220.0);
                        let left_h = (snap.connections.len() as f32) * (row_h + gap_y);
                        let right_h = 3.0 * 52.0 + 2.0 * 12.0;
                        let total_h = left_h.max(right_h + 12.0);

                        let (canvas_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, total_h), Sense::hover());
                        let right_x = canvas_rect.right() - right_w;
                        let right_top = canvas_rect.top() + 6.0;

                        // Bucket card anchors (left-center dot of VPN / Напрямую / Блок)
                        let mut bucket_anchors = [Pos2::ZERO; 3];
                        for (bi, (bname, bcol)) in bucket_meta.iter().enumerate() {
                            let by = right_top + bi as f32 * (52.0 + 12.0);
                            let card = Rect::from_min_size(Pos2::new(right_x, by), Vec2::new(right_w, 52.0));
                            bucket_anchors[bi] = Pos2::new(card.left(), card.center().y);
                            let p = ui.painter();
                            p.rect(
                                card,
                                CornerRadius::same(10),
                                pal.surface_glass,
                                Stroke::new(1.0_f32, pal.border_hairline),
                                StrokeKind::Inside,
                            );
                            p.circle_filled(Pos2::new(card.left() + 14.0, card.top() + 19.0), 3.0, *bcol);
                            p.text(
                                Pos2::new(card.left() + 24.0, card.top() + 19.0),
                                Align2::LEFT_CENTER,
                                *bname,
                                FontId::new(12.0, FontFamily::Name("semibold".into())),
                                pal.text_primary,
                            );
                            let pct = if sum_conns > 0 {
                                format!("{} соед. · {}%", bucket_conns[bi], (bucket_conns[bi] * 100) / sum_conns)
                            } else {
                                "0 соед.".to_string()
                            };
                            p.text(
                                Pos2::new(card.left() + 14.0, card.top() + 36.0),
                                Align2::LEFT_CENTER,
                                if bucket_conns[bi] > 0 { pct } else { "0 соед.".to_string() },
                                FontId::monospace(10.0),
                                pal.text_muted,
                            );
                            p.text(
                                Pos2::new(card.right() - 12.0, card.top() + 20.0),
                                Align2::RIGHT_CENTER,
                                format_bytes_short(bucket_bytes[bi]),
                                FontId::monospace(11.0),
                                pal.text_secondary,
                            );
                        }

                        // Left source rows + animated cubic Bezier streams to bucket cards
                        let flow_speed = 0.55 + self.smooth_traffic * 0.70;
                        let icon_ctx = ui.ctx().clone();
                        for (i, c) in snap.connections.iter().enumerate() {
                            let tok = if c.rule_token.trim().is_empty() {
                                format!("domain:{}", c.label)
                            } else {
                                c.rule_token.clone()
                            };
                            let b = classify_row(&c.label, &tok, &c.outbound);
                            // Item 7: Compare configured rule bucket against REAL core outbound
                            let actual_lo = c.outbound.to_ascii_lowercase();
                            let actual_b = if actual_lo.contains("direct") || actual_lo.contains("bypass") || actual_lo == "freedom" {
                                1
                            } else if actual_lo.contains("block") || actual_lo.contains("reject") || actual_lo == "blackhole" {
                                2
                            } else {
                                0
                            };
                            let mismatch = !actual_lo.is_empty() && actual_b != b;
                            let col = bucket_meta[b].1;
                            let ry = canvas_rect.top() + i as f32 * (row_h + gap_y);
                            let row = Rect::from_min_size(Pos2::new(canvas_rect.left(), ry), Vec2::new(left_w, row_h));

                            // Item 5: Extract & cache real Windows .exe icon (falls back to dot for domains)
                            let icon_tid = self.app_icons.get_or_load(&icon_ctx, &c.label).map(|t| t.id());

                            let p = ui.painter();
                            p.line_segment(
                                [Pos2::new(row.left(), row.bottom()), Pos2::new(row.right(), row.bottom())],
                                Stroke::new(0.5_f32, pal.border_hairline),
                            );
                            if let Some(tid) = icon_tid {
                                let ir = Rect::from_center_size(Pos2::new(row.left() + 9.0, row.center().y), Vec2::splat(16.0));
                                p.image(tid, ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                            } else {
                                p.circle_filled(Pos2::new(row.left() + 7.0, row.center().y), 2.8, col);
                            }
                            let name_clip = Rect::from_min_max(Pos2::new(row.left() + 20.0, row.top()), Pos2::new(row.right() - 128.0, row.bottom()));
                            p.with_clip_rect(name_clip).text(
                                Pos2::new(row.left() + 22.0, row.top() + 17.0),
                                Align2::LEFT_CENTER,
                                &c.label,
                                FontId::new(12.0, FontFamily::Name("semibold".into())),
                                pal.text_primary,
                            );
                            let sub = if mismatch {
                                let fact = match actual_b {
                                    1 => "Прямо",
                                    2 => "Блок",
                                    _ => "VPN",
                                };
                                format!("{}× · {} · факт: {fact}", c.count, format_bytes_short(c.bytes))
                            } else {
                                format!(
                                    "{}× · {}  ↓{} ↑{}",
                                    c.count,
                                    format_bytes_short(c.bytes),
                                    format_bytes_short(c.down_bytes),
                                    format_bytes_short(c.up_bytes),
                                )
                            };
                            p.with_clip_rect(name_clip).text(
                                Pos2::new(row.left() + 22.0, row.top() + 33.0),
                                Align2::LEFT_CENTER,
                                sub,
                                FontId::monospace(9.2),
                                if mismatch { pal.status_mid } else { pal.text_muted },
                            );

                            // Segmented [VPN | Прямо | Блок] pill
                            let seg_rect = Rect::from_min_max(
                                Pos2::new(row.right() - 122.0, row.center().y - 11.0),
                                Pos2::new(row.right() - 2.0, row.center().y + 11.0),
                            );
                            p.rect(seg_rect, CornerRadius::same(6), pal.surface_glass, Stroke::new(1.0_f32, pal.border_hairline), StrokeKind::Inside);
                            let sw = seg_rect.width() / 3.0;
                            for (bi, blbl) in ["VPN", "Прямо", "Блок"].iter().enumerate() {
                                let br = Rect::from_min_max(
                                    Pos2::new(seg_rect.left() + bi as f32 * sw, seg_rect.top()),
                                    Pos2::new(seg_rect.left() + (bi + 1) as f32 * sw, seg_rect.bottom()),
                                );
                                let bresp = ui.interact(br, Id::new(("flow_seg", &c.label, bi)), Sense::click());
                                if bresp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let p2 = ui.painter();
                                if b == bi {
                                    p2.rect_filled(br.shrink(1.0), CornerRadius::same(5), pal.surface_active);
                                }
                                p2.text(
                                    br.center(),
                                    Align2::CENTER_CENTER,
                                    *blbl,
                                    FontId::new(9.5, FontFamily::Proportional),
                                    if b == bi { bucket_meta[bi].1 } else { pal.text_muted },
                                );
                                if bresp.clicked() && b != bi {
                                    changed_rule_out = Some((c.label.clone(), tok.clone(), bi));
                                }
                            }

                            // Smooth cubic Bezier curve + animated travelling pulse dots
                            let p_draw = ui.painter();
                            let start = Pos2::new(row.right() + 2.0, row.center().y);
                            let end = bucket_anchors[b];
                            let cx = (start.x + end.x) * 0.5;
                            let c1 = Pos2::new(cx, start.y);
                            let c2 = Pos2::new(cx, end.y);
                            p_draw.add(egui::epaint::CubicBezierShape::from_points_stroke(
                                [start, c1, c2, end],
                                false,
                                Color32::TRANSPARENT,
                                Stroke::new(1.1_f32, with_alpha(col, 88)),
                            ));
                            p_draw.circle_filled(start, 2.0, col);
                            p_draw.circle_filled(end, 2.2, col);
                            for k in 0..2 {
                                let t = (self.sim_time * flow_speed + i as f32 * 0.23 + k as f32 * 0.5).fract();
                                let mt = 1.0 - t;
                                let px = mt * mt * mt * start.x + 3.0 * mt * mt * t * c1.x + 3.0 * mt * t * t * c2.x + t * t * t * end.x;
                                let py = mt * mt * mt * start.y + 3.0 * mt * mt * t * c1.y + 3.0 * mt * t * t * c2.y + t * t * t * end.y;
                                p_draw.circle_filled(Pos2::new(px, py), 3.6, with_alpha(col, 46));
                                p_draw.circle_filled(Pos2::new(px, py), 1.7, with_alpha(col, 230));
                            }
                        }
                    });
                if let Some((lbl, tok, bi)) = changed_rule_out {
                    self.app_buckets.insert(lbl.to_ascii_lowercase(), bi);
                    self.apply_rule_to_active_route(snap, &tok, bi);
                    let target_name = bucket_meta[bi].0;
                    self.push_local_notice(format!("{lbl} → {target_name}"));
                }
            }
            return;
        }

        // Sub-tab 2: Все правила
        if self.route_sub_tab == 2 {
            ui.add_space(78.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("No rules in this profile yet.").size(12.5).color(pal.text_muted));
            });
            return;
        }

        // Sub-tab 3: Приложения (full installed Windows apps list loaded asynchronously)
        if self.route_sub_tab == 3 {
            let current_rt: Option<&SimpleRoute> = self
                .selected_route_id
                .and_then(|id| snap.routes.iter().find(|r| r.id == id))
                .or_else(|| snap.routes.iter().find(|r| r.active))
                .or_else(|| snap.routes.first());
            if let Some(rt) = current_rt {
                self.route_default_proxy = rt.default_outbound != -2;
            }
            let is_selected_only = current_rt
                .map(|r| r.default_outbound == -2)
                .unwrap_or(!self.route_default_proxy);

            if !self.apps_loaded && !self.apps_loading {
                self.start_apps_load(ui.ctx());
            }

            self.draw_app_split_mode_strip(ui, pal, current_rt);
            ui.add_space(10.0);

            let total_count = self.installed_apps.len();
            let search_lc = self.apps_search.trim().to_ascii_lowercase();
            let only_running = self.apps_only_running;
            let filtered_indices: Vec<usize> = self
                .installed_apps
                .iter()
                .enumerate()
                .filter(|(_, app)| {
                    if only_running && !app.running {
                        return false;
                    }
                    if search_lc.is_empty() {
                        return true;
                    }
                    app.name.to_ascii_lowercase().contains(&search_lc)
                        || app.exe.to_ascii_lowercase().contains(&search_lc)
                })
                .map(|(idx, _)| idx)
                .collect();
            let shown_count = filtered_indices.len();

            // Top bar: search box + Все / Запущено chips + ↻ refresh + count
            let mut trigger_refresh = false;
            ui.horizontal(|ui| {
                let controls_w = 248.0;
                let search_w = (ui.available_width() - controls_w).max(120.0);
                ui.add_sized(
                    Vec2::new(search_w, 26.0),
                    egui::TextEdit::singleline(&mut self.apps_search)
                        .hint_text("Поиск приложения...")
                        .font(FontId::new(11.0, FontFamily::Proportional))
                        .vertical_align(Align::Center)
                        .margin(egui::Margin::symmetric(8, 0)),
                );
                ui.add_space(6.0);
                if chip_button(ui, &pal, "Все", !self.apps_only_running).clicked() {
                    self.apps_only_running = false;
                }
                ui.add_space(4.0);
                if chip_button(ui, &pal, "Запущено", self.apps_only_running).clicked() {
                    self.apps_only_running = true;
                }
                ui.add_space(6.0);
                let refresh_btn = ui.add_enabled(
                    !self.apps_loading,
                    egui::Button::new(
                        egui::RichText::new("↻")
                            .size(13.0)
                            .color(if self.apps_loading { pal.text_dim } else { pal.text_secondary }),
                    )
                    .fill(pal.surface_glass)
                    .stroke(Stroke::new(1.0_f32, pal.border_hairline))
                    .corner_radius(CornerRadius::same(6))
                    .min_size(Vec2::new(26.0, 26.0)),
                );
                if refresh_btn.clicked() {
                    trigger_refresh = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{shown_count} / {total_count}"))
                            .font(FontId::monospace(10.5))
                            .color(pal.text_muted),
                    );
                });
            });
            if trigger_refresh {
                self.start_apps_load(ui.ctx());
            }

            ui.add_space(8.0);

            if self.apps_loading && self.installed_apps.is_empty() {
                ui.add_space(64.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("Загрузка установленных приложений...")
                            .size(12.0)
                            .color(pal.text_muted),
                    );
                });
                return;
            }

            if filtered_indices.is_empty() {
                ui.add_space(64.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(if self.apps_only_running {
                            "Запущенные приложения не найдены."
                        } else {
                            "Приложения не найдены."
                        })
                        .size(12.0)
                        .color(pal.text_muted),
                    );
                });
                return;
            }

            enum AppRowAction {
                Auto(String),
                SetBucket(String, usize, &'static str),
            }
            let mut row_action: Option<AppRowAction> = None;
            let seg_labels: [&str; 3] = if is_selected_only {
                ["Авто (мимо)", "Через VPN", "Блок"]
            } else {
                ["Авто (VPN)", "Мимо VPN", "Блок"]
            };
            let seg_widths: [f32; 3] = [94.0, 86.0, 56.0];
            let seg_total_w: f32 = seg_widths.iter().sum();
            let icon_ctx = ui.ctx().clone();
            let c_vpn = Color32::from_rgb(0x7D, 0xD3, 0xFC);

            let row_h = 48.0;
            let installed_apps = &self.installed_apps;
            let app_icons = &mut self.app_icons;

            egui::ScrollArea::vertical()
                .id_salt("apps_scroll")
                .auto_shrink([false, false])
                .show_rows(ui, row_h, shown_count, |ui, row_range| {
                    for fi in row_range {
                        let app = &installed_apps[filtered_indices[fi]];
                        let tok_lc = format!("processname:{}", app.exe.to_ascii_lowercase());
                        let in_block = current_rt
                            .map(|rt| has_rule_line(&rt.block, &tok_lc))
                            .unwrap_or(false);
                        let in_direct = current_rt
                            .map(|rt| has_rule_line(&rt.direct, &tok_lc))
                            .unwrap_or(false);
                        let in_proxy = current_rt
                            .map(|rt| has_rule_line(&rt.proxy, &tok_lc))
                            .unwrap_or(false);

                        let active_seg = if in_block {
                            2
                        } else if is_selected_only {
                            if in_proxy { 1 } else { 0 }
                        } else if in_direct {
                            1
                        } else {
                            0
                        };

                        let icon_key = if !app.path.is_empty() {
                            app.path.as_str()
                        } else {
                            app.exe.as_str()
                        };
                        let icon_tid = app_icons.get_or_load(&icon_ctx, icon_key).map(|t| t.id());

                        let (r, r_hover) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
                        let p = ui.painter();
                        if r_hover.hovered() {
                            p.rect_filled(r, CornerRadius::same(6), pal.surface_hover);
                        }
                        p.line_segment(
                            [Pos2::new(r.left(), r.bottom() - 0.5), Pos2::new(r.right(), r.bottom() - 0.5)],
                            Stroke::new(0.5_f32, pal.border_hairline),
                        );

                        // Real .exe icon or clean dot fallback
                        let icon_center = Pos2::new(r.left() + 14.0, r.center().y);
                        if let Some(tid) = icon_tid {
                            let ir = Rect::from_center_size(icon_center, Vec2::splat(20.0));
                            p.image(tid, ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        } else {
                            let dot_col = if app.running { pal.status_low } else { pal.text_dim };
                            p.circle_filled(icon_center, 3.5, dot_col);
                        }

                        // Name + optional subtle green running dot + muted exe subtitle
                        let text_left = r.left() + 34.0;
                        let text_right = (r.right() - seg_total_w - 14.0).max(text_left + 40.0);
                        let name_right = if app.running {
                            (text_right - 14.0).max(text_left + 20.0)
                        } else {
                            text_right
                        };
                        let name_clip = Rect::from_min_max(Pos2::new(text_left, r.top()), Pos2::new(name_right, r.bottom()));
                        let sub_clip = Rect::from_min_max(Pos2::new(text_left, r.top()), Pos2::new(text_right, r.bottom()));
                        let name_font = FontId::new(12.2, FontFamily::Proportional);
                        let name_gal = p.layout_no_wrap(app.name.clone(), name_font.clone(), pal.text_primary);
                        p.with_clip_rect(name_clip).text(
                            Pos2::new(text_left, r.top() + 17.0),
                            Align2::LEFT_CENTER,
                            &app.name,
                            name_font,
                            pal.text_primary,
                        );
                        if app.running {
                            let dot_x = (text_left + name_gal.size().x + 8.0).min(text_right - 5.0);
                            if dot_x > text_left + 6.0 {
                                p.circle_filled(Pos2::new(dot_x, r.top() + 17.0), 2.8, pal.status_low);
                            }
                        }
                        p.with_clip_rect(sub_clip).text(
                            Pos2::new(text_left, r.top() + 33.0),
                            Align2::LEFT_CENTER,
                            &app.exe,
                            FontId::monospace(9.8),
                            pal.text_muted,
                        );

                        // Mode-aware segmented toggle
                        let seg_rect = Rect::from_min_max(
                            Pos2::new(r.right() - seg_total_w, r.center().y - 12.0),
                            Pos2::new(r.right(), r.center().y + 12.0),
                        );
                        p.rect(
                            seg_rect,
                            CornerRadius::same(6),
                            pal.surface_glass,
                            Stroke::new(1.0_f32, pal.border_hairline),
                            StrokeKind::Inside,
                        );

                        let mut seg_x = seg_rect.left();
                        for (bi, blbl) in seg_labels.iter().enumerate() {
                            let bw = seg_widths[bi];
                            let br = Rect::from_min_max(
                                Pos2::new(seg_x, seg_rect.top()),
                                Pos2::new(seg_x + bw, seg_rect.bottom()),
                            );
                            seg_x += bw;
                            let bresp = ui.interact(br, Id::new(("app_seg", &app.exe, fi, bi)), Sense::click());
                            if bresp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let p2 = ui.painter();
                            if active_seg == bi {
                                p2.rect_filled(br.shrink(1.0), CornerRadius::same(5), pal.surface_active);
                            }
                            let active_col = match (bi, is_selected_only) {
                                (0, _) => pal.text_primary,
                                (1, true) => c_vpn,
                                (1, false) => pal.status_low,
                                _ => pal.status_high,
                            };
                            p2.text(
                                br.center(),
                                Align2::CENTER_CENTER,
                                *blbl,
                                FontId::new(9.8, FontFamily::Proportional),
                                if active_seg == bi { active_col } else { pal.text_muted },
                            );
                            if bresp.clicked() {
                                match bi {
                                    0 => {
                                        if in_direct || in_proxy || in_block {
                                            row_action = Some(AppRowAction::Auto(app.exe.clone()));
                                        }
                                    }
                                    1 => {
                                        let target_bucket = if is_selected_only { 0 } else { 1 };
                                        row_action = Some(AppRowAction::SetBucket(
                                            app.exe.clone(),
                                            target_bucket,
                                            *blbl,
                                        ));
                                    }
                                    _ => {
                                        row_action = Some(AppRowAction::SetBucket(
                                            app.exe.clone(),
                                            2,
                                            *blbl,
                                        ));
                                    }
                                }
                            }
                        }
                    }
                });

            if let Some(action) = row_action {
                match action {
                    AppRowAction::Auto(exe) => {
                        let tok = format!("processName:{exe}");
                        self.remove_rule_from_active_route(snap, &tok);
                        self.app_buckets.remove(&exe.to_ascii_lowercase());
                        self.push_local_notice(format!("{exe} → Авто"));
                    }
                    AppRowAction::SetBucket(exe, target_bucket, label) => {
                        let tok = format!("processName:{exe}");
                        self.apply_rule_to_active_route(snap, &tok, target_bucket);
                        self.app_buckets.insert(exe.to_ascii_lowercase(), target_bucket);
                        self.push_local_notice(format!("{exe} → {label}"));
                    }
                }
            }
            return;
        }

        let is_ru = self.theme.locale == "ru";
        let current: Option<&SimpleRoute> = self
            .selected_route_id
            .and_then(|id| snap.routes.iter().find(|r| r.id == id))
            .or_else(|| snap.routes.iter().find(|r| r.active))
            .or_else(|| snap.routes.first());
        if let Some(rt) = current {
            self.route_default_proxy = rt.default_outbound != -2;
        }

        let (direct_txt, proxy_txt, block_txt) = if let Some(rt) = current {
            (rt.direct.as_str(), rt.proxy.as_str(), rt.block.as_str())
        } else {
            ("", "", "")
        };
        let count_lines = |s: &str| s.lines().map(str::trim).filter(|l| !l.is_empty()).count();
        let direct_count = count_lines(direct_txt);
        let proxy_count = count_lines(proxy_txt);
        let block_count = count_lines(block_txt);

        // Mutually exclusive app split mode selector + amber conflict warning card
        self.draw_app_split_mode_strip(ui, pal, current);

        ui.add_space(8.0);

        // Quick preset chips
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui.label(egui::RichText::new(if is_ru { "ПРЕСЕТЫ" } else { "PRESETS" }).size(9.5).color(pal.text_dim));
            if chip_button(ui, &pal, "+ RU без VPN", false).clicked() {
                self.engine.apply_ru_bypass();
                self.push_local_notice("RU без VPN applied");
            }
            if chip_button(ui, &pal, "+ YT + AI", false).clicked() {
                self.push_local_notice("YT + AI preset selected");
            }
            if chip_button(ui, &pal, "+ Банки", false).clicked() {
                self.push_local_notice("Банки preset selected");
            }
            if chip_button(ui, &pal, "+ Игры", false).clicked() {
                self.push_local_notice("Игры preset selected");
            }
            if chip_button(ui, &pal, "+ LAN Direct", false).clicked() {
                self.push_local_notice("LAN Direct preset selected");
            }
            if chip_button(ui, &pal, "+ Ads Block", false).clicked() {
                self.push_local_notice("Ads Block preset selected");
            }
        });

        ui.add_space(10.0);

        // Quick-Add Builder row: [input] [Напрямую | VPN | Блок] [+ Добавить]
        let mut quick_submit = false;
        let q_labels: [&str; 3] = if is_ru {
            ["Напрямую", "VPN", "Блок"]
        } else {
            ["Direct", "VPN", "Block"]
        };
        let add_btn_lbl = if is_ru { "+ Добавить" } else { "+ Add" };
        ui.horizontal(|ui| {
            let selector_w = 174.0;
            let add_w = 88.0;
            let input_w = (ui.available_width() - selector_w - add_w - 16.0).max(140.0);
            let resp = ui.add_sized(
                Vec2::new(input_w, 28.0),
                egui::TextEdit::singleline(&mut self.route_quick_input)
                    .hint_text(if is_ru {
                        "Сайт, .ru, IP или app.exe"
                    } else {
                        "Domain, .ru, IP, or app.exe"
                    })
                    .font(FontId::new(11.0, FontFamily::Proportional))
                    .vertical_align(Align::Center)
                    .margin(egui::Margin::symmetric(8, 0)),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                quick_submit = true;
            }
            ui.add_space(6.0);
            let (seg_rect, _) = ui.allocate_exact_size(Vec2::new(selector_w, 28.0), Sense::hover());
            ui.painter().rect(
                seg_rect,
                CornerRadius::same(7),
                pal.surface_glass,
                Stroke::new(1.0_f32, pal.border_hairline),
                StrokeKind::Inside,
            );
            let sw = seg_rect.width() / 3.0;
            let b_cols = [pal.status_low, Color32::from_rgb(0x7D, 0xD3, 0xFC), pal.status_high];
            for (bi, blbl) in q_labels.iter().enumerate() {
                let br = Rect::from_min_max(
                    Pos2::new(seg_rect.left() + bi as f32 * sw, seg_rect.top()),
                    Pos2::new(seg_rect.left() + (bi + 1) as f32 * sw, seg_rect.bottom()),
                );
                let bresp = ui.interact(br, Id::new(("route_quick_seg", bi)), Sense::click());
                if bresp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let active = self.route_quick_bucket == bi;
                if active {
                    ui.painter().rect_filled(br.shrink(2.0), CornerRadius::same(5), pal.surface_active);
                }
                ui.painter().text(
                    br.center(),
                    Align2::CENTER_CENTER,
                    *blbl,
                    FontId::new(10.0, FontFamily::Proportional),
                    if active { b_cols[bi] } else { pal.text_muted },
                );
                if bresp.clicked() {
                    self.route_quick_bucket = bi;
                }
            }
            ui.add_space(6.0);
            if ui
                .add_sized(
                    Vec2::new(add_w, 28.0),
                    egui::Button::new(
                        egui::RichText::new(add_btn_lbl)
                            .size(11.0)
                            .color(pal.text_primary),
                    )
                    .fill(pal.surface_active)
                    .stroke(Stroke::new(1.0_f32, pal.border_rim_bright))
                    .corner_radius(CornerRadius::same(7)),
                )
                .clicked()
            {
                quick_submit = true;
            }
        });
        if quick_submit {
            let raw_input = self.route_quick_input.trim().to_string();
            if let Some(token) = smart_rule_token(&raw_input) {
                let q_bucket = self.route_quick_bucket;
                let flow_bucket = match q_bucket {
                    0 => 1, // Direct
                    1 => 0, // Proxy (VPN)
                    _ => 2, // Block
                };
                self.apply_rule_to_active_route(snap, &token, flow_bucket);
                self.route_quick_input.clear();
                self.route_bucket = q_bucket;
                self.route_dirty = false;
                let (kind, clean) = describe_rule_token(&token, is_ru);
                let target_name = match (is_ru, q_bucket) {
                    (true, 0) => "Напрямую",
                    (true, 1) => "Через VPN",
                    (true, _) => "Блок",
                    (false, 0) => "Direct",
                    (false, 1) => "VPN",
                    (false, _) => "Block",
                };
                self.push_local_notice(if is_ru {
                    format!("Добавлено ({kind}) → {target_name}: {clean}")
                } else {
                    format!("Added ({kind}) → {target_name}: {clean}")
                });
            } else {
                self.push_local_notice(if is_ru {
                    "Введите сайт, .ru, IP или имя .exe"
                } else {
                    "Enter a domain, .ru, IP, or .exe name"
                });
            }
        }

        ui.add_space(6.0);

        // Route checker input with clean vector magnifier icon
        ui.horizontal(|ui| {
            let (ir, _) = ui.allocate_exact_size(Vec2::new(16.0, 26.0), Sense::hover());
            let mc = Pos2::new(ir.center().x - 1.0, ir.center().y - 1.0);
            ui.painter().circle_stroke(mc, 4.5, Stroke::new(1.1_f32, pal.text_dim));
            ui.painter().line_segment([Pos2::new(mc.x + 3.3, mc.y + 3.3), Pos2::new(mc.x + 6.0, mc.y + 6.0)], Stroke::new(1.1_f32, pal.text_dim));
            let input_w = (ui.available_width() - if self.route_check_query.trim().is_empty() { 0.0 } else { 104.0 }).max(160.0);
            ui.add_sized(
                Vec2::new(input_w, 26.0),
                egui::TextEdit::singleline(&mut self.route_check_query)
                    .hint_text(if is_ru {
                        "Проверить маршрут: myip.ru, youtube.com, 192.168.1.1"
                    } else {
                        "Check route: myip.ru, youtube.com, 192.168.1.1"
                    })
                    .font(FontId::new(11.0, FontFamily::Proportional)),
            );
            let q = self.route_check_query.trim().to_ascii_lowercase();
            if !q.is_empty() {
                let (verdict, vcol) = if block_txt.to_ascii_lowercase().contains(&q) {
                    (if is_ru { "БЛОК" } else { "BLOCK" }, pal.status_high)
                } else if proxy_txt.to_ascii_lowercase().contains(&q) {
                    (if is_ru { "ЧЕРЕЗ VPN" } else { "PROXY" }, Color32::from_rgb(0x7D, 0xD3, 0xFC))
                } else if direct_txt.to_ascii_lowercase().contains(&q)
                    || q.ends_with(".ru")
                    || q.ends_with(".рф")
                    || q.starts_with("192.168.")
                {
                    (if is_ru { "НАПРЯМУЮ" } else { "DIRECT" }, pal.status_low)
                } else if self.route_default_proxy {
                    (if is_ru { "ЧЕРЕЗ VPN" } else { "PROXY" }, Color32::from_rgb(0x7D, 0xD3, 0xFC))
                } else {
                    (if is_ru { "НАПРЯМУЮ" } else { "DIRECT" }, pal.status_low)
                };
                ui.label(egui::RichText::new(format!("→ {verdict}")).font(FontId::monospace(10.5)).color(vcol));
            }
        });

        ui.add_space(10.0);

        // Sliding underline bucket tabs with rule counts + Raw/List toggle
        let mut target_bx = ui.min_rect().left();
        let mut target_bw = 90.0;
        let mut b_bottom_y = ui.cursor().top() + 24.0;
        let bucket_labels = [
            if is_ru {
                format!("Напрямую ({direct_count})")
            } else {
                format!("Direct ({direct_count})")
            },
            if is_ru {
                format!("Через VPN ({proxy_count})")
            } else {
                format!("VPN ({proxy_count})")
            },
            if is_ru {
                format!("Блок ({block_count})")
            } else {
                format!("Block ({block_count})")
            },
        ];
        ui.horizontal(|ui| {
            for (idx, lbl) in bucket_labels.iter().enumerate() {
                let active = self.route_bucket == idx;
                let font = FontId::new(11.5, FontFamily::Proportional);
                let galley = ui.painter().layout_no_wrap(lbl.clone(), font.clone(), pal.text_primary);
                let (r, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 2.0, 24.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().text(
                    Pos2::new(r.left(), r.center().y),
                    Align2::LEFT_CENTER,
                    lbl,
                    font,
                    if active { pal.text_primary } else if resp.hovered() { pal.text_secondary } else { pal.text_muted },
                );
                if active {
                    target_bx = r.left();
                    target_bw = r.width();
                    b_bottom_y = r.bottom();
                }
                if resp.clicked() {
                    self.route_bucket = idx;
                }
                ui.add_space(14.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mode_lbl = if self.route_raw_mode {
                    if is_ru { "Списком" } else { "List View" }
                } else if is_ru {
                    "Режим текста"
                } else {
                    "Raw Text"
                };
                if text_action(ui, &pal, mode_lbl, true, false).clicked() {
                    self.route_raw_mode = !self.route_raw_mode;
                }
            });
        });
        if !self.bucket_init {
            self.bucket_ind_x = target_bx;
            self.bucket_ind_w = target_bw;
            self.bucket_init = true;
        } else {
            self.bucket_ind_x += (target_bx - self.bucket_ind_x) * k_ind;
            self.bucket_ind_w += (target_bw - self.bucket_ind_w) * k_ind;
        }
        ui.painter().line_segment(
            [Pos2::new(self.bucket_ind_x, b_bottom_y), Pos2::new(self.bucket_ind_x + self.bucket_ind_w, b_bottom_y)],
            Stroke::new(1.5_f32, accent),
        );

        ui.add_space(8.0);

        let active_text = match self.route_bucket {
            1 => proxy_txt,
            2 => block_txt,
            _ => direct_txt,
        };

        if !self.route_raw_mode {
            // Default Visual List Mode
            let entries: Vec<(usize, String)> = active_text
                .lines()
                .enumerate()
                .filter_map(|(idx, line)| {
                    let t = line.trim();
                    if t.is_empty() {
                        None
                    } else {
                        Some((idx, t.to_string()))
                    }
                })
                .collect();

            let mut delete_idx: Option<(usize, String)> = None;
            if entries.is_empty() {
                ui.add_space(34.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(if is_ru {
                            "Пока нет правил — добавьте сайт, .ru или приложение выше."
                        } else {
                            "No rules yet — add a site, .ru, IP, or app above."
                        })
                        .size(11.5)
                        .color(pal.text_muted),
                    );
                });
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("routing_rules_list")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = (ui.available_width() - 4.0).max(220.0);
                        let bucket_accent = match self.route_bucket {
                            1 => Color32::from_rgb(0x7D, 0xD3, 0xFC),
                            2 => pal.status_high,
                            _ => pal.status_low,
                        };
                        for (orig_idx, raw_rule) in &entries {
                            let (badge, display_val) = describe_rule_token(raw_rule, is_ru);
                            let (row, r_hover) = ui.allocate_exact_size(Vec2::new(avail_w, 34.0), Sense::hover());
                            let p = ui.painter();
                            if r_hover.hovered() {
                                p.rect_filled(row, CornerRadius::same(6), pal.surface_hover);
                            }
                            p.line_segment(
                                [Pos2::new(row.left(), row.bottom() - 0.5), Pos2::new(row.right(), row.bottom() - 0.5)],
                                Stroke::new(0.5_f32, pal.border_hairline),
                            );

                            // Friendly type pill badge
                            let badge_font = FontId::new(9.8, FontFamily::Proportional);
                            let badge_gal = p.layout_no_wrap(badge.to_string(), badge_font.clone(), bucket_accent);
                            let pill_w = (badge_gal.size().x + 14.0).max(52.0);
                            let pill = Rect::from_min_size(
                                Pos2::new(row.left() + 6.0, row.center().y - 10.0),
                                Vec2::new(pill_w, 20.0),
                            );
                            p.rect(
                                pill,
                                CornerRadius::same(5),
                                with_alpha(bucket_accent, if pal.is_light { 24 } else { 20 }),
                                Stroke::new(1.0_f32, with_alpha(bucket_accent, if pal.is_light { 90 } else { 70 })),
                                StrokeKind::Inside,
                            );
                            p.text(pill.center(), Align2::CENTER_CENTER, badge, badge_font, bucket_accent);

                            // Clean readable value
                            let val_clip = Rect::from_min_max(
                                Pos2::new(pill.right() + 10.0, row.top()),
                                Pos2::new(row.right() - 34.0, row.bottom()),
                            );
                            p.with_clip_rect(val_clip).text(
                                Pos2::new(pill.right() + 10.0, row.center().y),
                                Align2::LEFT_CENTER,
                                &display_val,
                                FontId::monospace(11.0),
                                pal.text_primary,
                            );

                            // One-click delete × button
                            let del_rect = Rect::from_center_size(
                                Pos2::new(row.right() - 16.0, row.center().y),
                                Vec2::splat(22.0),
                            );
                            let del_resp = ui.interact(
                                del_rect,
                                Id::new(("route_rule_del", self.route_bucket, *orig_idx)),
                                Sense::click(),
                            );
                            if del_resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                p.rect_filled(del_rect, CornerRadius::same(5), pal.surface_active);
                            }
                            p.text(
                                del_rect.center(),
                                Align2::CENTER_CENTER,
                                "×",
                                FontId::new(14.0, FontFamily::Proportional),
                                if del_resp.hovered() { pal.status_high } else { pal.text_muted },
                            );
                            if del_resp.clicked() {
                                delete_idx = Some((*orig_idx, display_val));
                            }
                        }
                    });
            }

            if let Some((rm_idx, label)) = delete_idx {
                if let Some(rt) = current {
                    let updated = active_text
                        .lines()
                        .enumerate()
                        .filter_map(|(i, l)| {
                            let t = l.trim();
                            if i == rm_idx || t.is_empty() {
                                None
                            } else {
                                Some(t)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    let (mut d, mut p, mut b) = (rt.direct.clone(), rt.proxy.clone(), rt.block.clone());
                    match self.route_bucket {
                        1 => p = updated,
                        2 => b = updated,
                        _ => d = updated,
                    }
                    let def_out = if self.route_default_proxy { -1 } else { -2 };
                    self.engine.update_route_simple(rt.id, d, p, b, def_out);
                    self.route_dirty = false;
                    self.push_local_notice(if is_ru {
                        format!("Удалено: {label}")
                    } else {
                        format!("Removed: {label}")
                    });
                }
            }
            return;
        }

        // Raw Text Mode for power users
        let hint = match self.route_bucket {
            1 => if is_ru {
                "По одному на строку: suffix:, domain:, processName:app.exe, ruleset:, CIDR."
            } else {
                "Forces matching domains, IPs, processName:app.exe, or rule-sets through VPN."
            },
            2 => if is_ru {
                "Блокирует рекламу, трекеры, домены и processName:app.exe."
            } else {
                "Rejects matching ads, trackers, domains, or processName:app.exe cleanly."
            },
            _ => if is_ru {
                "По одному на строку: suffix:, domain:, processName:example.exe, ruleset:, CIDR."
            } else {
                "One per line: suffix:, domain:, processName:example.exe, process:, ruleset:, CIDR."
            },
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(hint).size(10.0).color(pal.text_muted));
            if self.route_dirty {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if chip_button(ui, &pal, if is_ru { "Сохранить" } else { "Save" }, true).clicked() {
                        if let Some(rt) = current {
                            let (mut d, mut p, mut b) = (rt.direct.clone(), rt.proxy.clone(), rt.block.clone());
                            match self.route_bucket {
                                1 => p = self.route_edit_buf.clone(),
                                2 => b = self.route_edit_buf.clone(),
                                _ => d = self.route_edit_buf.clone(),
                            }
                            let def_out = if self.route_default_proxy { -1 } else { -2 };
                            self.engine.update_route_simple(rt.id, d, p, b, def_out);
                            self.route_dirty = false;
                            self.push_local_notice("Правила маршрутизации сохранены");
                        }
                    }
                });
            }
        });
        ui.add_space(6.0);

        let rt_id = current.map(|r| r.id).unwrap_or(-1);
        let load_key = (rt_id, self.route_bucket);
        if self.route_edit_loaded != load_key || (!self.route_dirty && self.route_edit_src != active_text) {
            self.route_edit_loaded = load_key;
            self.route_edit_src = active_text.to_string();
            self.route_edit_buf = active_text.trim().to_string();
            self.route_dirty = false;
        }

        let placeholder = match self.route_bucket {
            1 => "suffix:youtube.com\nprocessName:discord.exe\nruleset:geosite-ru-blocked",
            2 => "ruleset:geosite-category-ads-all\nprocessName:example.exe",
            _ => "suffix:ru\nsuffix:рф\nprocessName:steam.exe\nruleset:geoip-ru",
        };

        egui::ScrollArea::vertical()
            .id_salt("routing_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(pal.surface_glass)
                    .stroke(Stroke::new(1.0_f32, pal.border_hairline))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        let resp = ui.add_sized(
                            Vec2::new(ui.available_width(), 155.0),
                            egui::TextEdit::multiline(&mut self.route_edit_buf)
                                .hint_text(placeholder)
                                .font(FontId::monospace(11.0))
                                .frame(false)
                                .desired_width(f32::INFINITY),
                        );
                        if resp.changed() {
                            self.route_dirty = true;
                        }
                    });
            });
    }

    fn draw_subscriptions_tab(
        &mut self,
        ui: &mut egui::Ui,
        pal: ThemePalette,
        snap: &EngineSnapshot,
    ) {
        // Exact aether-tauri whisper-clean hairline rows (zero permanent input box, zero "2 groups" header!)
        egui::ScrollArea::vertical()
            .id_salt("groups_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if snap.groups.is_empty() {
                    ui.add_space(44.0);
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("No groups configured.").size(13.0).color(pal.text_muted));
                    });
                } else {
                    for g in &snap.groups {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::hover());
                        let painter = ui.painter();
                        painter.line_segment(
                            [Pos2::new(r.left(), r.bottom() - 0.5), Pos2::new(r.right(), r.bottom() - 0.5)],
                            Stroke::new(0.5_f32, pal.border_hairline),
                        );
                        painter.text(
                            Pos2::new(r.left(), r.center().y - 7.0),
                            Align2::LEFT_CENTER,
                            truncate_str(&g.name, 42),
                            FontId::new(13.0, FontFamily::Proportional),
                            pal.text_primary,
                        );
                        let sub_text = if g.is_subscription {
                            format!("{} profiles · subscription", g.profile_count)
                        } else {
                            format!("{} profiles", g.profile_count)
                        };
                        painter.text(
                            Pos2::new(r.left(), r.center().y + 10.0),
                            Align2::LEFT_CENTER,
                            sub_text,
                            FontId::new(11.0, FontFamily::Proportional),
                            pal.text_muted,
                        );
                        if g.is_subscription {
                            let sync_rect = Rect::from_min_max(
                                Pos2::new(r.right() - 108.0, r.top() + 14.0),
                                Pos2::new(r.right() - 52.0, r.bottom() - 14.0),
                            );
                            let sr = ui.interact(sync_rect, Id::new(("sub_sync", g.id)), Sense::click());
                            if sr.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            painter.text(
                                Pos2::new(sync_rect.right(), r.center().y),
                                Align2::RIGHT_CENTER,
                                "Sync",
                                FontId::new(11.5, FontFamily::Proportional),
                                if sr.hovered() { pal.text_primary } else { pal.text_secondary },
                            );
                            if sr.clicked() {
                                self.engine.sync_subscriptions();
                            }
                        }
                        if snap.groups.len() > 1 {
                            let del_rect = Rect::from_min_max(
                                Pos2::new(r.right() - 46.0, r.top() + 14.0),
                                Pos2::new(r.right(), r.bottom() - 14.0),
                            );
                            let dr = ui.interact(del_rect, Id::new(("sub_del", g.id)), Sense::click());
                            if dr.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            painter.text(
                                Pos2::new(r.right(), r.center().y),
                                Align2::RIGHT_CENTER,
                                "Delete",
                                FontId::new(11.5, FontFamily::Proportional),
                                if dr.hovered() { pal.status_high } else { pal.text_muted },
                            );
                            if dr.clicked() {
                                self.engine.delete_group(g.id);
                            }
                        }
                    }
                }

                ui.add_space(16.0);
                let qr_clicked_outside;
                if !self.sub_form_open {
                    let mut clicked_qr = false;
                    ui.horizontal(|ui| {
                        let (tr, resp) = ui.allocate_exact_size(Vec2::new(82.0, 22.0), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().text(
                            Pos2::new(tr.left(), tr.center().y),
                            Align2::LEFT_CENTER,
                            "+ Add Group",
                            FontId::new(11.5, FontFamily::Proportional),
                            if resp.hovered() { pal.text_primary } else { pal.text_muted },
                        );
                        if resp.clicked() {
                            self.sub_form_open = true;
                        }
                        ui.add_space(18.0);
                        clicked_qr = draw_qr_scan_action(ui, &pal, self.qr_scanning);
                    });
                    qr_clicked_outside = clicked_qr;
                } else {
                    let mut clicked_qr = false;
                    ui.vertical(|ui| {
                        ui.add_sized(
                            Vec2::new(ui.available_width(), 28.0),
                            egui::TextEdit::singleline(&mut self.sub_name_input)
                                .hint_text("Name"),
                        );
                        ui.add_space(6.0);
                        ui.add_sized(
                            Vec2::new(ui.available_width(), 28.0),
                            egui::TextEdit::singleline(&mut self.sub_url_input)
                                .hint_text("Subscription URL (https://...)"),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            clicked_qr = draw_qr_scan_action(ui, &pal, self.qr_scanning);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if text_action(ui, &pal, "Add", !self.sub_url_input.trim().is_empty() || !self.sub_name_input.trim().is_empty(), true).clicked() {
                                    let name = std::mem::take(&mut self.sub_name_input);
                                    let url = std::mem::take(&mut self.sub_url_input);
                                    let clean_name = if name.trim().is_empty() {
                                        "Subscription".to_string()
                                    } else {
                                        name.trim().to_string()
                                    };
                                    let clean_url = if url.trim().is_empty() { None } else { Some(url.trim().to_string()) };
                                    self.engine.add_group(clean_name, clean_url);
                                    self.sub_form_open = false;
                                }
                                ui.add_space(16.0);
                                if text_action(ui, &pal, "Cancel", true, false).clicked() {
                                    self.sub_form_open = false;
                                }
                            });
                        });
                    });
                    qr_clicked_outside = clicked_qr;
                }
                if qr_clicked_outside {
                    let ctx = ui.ctx().clone();
                    self.start_qr_scan(&ctx);
                }
            });
    }

    fn draw_logs_tab(&mut self, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot) {
        let filtered: Vec<String> = {
            let source_logs: &[String] = if self.log_auto_scroll {
                &snap.logs[self.logs_cleared_len.min(snap.logs.len())..]
            } else {
                &self.frozen_logs
            };
            source_logs
                .iter()
                .filter(|l| {
                    let up = l.to_ascii_uppercase();
                    match self.log_filter {
                        1 => up.contains("INFO"),
                        2 => up.contains("WARN"),
                        3 => up.contains("ERR") || up.contains("FATAL"),
                        _ => true,
                    }
                })
                .cloned()
                .collect()
        };

        // Exact LogsTab.tsx filter strip (ALL / INFO / WARN / ERR + Pause / Copy / Clear)
        ui.horizontal(|ui| {
            for (idx, lbl) in ["ALL", "INFO", "WARN", "ERR"].iter().enumerate() {
                let active = self.log_filter == idx;
                let font = FontId::new(10.5, FontFamily::Proportional);
                let galley = ui.painter().layout_no_wrap((*lbl).to_string(), font.clone(), pal.text_primary);
                let (r, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 4.0, 22.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().text(
                    Pos2::new(r.left() + 2.0, r.center().y),
                    Align2::LEFT_CENTER,
                    *lbl,
                    font,
                    if active { pal.text_primary } else if resp.hovered() { pal.text_secondary } else { pal.text_muted },
                );
                if resp.clicked() {
                    self.log_filter = idx;
                }
                ui.add_space(12.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if text_action(ui, &pal, "Copy", !filtered.is_empty(), false).clicked() {
                    ui.ctx().copy_text(filtered.join("\n"));
                    self.push_local_notice("Logs copied");
                }
                ui.add_space(14.0);
                let lbl = if self.log_auto_scroll { "Pause" } else { "Resume" };
                if text_action(ui, &pal, lbl, true, false).clicked() {
                    if self.log_auto_scroll {
                        self.frozen_logs = snap.logs[self.logs_cleared_len.min(snap.logs.len())..].to_vec();
                    }
                    self.log_auto_scroll = !self.log_auto_scroll;
                }
            });
        });

        ui.add_space(10.0);

        // Borderless monospace log stream matching LogsTab.tsx
        egui::ScrollArea::vertical()
            .id_salt("logs_scroll")
            .stick_to_bottom(self.log_auto_scroll)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filtered.is_empty() {
                    ui.add_space(44.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("No log entries.")
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                    });
                } else {
                    for line in &filtered {
                        let up = line.to_ascii_uppercase();
                        let col = if up.contains("ERR") || up.contains("FATAL") {
                            pal.status_high
                        } else if up.contains("WARN") {
                            pal.status_mid
                        } else {
                            pal.text_secondary
                        };
                        let display_line = line
                            .replace("ThroneCore", "Aether Core")
                            .replace("Throne!", "Aether Core!")
                            .replace("Throne", "Aether Core");
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(display_line)
                                    .font(FontId::monospace(10.5))
                                    .color(col),
                            )
                            .selectable(true)
                            .wrap(),
                        );
                    }
                }
            });
    }

    fn draw_appearance_tab(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        pal: ThemePalette,
    ) {
        let mut changed = false;
        let accent = self.theme.accent_color(&pal);
        let is_ru = self.theme.locale == "ru";

    egui::ScrollArea::vertical()
        .id_salt("appearance_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = (ui.available_width() - 12.0).max(200.0);
            ui.set_max_width(avail_w);
            // 1. THEME (6 themes in 1 row matching AppearanceTab.tsx!)
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("THEME").size(10.0).color(pal.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (cr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    ui.painter().circle_filled(cr.center(), 5.5, pal.bg_canvas);
                    ui.painter().circle_stroke(cr.center(), 5.5, Stroke::new(1.0_f32, pal.border_rim_bright));
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Custom Bg").size(11.0).color(pal.text_muted));
                });
            });
            ui.add_space(8.0);
                let theme_gap = 6.0;
                let theme_w = ((avail_w - theme_gap * 5.0) / 6.0).max(74.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme_gap;
                    for t in THEMES {
                        let active = self.theme.theme_id == t.id;
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(theme_w, 32.0), Sense::click());
                        if resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let painter = ui.painter();
                        painter.rect(
                            r,
                            CornerRadius::same(8),
                            if active {
                                pal.surface_active
                            } else if resp.hovered() {
                                pal.surface_hover
                            } else {
                                pal.surface_glass
                            },
                            Stroke::new(
                                1.0_f32,
                                if active {
                                    pal.border_rim_bright
                                } else {
                                    pal.border_hairline
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        painter.circle_filled(Pos2::new(r.left() + 12.0, r.center().y), 4.5, t.bg_canvas);
                        painter.circle_stroke(Pos2::new(r.left() + 12.0, r.center().y), 4.5, Stroke::new(1.0_f32, pal.border_rim_bright));
                        let lbl_clip = Rect::from_min_max(Pos2::new(r.left() + 22.0, r.top()), Pos2::new(r.right() - 4.0, r.bottom()));
                        painter.with_clip_rect(lbl_clip).text(
                            Pos2::new(r.left() + 22.0, r.center().y),
                            Align2::LEFT_CENTER,
                            t.label,
                            FontId::new(11.0, FontFamily::Proportional),
                            if active { pal.text_primary } else { pal.text_secondary },
                        );
                        if resp.clicked() && self.theme.theme_id != t.id {
                            self.theme.theme_id = t.id.to_string();
                            apply_egui_visuals(ctx, self.theme.palette());
                            changed = true;
                        }
                    }
                });

                ui.add_space(16.0);

                // 2. BACKDROP (left) & SOUND FEEDBACK (right) — explicit full-width split, ZERO collision!
                let (bs_row, _) = ui.allocate_exact_size(Vec2::new(avail_w, 54.0), Sense::hover());
                let left_bs = Rect::from_min_max(bs_row.min, Pos2::new(bs_row.center().x, bs_row.bottom()));
                let right_bs = Rect::from_min_max(Pos2::new(bs_row.center().x, bs_row.top()), bs_row.max);

                let mut l_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_bs));
                section_label(&mut l_ui, &pal, "Backdrop");
                egui::Frame::new()
                    .fill(pal.surface_glass)
                    .stroke(Stroke::new(1.0_f32, pal.border_hairline))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(2))
                    .show(&mut l_ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (id, lbl) in [("none", "Solid"), ("mica", "Mica"), ("acrylic", "Acrylic")] {
                                let active = self.theme.backdrop == id;
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(56.0, 24.0), Sense::click());
                                if resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if active {
                                    ui.painter().rect_filled(r, CornerRadius::same(6), pal.surface_active);
                                }
                                ui.painter().text(
                                    r.center(),
                                    Align2::CENTER_CENTER,
                                    lbl,
                                    FontId::new(11.0, FontFamily::Proportional),
                                    if active { pal.text_primary } else { pal.text_muted },
                                );
                                if resp.clicked() && self.theme.backdrop != id {
                                    self.theme.backdrop = id.to_string();
                                    changed = true;
                                }
                            }
                        });
                    });

                let mut r_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_bs).layout(Layout::top_down(Align::Max)));
                section_label(&mut r_ui, &pal, "Sound Feedback");
                let (sb_rect, sb_resp) = r_ui.allocate_exact_size(Vec2::new(108.0, 28.0), Sense::click());
                if sb_resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                r_ui.painter().rect(
                    sb_rect,
                    CornerRadius::same(8),
                    if self.theme.sound_enabled { pal.surface_active } else { pal.surface_glass },
                    Stroke::new(1.0_f32, if self.theme.sound_enabled { pal.border_rim_bright } else { pal.border_hairline }),
                    StrokeKind::Inside,
                );
                let sp_col = if self.theme.sound_enabled { pal.text_primary } else { pal.text_secondary };
                let sc = Pos2::new(sb_rect.left() + 14.0, sb_rect.center().y);
                let spk = Stroke::new(1.2_f32, sp_col);
                r_ui.painter().rect_stroke(Rect::from_min_max(Pos2::new(sc.x - 4.0, sc.y - 2.5), Pos2::new(sc.x - 1.0, sc.y + 2.5)), CornerRadius::ZERO, spk, StrokeKind::Inside);
                r_ui.painter().line_segment([Pos2::new(sc.x - 1.0, sc.y - 2.5), Pos2::new(sc.x + 2.5, sc.y - 5.0)], spk);
                r_ui.painter().line_segment([Pos2::new(sc.x + 2.5, sc.y - 5.0), Pos2::new(sc.x + 2.5, sc.y + 5.0)], spk);
                r_ui.painter().line_segment([Pos2::new(sc.x + 2.5, sc.y + 5.0), Pos2::new(sc.x - 1.0, sc.y + 2.5)], spk);
                if self.theme.sound_enabled {
                    r_ui.painter().line_segment([Pos2::new(sc.x + 5.0, sc.y - 2.5), Pos2::new(sc.x + 5.0, sc.y + 2.5)], spk);
                } else {
                    r_ui.painter().line_segment([Pos2::new(sc.x + 4.5, sc.y - 2.0), Pos2::new(sc.x + 7.5, sc.y + 2.0)], spk);
                    r_ui.painter().line_segment([Pos2::new(sc.x + 7.5, sc.y - 2.0), Pos2::new(sc.x + 4.5, sc.y + 2.0)], spk);
                }
                r_ui.painter().text(Pos2::new(sb_rect.left() + 28.0, sb_rect.center().y), Align2::LEFT_CENTER, "Glass Clicks", FontId::new(11.0, FontFamily::Proportional), sp_col);
                if sb_resp.clicked() {
                    self.theme.sound_enabled = !self.theme.sound_enabled;
                    changed = true;
                }

                ui.add_space(16.0);

                // 3. HERO VISUAL split into Ribbons (3-col) & Alternatives (4-col) matching AppearanceTab.tsx!
                section_label(ui, &pal, if is_ru { "Визуал" } else { "Hero Visual" });
                ui.label(egui::RichText::new(if is_ru { "Ленты" } else { "Ribbons" }).size(10.0).color(pal.text_dim));
                ui.add_space(4.0);
                let r_gap = 6.0;
                let rib_w = ((avail_w - r_gap * 2.0) / 3.0).max(120.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = r_gap;
                    for opt in HERO_MODES.iter().filter(|m| m.is_ribbon) {
                        let active = self.theme.hero_mode == opt.mode;
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(rib_w, 44.0), Sense::click());
                        if resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let painter = ui.painter();
                        painter.rect(
                            r,
                            CornerRadius::same(8),
                            if active { pal.surface_active } else if resp.hovered() { pal.surface_hover } else { pal.surface_glass },
                            Stroke::new(1.0_f32, if active { pal.border_rim_bright } else { pal.border_hairline }),
                            StrokeKind::Inside,
                        );
                        let clip = r.shrink2(Vec2::new(10.0, 2.0));
                        let cp = painter.with_clip_rect(clip);
                        let opt_label = if is_ru { opt.label_ru } else { opt.label };
                        let opt_sub = if is_ru { opt.subtitle_ru } else { opt.subtitle };
                        cp.text(Pos2::new(r.left() + 10.0, r.top() + 15.0), Align2::LEFT_CENTER, opt_label, FontId::new(11.5, FontFamily::Proportional), if active { pal.text_primary } else { pal.text_secondary });
                        cp.text(Pos2::new(r.left() + 10.0, r.top() + 30.0), Align2::LEFT_CENTER, opt_sub, FontId::new(9.8, FontFamily::Proportional), pal.text_muted);
                        if resp.clicked() && self.theme.hero_mode != opt.mode {
                            self.theme.hero_mode = opt.mode;
                            changed = true;
                        }
                    }
                });

                ui.add_space(10.0);
                ui.label(egui::RichText::new(if is_ru { "Другие формы" } else { "Alternatives" }).size(10.0).color(pal.text_dim));
                ui.add_space(4.0);
                let alt_w = ((avail_w - r_gap * 3.0) / 4.0).max(96.0);
                egui::Grid::new("hero_alt_grid")
                    .num_columns(4)
                    .spacing(Vec2::new(r_gap, r_gap))
                    .show(ui, |ui| {
                        for (idx, opt) in HERO_MODES.iter().filter(|m| !m.is_ribbon).enumerate() {
                            let active = self.theme.hero_mode == opt.mode;
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(alt_w, 44.0), Sense::click());
                            if resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let painter = ui.painter();
                            painter.rect(
                                r,
                                CornerRadius::same(8),
                                if active { pal.surface_active } else if resp.hovered() { pal.surface_hover } else { pal.surface_glass },
                                Stroke::new(1.0_f32, if active { pal.border_rim_bright } else { pal.border_hairline }),
                                StrokeKind::Inside,
                            );
                            let clip = r.shrink2(Vec2::new(10.0, 2.0));
                            let cp = painter.with_clip_rect(clip);
                            let opt_label = if is_ru { opt.label_ru } else { opt.label };
                            let opt_sub = if is_ru { opt.subtitle_ru } else { opt.subtitle };
                            cp.text(Pos2::new(r.left() + 10.0, r.top() + 15.0), Align2::LEFT_CENTER, opt_label, FontId::new(11.5, FontFamily::Proportional), if active { pal.text_primary } else { pal.text_secondary });
                            cp.text(Pos2::new(r.left() + 10.0, r.top() + 30.0), Align2::LEFT_CENTER, opt_sub, FontId::new(9.8, FontFamily::Proportional), pal.text_muted);
                            if resp.clicked() && self.theme.hero_mode != opt.mode {
                                self.theme.hero_mode = opt.mode;
                                changed = true;
                            }
                            if idx % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });

                ui.add_space(16.0);

                // 4. Glass Color & Motion (exact hex + swatch right-aligned + full-width hairline sliders!)
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("GLASS COLOR & MOTION").size(10.0).color(pal.text_dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (cr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        let tc = parse_hex_color(&self.theme.tint_hex).unwrap_or(Color32::WHITE);
                        ui.painter().circle_filled(cr.center(), 5.5, tc);
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(&self.theme.tint_hex).font(FontId::monospace(10.5)).color(pal.text_muted));
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for sw in TINT_SWATCHES {
                        let col = parse_hex_color(sw.hex).unwrap_or(Color32::WHITE);
                        let active = self.theme.tint_hex.eq_ignore_ascii_case(sw.hex);
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        let painter = ui.painter();
                        painter.circle_filled(r.center(), 9.0, col);
                        if active || resp.hovered() {
                            painter.circle_stroke(
                                r.center(),
                                12.0,
                                Stroke::new(
                                    if active { 1.5_f32 } else { 1.0_f32 },
                                    if active { pal.text_primary } else { pal.border_rim },
                                ),
                            );
                        }
                        if resp.on_hover_text(sw.label).clicked() {
                            self.theme.tint_hex = sw.hex.to_string();
                            changed = true;
                        }
                    }
                });

                ui.add_space(10.0);
                let tint_readout = format!("{:.0}%", self.theme.tint_strength * 100.0);
                changed |= labeled_slider(ui, &pal, "Tint Strength", &mut self.theme.tint_strength, 0.0..=1.0, tint_readout);
                let bright_readout = format!("{:.0}%", self.theme.brightness * 100.0);
                changed |= labeled_slider(ui, &pal, "Luminance", &mut self.theme.brightness, 0.45..=1.5, bright_readout);
                let speed_readout = format!("{:.0}%", self.theme.speed * 100.0);
                changed |= labeled_slider(ui, &pal, "Motion Speed", &mut self.theme.speed, 0.2..=2.0, speed_readout);

                ui.add_space(16.0);

                // 5. UI Accent + hex + swatch right-aligned
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("UI ACCENT").size(10.0).color(pal.text_dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (cr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        ui.painter().circle_filled(cr.center(), 5.5, accent);
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(&self.theme.accent_hex).font(FontId::monospace(10.5)).color(pal.text_muted));
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for sw in ACCENT_SWATCHES {
                        let col = parse_hex_color(sw.hex).unwrap_or(Color32::WHITE);
                        let active = self.theme.accent_hex.eq_ignore_ascii_case(sw.hex);
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        let painter = ui.painter();
                        painter.circle_filled(r.center(), 9.0, col);
                        if active || resp.hovered() {
                            painter.circle_stroke(
                                r.center(),
                                12.0,
                                Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, if active { accent } else { pal.border_rim }),
                            );
                        }
                        if resp.on_hover_text(sw.label).clicked() {
                            self.theme.accent_hex = sw.hex.to_string();
                            changed = true;
                        }
                    }
                });

                ui.add_space(16.0);

                // 5b. Масштаб интерфейса (UI Scale)
                section_label(ui, &pal, if is_ru { "Масштаб интерфейса" } else { "UI Scale" });
                changed |= draw_ui_scale_chips(ui, &pal, &mut self.theme.ui_scale);
                ui.add_space(6.0);
                let scale_readout = format!("{:.0}%", self.theme.ui_scale * 100.0);
                changed |= labeled_slider_stepped(
                    ui,
                    &pal,
                    if is_ru { "Масштаб" } else { "Zoom" },
                    "appearance_ui_scale",
                    &mut self.theme.ui_scale,
                    0.85..=1.5,
                    0.05,
                    scale_readout,
                );

                ui.add_space(16.0);

                // 6. TYPOGRAPHY (exact 5 buttons matching AppearanceTab.tsx!)
                section_label(ui, &pal, "Typography");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (fid, flbl) in [("inter", "Inter"), ("segoe", "Segoe"), ("mono", "Mono"), ("humanist", "Humanist"), ("editorial", "Editorial")] {
                        let active = self.theme.font_id == fid;
                        if chip_button(ui, &pal, flbl, active).clicked() && !active {
                            self.theme.font_id = fid.to_string();
                            changed = true;
                        }
                    }
                });

                ui.add_space(16.0);

                // 7. CONNECT ORB (left) & LIST DENSITY (right) — exact full-width split!
                let (od_row, _) = ui.allocate_exact_size(Vec2::new(avail_w, 52.0), Sense::hover());
                let l_od = Rect::from_min_max(od_row.min, Pos2::new(od_row.center().x, od_row.bottom()));
                let r_od = Rect::from_min_max(Pos2::new(od_row.center().x, od_row.top()), od_row.max);
                let mut l_od_ui = ui.new_child(egui::UiBuilder::new().max_rect(l_od));
                section_label(&mut l_od_ui, &pal, "Connect Orb");
                egui::Frame::new()
                    .fill(pal.surface_glass)
                    .stroke(Stroke::new(1.0_f32, pal.border_hairline))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(2))
                    .show(&mut l_od_ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (id, lbl) in [("frosted", "Frosted"), ("minimal", "Minimal"), ("matte", "Matte")] {
                                let active = self.theme.orb_style == id;
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(62.0, 24.0), Sense::click());
                                if active {
                                    ui.painter().rect_filled(r, CornerRadius::same(6), pal.surface_active);
                                }
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, lbl, FontId::new(11.0, FontFamily::Proportional), if active { pal.text_primary } else { pal.text_muted });
                                if resp.clicked() && self.theme.orb_style != id {
                                    self.theme.orb_style = id.to_string();
                                    changed = true;
                                }
                            }
                        });
                    });

                let mut r_od_ui = ui.new_child(egui::UiBuilder::new().max_rect(r_od).layout(Layout::top_down(Align::Max)));
                section_label(&mut r_od_ui, &pal, "List Density");
                let pill_rect = Rect::from_min_max(
                    Pos2::new(r_od.right() - 134.0, r_od.top() + 18.0),
                    Pos2::new(r_od.right(), r_od.top() + 46.0),
                );
                r_od_ui.painter().rect(pill_rect, CornerRadius::same(8), pal.surface_glass, Stroke::new(1.0_f32, pal.border_hairline), StrokeKind::Inside);
                let inner_p = pill_rect.shrink(2.0);
                let bw = inner_p.width() * 0.5;
                for (bi, (id, lbl)) in [("airy", "Airy"), ("compact", "Compact")].iter().enumerate() {
                    let active = self.theme.row_density == *id;
                    let br = Rect::from_min_max(Pos2::new(inner_p.left() + bi as f32 * bw, inner_p.top()), Pos2::new(inner_p.left() + (bi + 1) as f32 * bw, inner_p.bottom()));
                    let resp = r_od_ui.interact(br, Id::new(("density_seg", *id)), Sense::click());
                    if resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if active {
                        r_od_ui.painter().rect_filled(br, CornerRadius::same(6), pal.surface_active);
                    }
                    r_od_ui.painter().text(br.center(), Align2::CENTER_CENTER, *lbl, FontId::new(11.0, FontFamily::Proportional), if active { pal.text_primary } else { pal.text_muted });
                    if resp.clicked() && !active {
                        self.theme.row_density = (*id).to_string();
                        changed = true;
                    }
                }

                ui.add_space(16.0);

                // 8. CUSTOM PRESETS & SHARE (matching reference screenshot!)
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("CUSTOM PRESETS & SHARE").size(10.0).color(pal.text_dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if text_action(ui, &pal, "Copy Code", true, false).clicked() {
                            if let Ok(json) = serde_json::to_string(&self.theme) {
                                ui.ctx().copy_text(format!("AETHER1:{json}"));
                                self.push_local_notice("Theme code copied");
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let iw = (ui.available_width() - 74.0).max(160.0);
                    ui.add_sized(Vec2::new(iw, 28.0), egui::TextEdit::singleline(&mut self.preset_name_input).hint_text("Preset name...").vertical_align(Align::Center).margin(egui::Margin::symmetric(8, 0)));
                    let _ = chip_button(ui, &pal, "Save", !self.preset_name_input.trim().is_empty());
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let iw = (ui.available_width() - 74.0).max(160.0);
                    ui.add_sized(Vec2::new(iw, 28.0), egui::TextEdit::singleline(&mut self.theme_code_input).hint_text("Paste AETHER1:... code").font(FontId::monospace(10.5)).vertical_align(Align::Center).margin(egui::Margin::symmetric(8, 0)));
                    if chip_button(ui, &pal, "Import", !self.theme_code_input.trim().is_empty()).clicked() {
                        let raw = std::mem::take(&mut self.theme_code_input);
                        if let Some(json) = raw.trim().strip_prefix("AETHER1:") {
                            if let Ok(mut parsed) = serde_json::from_str::<NativeThemeConfig>(json) {
                                parsed.sanitize();
                                self.theme = parsed;
                                apply_egui_visuals(ctx, self.theme.palette());
                                changed = true;
                                self.push_local_notice("Theme code imported");
                            }
                        }
                    }
                });

                ui.add_space(12.0);
                if crate::hud_overlay::draw_hud_settings_card(ui, &mut self.theme.hud, accent) {
                    changed = true;
                }

                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if text_action(ui, &pal, "↺ Reset Defaults", true, false).clicked() {
                        let favs = self.theme.favorites.clone();
                        self.theme = NativeThemeConfig {
                            favorites: favs,
                            ..Default::default()
                        };
                        apply_egui_visuals(ctx, self.theme.palette());
                        changed = true;
                    }
                });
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
        let accent = self.theme.accent_color(&pal);
        let dt = self.last_dt;
        let mut save_cfg = false;

        egui::ScrollArea::vertical()
            .id_salt("settings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width((ui.available_width() - 12.0).max(200.0));
                // 1. TUN Mode row — hairline sits BELOW optional amber elevation line!
                let tun_pos = *self.toggle_anims.get("tun").unwrap_or(&(if snap.tun_enabled { 1.0 } else { 0.0 }));
                let mut next_tun_pos = tun_pos;
                let tun_h = if !snap.is_elevated { 70.0 } else { 54.0 };
                let (tr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), tun_h), Sense::hover());
                let mut trui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(tr.right() - 40.0, tr.top() + 10.0), Pos2::new(tr.right() - 2.0, tr.top() + 42.0))).layout(Layout::right_to_left(Align::Center)));
                if toggle_pill_anim(&mut trui, &pal, accent, snap.tun_enabled, &mut next_tun_pos, dt).clicked() {
                    self.engine.toggle_tun();
                }
                self.toggle_anims.insert("tun", next_tun_pos);
                let elev_clicked = if !snap.is_elevated {
                    let er = Rect::from_min_max(Pos2::new(tr.left() + 2.0, tr.top() + 44.0), Pos2::new(tr.left() + 230.0, tr.top() + 64.0));
                    let eresp = ui.interact(er, Id::new("tun_elevate_link"), Sense::click());
                    if eresp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().text(Pos2::new(er.left(), er.center().y), Align2::LEFT_CENTER, "Requires Admin · Restart Elevated", FontId::new(11.0, FontFamily::Proportional), if eresp.hovered() { Color32::from_rgb(0xE2, 0xC9, 0x9A) } else { Color32::from_rgb(0xB8, 0x9B, 0x6A) });
                    eresp.clicked()
                } else {
                    false
                };
                let tp = ui.painter();
                tp.line_segment([Pos2::new(tr.left(), tr.bottom() - 0.5), Pos2::new(tr.right(), tr.bottom() - 0.5)], Stroke::new(0.5_f32, pal.border_hairline));
                tp.text(Pos2::new(tr.left() + 2.0, tr.top() + 18.0), Align2::LEFT_CENTER, "TUN Mode", FontId::new(12.5, FontFamily::Proportional), pal.text_primary);
                tp.text(Pos2::new(tr.left() + 2.0, tr.top() + 34.0), Align2::LEFT_CENTER, "Virtual network interface for full-system routing", FontId::new(10.5, FontFamily::Proportional), pal.text_muted);
                if elev_clicked && elevation::relaunch_as_admin().is_ok() {
                    self.quitting = true;
                    self.shutdown_once();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }

                // 2. System Proxy row
                let sys_pos = *self.toggle_anims.get("sys").unwrap_or(&(if snap.sysproxy_enabled { 1.0 } else { 0.0 }));
                let mut next_sys_pos = sys_pos;
                setting_row(
                    ui,
                    &pal,
                    "System Proxy",
                    "Native Windows HTTP/SOCKS system proxy",
                    |ui| {
                        if toggle_pill_anim(ui, &pal, accent, snap.sysproxy_enabled, &mut next_sys_pos, dt).clicked() {
                            self.engine.toggle_sysproxy();
                        }
                    },
                );
                self.toggle_anims.insert("sys", next_sys_pos);

                // 3. Kill Switch
                let ks_pos = *self.toggle_anims.get("ks").unwrap_or(&(if snap.kill_switch { 1.0 } else { 0.0 }));
                let mut next_ks_pos = ks_pos;
                setting_row(
                    ui,
                    &pal,
                    "Kill Switch",
                    "Block non-tunnel egress if connection drops",
                    |ui| {
                        if toggle_pill_anim(ui, &pal, accent, snap.kill_switch, &mut next_ks_pos, dt).clicked() {
                            self.engine.toggle_kill_switch();
                        }
                    },
                );
                self.toggle_anims.insert("ks", next_ks_pos);

                // 4. Allow LAN
                let lan_pos = *self.toggle_anims.get("lan").unwrap_or(&(if snap.allow_lan { 1.0 } else { 0.0 }));
                let mut next_lan_pos = lan_pos;
                setting_row(
                    ui,
                    &pal,
                    "Allow LAN",
                    "Share mixed inbound listener on the local network",
                    |ui| {
                        if toggle_pill_anim(ui, &pal, accent, snap.allow_lan, &mut next_lan_pos, dt).clicked() {
                            self.engine.toggle_allow_lan();
                        }
                    },
                );
                self.toggle_anims.insert("lan", next_lan_pos);

                // 5. Cloudflare WARP
                setting_row(
                    ui,
                    &pal,
                    "Cloudflare WARP",
                    if snap.warp_registered {
                        if snap.warp_enabled { "Encrypted WireGuard egress active" } else { "Endpoint registered" }
                    } else {
                        "Register an encrypted WireGuard egress endpoint"
                    },
                    |ui| {
                        if snap.warp_registered {
                            let label = if snap.warp_enabled { "Active" } else { "Ready" };
                            ui.label(egui::RichText::new(label).font(FontId::monospace(10.5)).color(if snap.warp_enabled { pal.status_low } else { pal.text_muted }));
                        } else if text_action(ui, &pal, "Register", true, false).clicked() {
                            self.engine.register_warp();
                        }
                    },
                );

                // 6. Auto-Connect
                let ac_pos = *self.toggle_anims.get("ac").unwrap_or(&(if snap.auto_connect { 1.0 } else { 0.0 }));
                let mut next_ac_pos = ac_pos;
                setting_row(
                    ui,
                    &pal,
                    "Auto-Connect",
                    "Connect to the last active profile on launch",
                    |ui| {
                        if toggle_pill_anim(ui, &pal, accent, snap.auto_connect, &mut next_ac_pos, dt).clicked() {
                            self.engine.toggle_auto_connect();
                        }
                    },
                );
                self.toggle_anims.insert("ac", next_ac_pos);

                // 7. Language (EN / RU pill matching SettingsTab.tsx!)
                setting_row(
                    ui,
                    &pal,
                    "Язык",
                    "Interface language / Язык интерфейса",
                    |ui| {
                        egui::Frame::new()
                            .fill(pal.surface_glass)
                            .stroke(Stroke::new(1.0_f32, pal.border_hairline))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(egui::Margin::same(2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for code in ["ru", "en"] {
                                        let active = self.theme.locale == code;
                                        let (r, resp) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
                                        if active {
                                            ui.painter().rect_filled(r, CornerRadius::same(5), pal.surface_active);
                                        }
                                        ui.painter().text(
                                            r.center(),
                                            Align2::CENTER_CENTER,
                                            code.to_uppercase(),
                                            FontId::new(10.5, FontFamily::Proportional),
                                            if active { pal.text_primary } else { pal.text_muted },
                                        );
                                        if resp.clicked() && self.theme.locale != code {
                                            self.theme.locale = code.to_string();
                                            save_cfg = true;
                                        }
                                    }
                                });
                            });
                    },
                );

                // 7b. Масштаб интерфейса (compact row with chips + hairline slider)
                let is_ru_s = self.theme.locale == "ru";
                let (sr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 80.0), Sense::hover());
                let sp = ui.painter();
                sp.line_segment(
                    [Pos2::new(sr.left(), sr.bottom() - 0.5), Pos2::new(sr.right(), sr.bottom() - 0.5)],
                    Stroke::new(0.5_f32, pal.border_hairline),
                );
                sp.text(
                    Pos2::new(sr.left() + 2.0, sr.top() + 20.0),
                    Align2::LEFT_CENTER,
                    if is_ru_s { "Масштаб интерфейса" } else { "UI Scale" },
                    FontId::new(12.5, FontFamily::Proportional),
                    pal.text_primary,
                );
                sp.text(
                    Pos2::new(sr.left() + 2.0, sr.top() + 36.0),
                    Align2::LEFT_CENTER,
                    if is_ru_s { "Ctrl+± · Ctrl+0 сброс" } else { "Ctrl+± · Ctrl+0 reset" },
                    FontId::new(10.5, FontFamily::Proportional),
                    pal.text_muted,
                );
                let chips_rect = Rect::from_min_max(
                    Pos2::new(sr.center().x - 36.0, sr.top() + 8.0),
                    Pos2::new(sr.right() - 2.0, sr.top() + 38.0),
                );
                let mut cui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(chips_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                save_cfg |= draw_ui_scale_chips_rtl(&mut cui, &pal, &mut self.theme.ui_scale);
                let slider_rect = Rect::from_min_max(
                    Pos2::new(sr.left() + 2.0, sr.top() + 48.0),
                    Pos2::new(sr.right() - 2.0, sr.top() + 74.0),
                );
                let mut slui = ui.new_child(egui::UiBuilder::new().max_rect(slider_rect));
                let s_readout = format!("{:.0}%", self.theme.ui_scale * 100.0);
                save_cfg |= labeled_slider_stepped(
                    &mut slui,
                    &pal,
                    if is_ru_s { "Ползунок" } else { "Zoom" },
                    "settings_ui_scale",
                    &mut self.theme.ui_scale,
                    0.85..=1.5,
                    0.05,
                    s_readout,
                );

                // 8. Auto-Failover (backed by core-prefs.json & live health monitor)
                let af_on = snap.auto_failover;
                let af_pos = *self.toggle_anims.get("af").unwrap_or(&(if af_on { 1.0 } else { 0.0 }));
                let mut next_af_pos = af_pos;
                setting_row(
                    ui,
                    &pal,
                    "Автопереключение",
                    "Automatically switch to the next fastest node if current drops",
                    |ui| {
                        if toggle_pill_anim(ui, &pal, accent, af_on, &mut next_af_pos, dt).clicked() {
                            self.engine.toggle_auto_failover();
                        }
                    },
                );
                self.toggle_anims.insert("af", next_af_pos);

                // 9. Resume Reconnect
                let rr_on = self.theme.resume_reconnect;
                let rr_pos = *self.toggle_anims.get("rr").unwrap_or(&(if rr_on { 1.0 } else { 0.0 }));
                let mut next_rr_pos = rr_pos;
                setting_row(
                    ui,
                    &pal,
                    "Восстановление после сна",
                    "Refresh VPN tunnel cleanly after Windows sleep or hibernation",
                    |ui| {
                        if toggle_pill_anim(ui, &pal, accent, rr_on, &mut next_rr_pos, dt).clicked() {
                            self.theme.resume_reconnect = !self.theme.resume_reconnect;
                            save_cfg = true;
                        }
                    },
                );
                self.toggle_anims.insert("rr", next_rr_pos);

                // 10. Clipboard Watcher
                let cb_on = self.theme.clipboard_watcher;
                let cb_pos = *self.toggle_anims.get("cb").unwrap_or(&(if cb_on { 1.0 } else { 0.0 }));
                let mut next_cb_pos = cb_pos;
                setting_row(
                    ui,
                    &pal,
                    "Автоимпорт из буфера обмена",
                    "Offer to import copied links when focused",
                    |ui| {
                        if toggle_pill_anim(ui, &pal, accent, cb_on, &mut next_cb_pos, dt).clicked() {
                            self.theme.clipboard_watcher = !self.theme.clipboard_watcher;
                            save_cfg = true;
                        }
                    },
                );
                self.toggle_anims.insert("cb", next_cb_pos);

                // 11. Diagnostics row (real IP/country/DNS/IPv6 leak check + 5 MB speedtest!)
                let diag_sub = snap
                    .diag_summary
                    .clone()
                    .unwrap_or_else(|| "Compare direct vs tunnel IP, country, leak check & speedtest".to_string());
                setting_row(
                    ui,
                    &pal,
                    "Диагностика",
                    &diag_sub,
                    |ui| {
                        if snap.diag_running {
                            ui.label(egui::RichText::new("Проверка...").size(11.0).color(accent));
                        } else {
                            if text_action(ui, &pal, "Тест скорости", true, false).clicked() {
                                self.engine.run_speedtest();
                            }
                            ui.add_space(12.0);
                            if text_action(ui, &pal, "Check IP", true, false).clicked() {
                                self.engine.run_ip_diagnostics();
                            }
                        }
                    },
                );
                if snap.diag_dns_leak || snap.diag_ipv6_leak {
                    let mut flags = Vec::new();
                    if snap.diag_dns_leak {
                        flags.push("IP/DNS leak warning");
                    }
                    if snap.diag_ipv6_leak {
                        flags.push("IPv6 leak warning");
                    }
                    ui.label(egui::RichText::new(flags.join(" · ")).size(10.5).color(pal.status_mid));
                }

                // 12. Global Hotkeys row
                setting_row(
                    ui,
                    &pal,
                    "Горячие клавиши",
                    "System-wide shortcuts (work even when minimized to tray)",
                    |ui| {
                        ui.label(egui::RichText::new("Ctrl+Alt+V / B / A").font(FontId::monospace(10.0)).color(pal.text_muted));
                    },
                );

                // 13. Updates row (Install vX + Progress + Check + Auto-check toggle!)
                let update_sub = if snap.updating {
                    snap.update_message
                        .clone()
                        .unwrap_or_else(|| format!("Downloading {}%...", snap.update_percent))
                } else {
                    match (&snap.latest_version, snap.update_available) {
                        (Some(ver), true) => format!("github.com/xrofceo/aether · v{} · {ver} available", env!("CARGO_PKG_VERSION")),
                        (Some(ver), false) => format!("github.com/xrofceo/aether · up to date · {ver}"),
                        _ => format!("github.com/xrofceo/aether · v{}", env!("CARGO_PKG_VERSION")),
                    }
                };
                let up_on = self.theme.auto_check_updates;
                let up_pos = *self.toggle_anims.get("up").unwrap_or(&(if up_on { 1.0 } else { 0.0 }));
                let mut next_up_pos = up_pos;
                setting_row(ui, &pal, "Обновления", &update_sub, |ui| {
                    if snap.updating {
                        ui.label(
                            egui::RichText::new(format!("{}%", snap.update_percent))
                                .size(11.0)
                                .color(accent),
                        );
                    } else {
                        if snap.update_available {
                            let label = snap
                                .latest_version
                                .as_deref()
                                .map(|v| format!("Update {v}"))
                                .unwrap_or_else(|| "Install".to_string());
                            if text_action(ui, &pal, &label, true, false).clicked() {
                                self.engine.install_update();
                            }
                            ui.add_space(8.0);
                        }
                        if toggle_pill_anim(ui, &pal, accent, up_on, &mut next_up_pos, dt).clicked() {
                            self.theme.auto_check_updates = !self.theme.auto_check_updates;
                            save_cfg = true;
                        }
                        ui.add_space(10.0);
                        if text_action(ui, &pal, "Check", true, false).clicked() {
                            self.engine.check_updates();
                        }
                    }
                });
                self.toggle_anims.insert("up", next_up_pos);

                // 14. Smart Profiles card (wired to features_ui!)
                ui.add_space(8.0);
                if features_ui::draw_smart_profiles_card(
                    ui,
                    &mut self.smart_profiles,
                    &mut self.smart_draft_exe,
                    &mut self.smart_draft_action,
                ) {
                    save_cfg = true;
                }
                ui.add_space(6.0);

                // 15. Core Maintenance row
                let core_desc = snap
                    .core_error
                    .clone()
                    .unwrap_or_else(|| format!("Aether Core · {}", snap.core_state));
                setting_row(ui, &pal, "Core Maintenance", &core_desc, |ui| {
                    if text_action(ui, &pal, "Restart Core", snap.core_state != "starting", false).clicked() {
                        self.engine.restart_core();
                    }
                });

                // 16. Backups row (full `.aether` file export / import!)
                setting_row(ui, &pal, "Backups", "Export or import full .aether backup (themes, HUD, rules, subs)", |ui| {
                    if text_action(ui, &pal, "Import .aether", true, false).clicked() {
                        if let Some(path) = crate::file_dialog::pick_open_aether_file() {
                            match std::fs::read_to_string(&path) {
                                Ok(raw) => match aether_core::parse_backup(&raw) {
                                    Ok(b) => {
                                        if let Some(tj) = b.theme_json {
                                            if let Ok(mut parsed) = serde_json::from_value::<NativeThemeConfig>(tj) {
                                                parsed.favorites = b.favorites.clone();
                                                self.theme = parsed;
                                                apply_egui_visuals(ctx, self.theme.palette());
                                                self.theme.save();
                                            }
                                        }
                                        if let Some(hj) = b.hud_json {
                                            if let Ok(hud) = serde_json::from_value::<crate::hud_overlay::HudConfig>(hj) {
                                                self.theme.hud = hud;
                                                self.theme.hud.clamp();
                                                self.theme.save();
                                            }
                                        }
                                        if let Some(sj) = b.smart_profiles_json {
                                            if let Ok(sp) = serde_json::from_value::<SmartProfilesStore>(sj) {
                                                self.smart_profiles = sp;
                                                self.smart_profiles.save();
                                            }
                                        }
                                        self.engine.apply_backup_routes_and_groups(b.routes, b.groups);
                                        self.push_local_notice("Backup .aether imported");
                                    }
                                    Err(e) => self.push_local_notice(format!("Invalid backup: {e}")),
                                },
                                Err(e) => self.push_local_notice(format!("Read error: {e}")),
                            }
                        }
                    }
                    ui.add_space(12.0);
                    if text_action(ui, &pal, "Export .aether", true, false).clicked() {
                        if let Some(path) = crate::file_dialog::pick_save_aether_file("aether-backup.aether") {
                            let backup = aether_core::AetherBackup {
                                version: aether_core::BACKUP_FORMAT_VERSION,
                                created_at_unix: std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0),
                                theme_json: serde_json::to_value(&self.theme).ok(),
                                hud_json: serde_json::to_value(&self.theme.hud).ok(),
                                smart_profiles_json: serde_json::to_value(&self.smart_profiles).ok(),
                                favorites: self.theme.favorites.clone(),
                                routes: snap
                                    .routes
                                    .iter()
                                    .map(|r| aether_core::BackupRoute {
                                        name: r.name.clone(),
                                        active: r.active,
                                        default_outbound: r.default_outbound,
                                        direct: r.direct.clone(),
                                        proxy: r.proxy.clone(),
                                        block: r.block.clone(),
                                    })
                                    .collect(),
                                groups: snap
                                    .groups
                                    .iter()
                                    .map(|g| aether_core::BackupGroup {
                                        name: g.name.clone(),
                                        is_subscription: g.is_subscription,
                                        url: None,
                                    })
                                    .collect(),
                            };
                            match aether_core::serialize_backup(&backup)
                                .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()))
                            {
                                Ok(()) => self.push_local_notice("Saved .aether backup"),
                                Err(e) => self.push_local_notice(format!("Export failed: {e}")),
                            }
                        }
                    }
                });
            });

        if save_cfg {
            self.theme.save();
        }
    }

    // -------------------------------------------------------------------------
    // Floating Pro-Pane Telemetry Footer (44px, right pane ONLY, zero border)
    // -------------------------------------------------------------------------

    fn draw_pro_footer(&mut self, ui: &mut egui::Ui, pal: ThemePalette, snap: &EngineSnapshot, foot_rect: Rect) {
        let painter = ui.painter();
        let accent = self.theme.accent_color(&pal);

        let (left_text, left_col, is_update) = if snap.updating {
            let msg = snap
                .update_message
                .clone()
                .unwrap_or_else(|| format!("Updating {}%...", snap.update_percent));
            (truncate_str(&msg, 64), accent, true)
        } else if let Some((msg, _)) = &self.local_notice {
            (truncate_str(msg, 52), pal.text_muted, false)
        } else if let Some(notice) = &snap.notice {
            (truncate_str(notice, 84), pal.text_muted, false)
        } else if snap.update_available {
            let ver = snap.latest_version.as_deref().unwrap_or("new");
            (format!("{ver} available"), accent, true)
        } else if snap.core_state == "failed" {
            ("Core error".to_string(), pal.status_high, false)
        } else if snap.core_state == "starting" {
            ("Starting core...".to_string(), pal.text_muted, false)
        } else {
            (String::new(), pal.text_muted, false)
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
                left_col,
            );
            if n_resp.clicked() {
                if is_update {
                    self.active_tab = ProTab::Settings;
                } else if snap.notice.is_some() {
                    self.engine.clean_notice();
                } else {
                    self.local_notice = None;
                }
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
        let snap_for_qr = self.engine.snapshot();
        self.poll_qr_scan(&snap_for_qr);
        self.poll_apps_load();
        while let Some(cmd) = self.tray.as_ref().and_then(|t| t.poll()) {
            match cmd {
                TrayCommand::ShowHide => {
                    if self.main_hwnd != 0 {
                        self.hidden_to_tray = !is_win32_hwnd_visible(self.main_hwnd);
                        if !self.hidden_to_tray {
                            ctx.send_viewport_cmd(ViewportCommand::Focus);
                        }
                    } else if self.hidden_to_tray {
                        self.hidden_to_tray = false;
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    } else {
                        self.hidden_to_tray = true;
                        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    }
                }
                TrayCommand::ToggleConnect => {
                    self.trigger_pulse();
                    self.engine.toggle_connection();
                }
                TrayCommand::AutoBest => {
                    self.engine.auto_best();
                }
                TrayCommand::Quit => {
                    self.quitting = true;
                    self.shutdown_once();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.quitting && self.tray.is_some() {
                self.hidden_to_tray = true;
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                if self.main_hwnd != 0 {
                    hide_win32_hwnd(self.main_hwnd);
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                }
            } else {
                self.shutdown_once();
            }
        }

        // Keyboard zoom shortcuts: Ctrl+= / Ctrl++ (+10%), Ctrl+- (-10%), Ctrl+0 (100%)
        let scale_action: Option<f32> = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            if !ctrl || i.modifiers.alt {
                return None;
            }
            if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                Some(0.1)
            } else if i.key_pressed(egui::Key::Minus) {
                Some(-0.1)
            } else if i.key_pressed(egui::Key::Num0) {
                Some(0.0)
            } else {
                None
            }
        });
        if let Some(delta) = scale_action {
            let next = if delta == 0.0 {
                1.0
            } else {
                (((self.theme.ui_scale + delta) * 100.0).round() / 100.0).clamp(0.85, 1.5)
            };
            if (next - self.theme.ui_scale).abs() > 0.001 {
                self.theme.ui_scale = next;
                self.theme.save();
            }
            self.push_local_notice(format!("Масштаб: {:.0}%", next * 100.0));
        }

        // Apply UI zoom crisply whenever it changes, and rescale OS window once zoom settles
        let target_scale = self.theme.ui_scale.clamp(0.85, 1.5);
        if (target_scale - self.last_applied_ui_scale).abs() > 0.001 {
            ctx.set_zoom_factor(target_scale);
            self.last_applied_ui_scale = target_scale;
            self.pending_scale_resize = true;
            ctx.request_repaint();
        } else if self.pending_scale_resize
            && (ctx.zoom_factor() - self.last_applied_ui_scale).abs() <= 0.001
        {
            self.pending_scale_resize = false;
            let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if !is_maximized && !self.mini_mode {
                let base_w = if self.pro_expanded {
                    EXPANDED_WIDTH
                } else {
                    COMPACT_WIDTH
                };
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(
                    COMPACT_WIDTH,
                    WINDOW_HEIGHT,
                )));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                    base_w,
                    WINDOW_HEIGHT,
                )));
            }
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
        if self.theme.clipboard_watcher {
            self.clipboard_toast.poll_on_focus(ctx);
        }

        // Ultra-minimal floating Mini Pill mode (300x56)
        if self.mini_mode {
            let accent = self.theme.accent_color(&pal);
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.bg_canvas))
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    let drag = ui.interact(r, Id::new("mini_drag"), Sense::drag());
                    if drag.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    let p = ui.painter();
                    let connected = snap.connection_state == "connected";
                    let dot = if connected { pal.status_low } else { pal.status_idle };
                    let conn_rect = Rect::from_min_max(Pos2::new(r.left() + 10.0, r.top() + 10.0), Pos2::new(r.left() + 42.0, r.bottom() - 10.0));
                    let conn_resp = ui.interact(conn_rect, Id::new("mini_toggle"), Sense::click());
                    if conn_resp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
                    p.circle_filled(conn_rect.center(), 5.0, dot);
                    if conn_resp.clicked() {
                        self.trigger_pulse();
                        self.engine.toggle_connection();
                    }
                    let name = if snap.active_profile_name.is_empty() { "No server" } else { snap.active_profile_name.as_str() };
                    p.text(Pos2::new(r.left() + 48.0, r.center().y), Align2::LEFT_CENTER, truncate_str(name, 20), FontId::new(12.0, FontFamily::Proportional), pal.text_primary);
                    let exp_rect = Rect::from_center_size(Pos2::new(r.right() - 24.0, r.center().y), Vec2::new(28.0, 28.0));
                    let exp_resp = ui.interact(exp_rect, Id::new("mini_expand"), Sense::click());
                    if exp_resp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
                    p.text(exp_rect.center(), Align2::CENTER_CENTER, "↗", FontId::new(13.0, FontFamily::Proportional), if exp_resp.hovered() { accent } else { pal.text_muted });
                    if exp_resp.clicked() {
                        self.set_mini_mode(ctx, false);
                    }
                    p.rect_stroke(r.shrink(0.5), CornerRadius::ZERO, Stroke::new(1.0_f32, pal.border_hairline), StrokeKind::Inside);
                });
            self.schedule_adaptive_repaint(ctx, &snap);
            return;
        }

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

        if self.theme.clipboard_watcher {
            let bottom_off = if self.pro_expanded { 52.0 } else { 70.0 };
            if let ClipboardToastAction::Import(link) = self.clipboard_toast.draw_toast(ctx, bottom_off) {
                self.engine.import_uri(link);
                self.push_local_notice("Imported from clipboard");
            }
        }

        // Item 2: Smart Profiles foreground watcher (throttled every 2.5s)
        if self.smart_profiles.enabled
            && !self.smart_profiles.rules.is_empty()
            && self.last_fg_poll_at.elapsed() >= Duration::from_secs(2)
        {
            self.last_fg_poll_at = Instant::now();
            if let Some(fg) = aether_core::foreground_process_name() {
                if let Some(rule) = self.smart_profiles.match_exe(&fg) {
                    if self.active_smart_exe.as_deref() != Some(rule.exe.as_str()) {
                        if self.active_smart_exe.is_none() {
                            self.pre_smart_action = Some(snap.connection_state.clone());
                        }
                        self.active_smart_exe = Some(rule.exe.clone());
                        self.engine.apply_smart_action(&rule.action, &rule.exe);
                    }
                } else if self.active_smart_exe.take().is_some() {
                    if self.pre_smart_action.take().as_deref() == Some("connected")
                        && snap.connection_state != "connected"
                    {
                        self.engine.apply_smart_action("connect", "smart-restore");
                    }
                }
            }
        }

        // Item 6: Live tray tooltip (~1 Hz, only when changed)
        if self.last_tray_tooltip_at.elapsed() >= Duration::from_secs(1) {
            self.last_tray_tooltip_at = Instant::now();
            let tip = if snap.connection_state == "connected" {
                let node = if snap.active_profile_name.trim().is_empty() {
                    "Connected"
                } else {
                    snap.active_profile_name.trim()
                };
                let ping = snap
                    .active_latency_ms
                    .map(|ms| format!(" · {ms} ms"))
                    .unwrap_or_default();
                let spd = format!(" · ↓{}", crate::hud_overlay::format_speed(snap.down_bps));
                format!("Aether · {node}{ping}{spd}")
            } else if snap.connection_state == "connecting" {
                "Aether · Connecting...".to_string()
            } else {
                "Aether · Disconnected".to_string()
            };
            if tip != self.last_tray_tooltip {
                if let Some(t) = self.tray.as_ref() {
                    t.set_tooltip(&tip);
                }
                self.last_tray_tooltip = tip;
            }
        }

        // Item 8: Customizable Mini-HUD floating overlay
        if self.theme.hud.enabled {
            let mode_lbl = if snap.tun_enabled {
                "TUN"
            } else if snap.sysproxy_enabled {
                "SYS"
            } else {
                "DIRECT"
            };
            let hud_data = crate::hud_overlay::HudData {
                connected: snap.connection_state == "connected",
                node_name: if snap.active_profile_name.trim().is_empty() {
                    "Standby"
                } else {
                    &snap.active_profile_name
                },
                latency_ms: snap.active_latency_ms,
                down_bps: snap.down_bps,
                up_bps: snap.up_bps,
                uptime_secs: snap.uptime_secs,
                mode_label: mode_lbl,
                accent: self.theme.accent_color(&pal),
            };
            crate::hud_overlay::draw_hud_viewport(ctx, &mut self.theme.hud, &hud_data);
        }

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

fn make_specular_ring_texture(
    ctx: &egui::Context,
    name: &str,
    size: usize,
) -> egui::TextureHandle {
    let mut pixels = vec![Color32::TRANSPARENT; size * size];
    let inv = 1.0 / (size as f32);
    let r_mid = 0.484_f32;
    let half_w = 0.0056_f32;
    let aa = 0.0046_f32;
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) * inv - 0.5;
            let v = (y as f32 + 0.5) * inv - 0.5;
            let dist = (u * u + v * v).sqrt();
            let edge = (dist - r_mid).abs();
            if edge > half_w + aa {
                continue;
            }
            let ring_mask = ((half_w + aa - edge) / aa).clamp(0.0, 1.0);
            // Smooth 172deg top-lit specular gradient matching CSS linear-gradient
            let yn = (v / r_mid).clamp(-1.0, 1.0);
            let top_lit = ((-yn) * 0.5 + 0.5).powf(2.2);
            let bot_bounce = (yn.max(0.0)).powf(3.0) * 0.34;
            let grad = (0.12 + top_lit * 0.82 + bot_bounce).clamp(0.10, 1.0);
            let a = (ring_mask * grad * 255.0).round() as u8;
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

fn underlined_action(ui: &mut egui::Ui, pal: &ThemePalette, label: &str, primary: bool) -> egui::Response {
    let font = FontId::new(12.0, FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), pal.text_primary);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let col = if primary || resp.hovered() { pal.text_primary } else { pal.text_secondary };
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, label, font, col);
    let line_col = if primary { pal.border_rim_bright } else { pal.border_rim };
    ui.painter().line_segment([Pos2::new(r.left(), r.bottom() - 2.0), Pos2::new(r.right(), r.bottom() - 2.0)], Stroke::new(1.0_f32, line_col));
    resp
}

fn draw_specular_ring(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    stroke_w: f32,
    bright: bool,
    is_light: bool,
) {
    let segs = 160;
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

fn toggle_pill_anim(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    accent: Color32,
    on: bool,
    pos: &mut f32,
    dt: f32,
) -> egui::Response {
    // Exact SettingsTab.tsx HairlineToggle with spring-damped sliding thumb!
    let target = if on { 1.0 } else { 0.0 };
    *pos += (target - *pos) * (1.0 - (-dt * 18.0).exp());
    let t = (*pos).clamp(0.0, 1.0);

    let (r, resp) = ui.allocate_exact_size(Vec2::new(32.0, 18.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let bg = lerp_color(pal.surface_glass, pal.surface_active, t);
    let border = if t > 0.4 || resp.hovered() {
        lerp_color(pal.border_rim, pal.border_rim_bright, t.max(if resp.hovered() { 0.8 } else { 0.0 }))
    } else {
        pal.border_rim
    };
    painter.rect(r, CornerRadius::same(9), bg, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let knob_x = r.left() + 8.5 + (r.width() - 17.0) * t;
    let knob_col = lerp_color(pal.text_muted, accent, t);
    painter.circle_filled(Pos2::new(knob_x, r.center().y), 5.5, knob_col);
    resp
}

fn ease_velvet(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let u = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * u).round() as u8;
    Color32::from_rgba_unmultiplied(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()), ch(a.a(), b.a()))
}

#[allow(dead_code)]
fn toggle_pill(ui: &mut egui::Ui, pal: &ThemePalette, on: bool) -> egui::Response {
    let mut p = if on { 1.0 } else { 0.0 };
    toggle_pill_anim(ui, pal, pal.text_primary, on, &mut p, 0.016)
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
    labeled_slider_stepped(ui, pal, label, label, val, range, 0.0, readout)
}

fn labeled_slider_stepped(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    label: &str,
    id_salt: &str,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    readout: String,
) -> bool {
    let mut changed = false;
    let total_w = ui.available_width();
    let (row, _) = ui.allocate_exact_size(Vec2::new(total_w, 24.0), Sense::hover());
    let p = ui.painter();
    p.text(Pos2::new(row.left(), row.center().y), Align2::LEFT_CENTER, label, FontId::new(11.5, FontFamily::Proportional), pal.text_secondary);
    p.text(Pos2::new(row.right(), row.center().y), Align2::RIGHT_CENTER, readout, FontId::monospace(10.5), pal.text_muted);

    let track_rect = Rect::from_min_max(Pos2::new(row.left() + 114.0, row.top()), Pos2::new(row.right() - 48.0, row.bottom()));
    let resp = ui.interact(track_rect, Id::new(("hairline_slider", id_salt)), Sense::click_and_drag());
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(0.0001);
    if (resp.dragged() || resp.clicked()) && track_rect.width() > 1.0 {
        if let Some(pos) = resp.interact_pointer_pos() {
            let norm = ((pos.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
            let mut next = min + norm * span;
            if step > 0.0 {
                next = ((next / step).round() * step).clamp(min, max);
                next = (next * 100.0).round() / 100.0;
            }
            if (next - *val).abs() > 0.0005 {
                *val = next;
                changed = true;
            }
        }
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let norm = ((*val - min) / span).clamp(0.0, 1.0);
    let cy = track_rect.center().y;
    let tx = track_rect.left() + track_rect.width() * norm;
    p.line_segment([Pos2::new(track_rect.left(), cy), Pos2::new(track_rect.right(), cy)], Stroke::new(1.5_f32, pal.border_rim));
    p.line_segment([Pos2::new(track_rect.left(), cy), Pos2::new(tx, cy)], Stroke::new(1.5_f32, with_alpha(pal.text_primary, 130)));
    p.circle_filled(Pos2::new(tx, cy), if resp.hovered() || resp.dragged() { 5.2 } else { 4.2 }, pal.text_primary);
    ui.add_space(4.0);
    changed
}

const UI_SCALE_PRESETS: [f32; 5] = [0.85, 1.0, 1.15, 1.30, 1.50];

fn draw_ui_scale_chips(ui: &mut egui::Ui, pal: &ThemePalette, ui_scale: &mut f32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for preset in UI_SCALE_PRESETS {
            let active = (*ui_scale - preset).abs() < 0.01;
            let lbl = format!("{:.0}%", preset * 100.0);
            if chip_button(ui, pal, &lbl, active).clicked() && !active {
                *ui_scale = preset;
                changed = true;
            }
        }
    });
    changed
}

fn draw_ui_scale_chips_rtl(ui: &mut egui::Ui, pal: &ThemePalette, ui_scale: &mut f32) -> bool {
    let mut changed = false;
    ui.spacing_mut().item_spacing.x = 4.0;
    for preset in UI_SCALE_PRESETS.iter().rev().copied() {
        let active = (*ui_scale - preset).abs() < 0.01;
        let lbl = format!("{:.0}%", preset * 100.0);
        if chip_button(ui, pal, &lbl, active).clicked() && !active {
            *ui_scale = preset;
            changed = true;
        }
    }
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

fn draw_qr_scan_action(ui: &mut egui::Ui, pal: &ThemePalette, scanning: bool) -> bool {
    let label = if scanning {
        "Сканирование..."
    } else {
        "Сканировать QR с экрана"
    };
    let (qr, qresp) = ui.allocate_exact_size(Vec2::new(188.0, 22.0), Sense::click());
    if qresp.hovered() && !scanning {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let qcol = if scanning {
        pal.text_muted
    } else if qresp.hovered() {
        pal.text_primary
    } else {
        Color32::from_rgb(0x8A, 0x92, 0x9E)
    };
    let sc = Rect::from_center_size(Pos2::new(qr.left() + 6.0, qr.center().y), Vec2::splat(11.0));
    let sp = ui.painter();
    let st = Stroke::new(1.1_f32, qcol);
    sp.line_segment([sc.left_top(), Pos2::new(sc.left() + 3.0, sc.top())], st);
    sp.line_segment([sc.left_top(), Pos2::new(sc.left(), sc.top() + 3.0)], st);
    sp.line_segment([sc.right_top(), Pos2::new(sc.right() - 3.0, sc.top())], st);
    sp.line_segment([sc.right_top(), Pos2::new(sc.right(), sc.top() + 3.0)], st);
    sp.line_segment([sc.left_bottom(), Pos2::new(sc.left() + 3.0, sc.bottom())], st);
    sp.line_segment([sc.left_bottom(), Pos2::new(sc.left(), sc.bottom() - 3.0)], st);
    sp.line_segment([sc.right_bottom(), Pos2::new(sc.right() - 3.0, sc.bottom())], st);
    sp.line_segment([sc.right_bottom(), Pos2::new(sc.right(), sc.bottom() - 3.0)], st);
    sp.line_segment([Pos2::new(sc.left() + 2.0, sc.center().y), Pos2::new(sc.right() - 2.0, sc.center().y)], st);
    sp.text(
        Pos2::new(qr.left() + 18.0, qr.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(11.5, FontFamily::Proportional),
        qcol,
    );
    !scanning && qresp.clicked()
}

fn is_ip_or_cidr(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    if let Some((addr, mask)) = s.split_once('/') {
        return !addr.is_empty()
            && addr.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')
            && !mask.is_empty()
            && mask.len() <= 3
            && mask.chars().all(|c| c.is_ascii_digit());
    }
    s.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')
}

fn smart_rule_token(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();

    // Known rule prefixes (normalize process aliases)
    for (prefix, canonical) in [
        ("processname:", "processName:"),
        ("process_name:", "processName:"),
        ("process:", "processName:"),
        ("exe:", "processName:"),
        ("processpath:", "processPath:"),
        ("process_path:", "processPath:"),
        ("suffix:", "suffix:"),
        ("domain:", "domain:"),
        ("keyword:", "keyword:"),
        ("regex:", "regex:"),
        ("ruleset:", "ruleset:"),
    ] {
        if lower.starts_with(prefix) {
            let val = trimmed[prefix.len()..].trim();
            if val.is_empty() {
                return None;
            }
            return Some(format!("{canonical}{val}"));
        }
    }

    // Executable name (case-insensitive)
    if lower.ends_with(".exe") {
        return Some(format!("processName:{trimmed}"));
    }

    // TLD zone starting with '.' (e.g. .ru, .рф)
    if let Some(after_dot) = trimmed.strip_prefix('.') {
        let clean = after_dot.trim();
        if clean.is_empty() {
            return None;
        }
        return Some(format!("suffix:{clean}"));
    }

    // IPv4 / IPv6 / CIDR kept verbatim
    if is_ip_or_cidr(trimmed) {
        return Some(trimmed.to_string());
    }

    // Strip http:// or https:// and trailing /path if a full URL was pasted
    let without_scheme = if lower.starts_with("https://") {
        &trimmed[8..]
    } else if lower.starts_with("http://") {
        &trimmed[7..]
    } else {
        trimmed
    };
    let host = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if host.is_empty() {
        return None;
    }
    if is_ip_or_cidr(host) {
        return Some(host.to_string());
    }
    if let Some(after_dot) = host.strip_prefix('.') {
        let clean = after_dot.trim();
        if clean.is_empty() {
            return None;
        }
        return Some(format!("suffix:{clean}"));
    }
    Some(format!("suffix:{host}"))
}

fn describe_rule_token(token: &str, is_ru: bool) -> (&'static str, String) {
    let t = token.trim();
    let tl = t.to_ascii_lowercase();

    for prefix in ["processname:", "process_name:", "process:", "exe:"] {
        if tl.starts_with(prefix) {
            return (
                if is_ru { "Приложение" } else { "App" },
                t[prefix.len()..].trim().to_string(),
            );
        }
    }
    for prefix in ["processpath:", "process_path:"] {
        if tl.starts_with(prefix) {
            return (
                if is_ru { "Путь" } else { "Path" },
                t[prefix.len()..].trim().to_string(),
            );
        }
    }
    if tl.starts_with("ruleset:") {
        return (
            if is_ru { "Список" } else { "List" },
            t["ruleset:".len()..].trim().to_string(),
        );
    }
    if tl.starts_with("keyword:") {
        return (
            if is_ru { "Слово" } else { "Keyword" },
            t["keyword:".len()..].trim().to_string(),
        );
    }
    if tl.starts_with("regex:") {
        return ("Regex", t["regex:".len()..].trim().to_string());
    }
    if tl.starts_with("domain:") {
        return (
            if is_ru { "Домен" } else { "Domain" },
            t["domain:".len()..].trim().to_string(),
        );
    }
    if tl.starts_with("suffix:") {
        let val = t["suffix:".len()..].trim().trim_start_matches('.');
        if !val.is_empty() && !val.contains('.') {
            return (if is_ru { "Зона" } else { "TLD" }, format!(".{val}"));
        }
        return (if is_ru { "Домен" } else { "Domain" }, val.to_string());
    }
    if t.contains('/') || is_ip_or_cidr(t) {
        return (if is_ru { "IP / сеть" } else { "IP / CIDR" }, t.to_string());
    }
    (if is_ru { "Правило" } else { "Rule" }, t.to_string())
}

fn is_process_rule_line(line: &str) -> bool {
    let t = line.trim().to_ascii_lowercase();
    t.starts_with("processname:")
        || t.starts_with("process_name:")
        || t.starts_with("process:")
        || t.starts_with("exe:")
        || t.starts_with("processpath:")
        || t.starts_with("process_path:")
}

fn strip_process_rules(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !is_process_rule_line(l))
        .collect::<Vec<_>>()
        .join("\n")
}

fn normalize_rule_key(s: &str) -> String {
    let t = s.trim().to_ascii_lowercase();
    if let Some(rest) = t
        .strip_prefix("processname:")
        .or_else(|| t.strip_prefix("process_name:"))
        .or_else(|| t.strip_prefix("process:"))
        .or_else(|| t.strip_prefix("exe:"))
    {
        format!("processname:{}", rest.trim())
    } else if let Some(rest) = t
        .strip_prefix("processpath:")
        .or_else(|| t.strip_prefix("process_path:"))
    {
        format!("processpath:{}", rest.trim())
    } else {
        t
    }
}

fn strip_rule_line(bucket_text: &str, rule_token: &str) -> String {
    let target = normalize_rule_key(rule_token);
    bucket_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && normalize_rule_key(l) != target)
        .collect::<Vec<_>>()
        .join("\n")
}

fn has_rule_line(bucket_text: &str, needle_lc: &str) -> bool {
    let target = normalize_rule_key(needle_lc);
    bucket_text.lines().any(|l| normalize_rule_key(l) == target)
}

fn format_bytes_short(bytes: u64) -> String {
    if bytes == 0 {
        "0 B".to_string()
    } else if bytes >= 1_073_741_824 {
        format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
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

fn extract_win32_hwnd(cc: &eframe::CreationContext<'_>) -> isize {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(wh) = cc.window_handle() {
            if let RawWindowHandle::Win32(win32) = wh.as_raw() {
                return win32.hwnd.get();
            }
        }
    }
    let _ = cc;
    0
}

fn hide_win32_hwnd(hwnd: isize) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
        ShowWindow(hwnd as HWND, SW_HIDE);
    }
    #[cfg(not(windows))]
    let _ = hwnd;
}

fn is_win32_hwnd_visible(hwnd: isize) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
        return IsWindowVisible(hwnd as HWND) != 0;
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        true
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_rule_token_handles_common_inputs() {
        assert_eq!(smart_rule_token(""), None);
        assert_eq!(smart_rule_token("   "), None);
        assert_eq!(smart_rule_token("process:"), None);

        assert_eq!(
            smart_rule_token("discord.exe"),
            Some("processName:discord.exe".to_string())
        );
        assert_eq!(
            smart_rule_token("Discord.EXE"),
            Some("processName:Discord.EXE".to_string())
        );
        assert_eq!(
            smart_rule_token("process:steam.exe"),
            Some("processName:steam.exe".to_string())
        );
        assert_eq!(
            smart_rule_token("exe:telegram.exe"),
            Some("processName:telegram.exe".to_string())
        );
        assert_eq!(
            smart_rule_token("process_name:obs64.exe"),
            Some("processName:obs64.exe".to_string())
        );
        assert_eq!(
            smart_rule_token(r"process_path:C:\Games\game.exe"),
            Some(r"processPath:C:\Games\game.exe".to_string())
        );

        assert_eq!(smart_rule_token(".ru"), Some("suffix:ru".to_string()));
        assert_eq!(smart_rule_token(".рф"), Some("suffix:рф".to_string()));
        assert_eq!(
            smart_rule_token("youtube.com"),
            Some("suffix:youtube.com".to_string())
        );
        assert_eq!(
            smart_rule_token("https://youtube.com/watch?v=123"),
            Some("suffix:youtube.com".to_string())
        );
        assert_eq!(
            smart_rule_token("http://example.org/foo/bar"),
            Some("suffix:example.org".to_string())
        );
        assert_eq!(
            smart_rule_token("youtube.com/shorts"),
            Some("suffix:youtube.com".to_string())
        );

        assert_eq!(
            smart_rule_token("192.168.0.0/16"),
            Some("192.168.0.0/16".to_string())
        );
        assert_eq!(
            smart_rule_token("1.1.1.1"),
            Some("1.1.1.1".to_string())
        );
        assert_eq!(
            smart_rule_token("2001:db8::/32"),
            Some("2001:db8::/32".to_string())
        );
        assert_eq!(
            smart_rule_token("ruleset:geoip-ru"),
            Some("ruleset:geoip-ru".to_string())
        );
        assert_eq!(
            smart_rule_token("domain:openai.com"),
            Some("domain:openai.com".to_string())
        );
        assert_eq!(
            smart_rule_token("keyword:anthropic"),
            Some("keyword:anthropic".to_string())
        );
    }

    #[test]
    fn describe_rule_token_formats_ru_and_en() {
        assert_eq!(
            describe_rule_token("processName:discord.exe", true),
            ("Приложение", "discord.exe".to_string())
        );
        assert_eq!(
            describe_rule_token("processName:discord.exe", false),
            ("App", "discord.exe".to_string())
        );
        assert_eq!(
            describe_rule_token("suffix:ru", true),
            ("Зона", ".ru".to_string())
        );
        assert_eq!(
            describe_rule_token("suffix:youtube.com", true),
            ("Домен", "youtube.com".to_string())
        );
        assert_eq!(
            describe_rule_token("ruleset:geoip-ru", true),
            ("Список", "geoip-ru".to_string())
        );
        assert_eq!(
            describe_rule_token("192.168.0.0/16", true),
            ("IP / сеть", "192.168.0.0/16".to_string())
        );
        assert_eq!(
            describe_rule_token("192.168.0.0/16", false),
            ("IP / CIDR", "192.168.0.0/16".to_string())
        );
    }

    #[test]
    fn is_process_rule_line_detects_all_prefixes_case_insensitively() {
        assert!(is_process_rule_line("processName:discord.exe"));
        assert!(is_process_rule_line("  PROCESSNAME:Discord.EXE  "));
        assert!(is_process_rule_line("process_name:steam.exe"));
        assert!(is_process_rule_line("process:telegram.exe"));
        assert!(is_process_rule_line("exe:obs64.exe"));
        assert!(is_process_rule_line(r"processPath:C:\Games\game.exe"));
        assert!(is_process_rule_line(r"PROCESS_PATH:C:\Apps\app.exe"));

        assert!(!is_process_rule_line(""));
        assert!(!is_process_rule_line("   "));
        assert!(!is_process_rule_line("suffix:ru"));
        assert!(!is_process_rule_line("domain:process.com"));
        assert!(!is_process_rule_line("ruleset:geoip-ru"));
        assert!(!is_process_rule_line("192.168.0.0/16"));
        assert!(!is_process_rule_line("keyword:exe"));
    }

    #[test]
    fn strip_process_rules_keeps_non_process_lines_intact() {
        let input = "\
suffix:ru
processName:discord.exe
domain:openai.com
  PROCESS_NAME:steam.exe

ruleset:geoip-ru
process:telegram.exe
exe:chrome.exe
processPath:C:\\Program Files\\App\\app.exe
process_path:C:\\Other\\tool.exe
192.168.1.0/24
";
        let expected = "\
suffix:ru
domain:openai.com
ruleset:geoip-ru
192.168.1.0/24";
        assert_eq!(strip_process_rules(input), expected);
        assert_eq!(strip_process_rules("processName:a.exe\nexe:b.exe"), "");
        assert_eq!(strip_process_rules("suffix:youtube.com\n1.1.1.1"), "suffix:youtube.com\n1.1.1.1");
    }

    #[test]
    fn theme_config_sanitizes_ui_scale() {
        let mut cfg = NativeThemeConfig::default();
        assert!((cfg.ui_scale - 1.0).abs() < f32::EPSILON);

        cfg.ui_scale = f32::NAN;
        cfg.sanitize();
        assert!((cfg.ui_scale - 1.0).abs() < f32::EPSILON);

        cfg.ui_scale = f32::INFINITY;
        cfg.sanitize();
        assert!((cfg.ui_scale - 1.0).abs() < f32::EPSILON);

        cfg.ui_scale = f32::NEG_INFINITY;
        cfg.sanitize();
        assert!((cfg.ui_scale - 1.0).abs() < f32::EPSILON);

        cfg.ui_scale = 0.2;
        cfg.sanitize();
        assert!((cfg.ui_scale - 0.85).abs() < f32::EPSILON);

        cfg.ui_scale = 3.0;
        cfg.sanitize();
        assert!((cfg.ui_scale - 1.5).abs() < f32::EPSILON);

        cfg.ui_scale = 1.25;
        cfg.sanitize();
        assert!((cfg.ui_scale - 1.25).abs() < f32::EPSILON);
    }
}
