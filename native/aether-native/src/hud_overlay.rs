//! Customizable always-on-top Mini-HUD game overlay viewport and settings card.
//!
//! Renders a borderless, translucent obsidian pill via `egui::show_viewport_immediate`.
//! On Windows, `click_through` applies `WS_EX_LAYERED | WS_EX_TRANSPARENT` to the
//! overlay window so mouse input passes straight through to games underneath.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Pos2, Sense,
    Stroke, StrokeKind, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
};
use serde::{Deserialize, Serialize};

const HUD_TITLE: &str = "aether-hud";
const MIN_OPACITY: f32 = 0.25;
const MAX_OPACITY: f32 = 1.0;
const MIN_SCALE: f32 = 0.75;
const MAX_SCALE: f32 = 1.5;

// Obsidian-glass hairline palette matching features_ui.rs.
const BORDER_HAIRLINE: Color32 = Color32::from_rgba_premultiplied(16, 16, 16, 16);
const SURFACE_CHIP: Color32 = Color32::from_rgba_premultiplied(12, 12, 12, 12);
const SURFACE_CHIP_HOVER: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF4, 0xF4, 0xF6);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA4);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x6E, 0x6E, 0x78);
const ACCENT_OK: Color32 = Color32::from_rgb(0x4E, 0xA8, 0x85);
const ACCENT_MID: Color32 = Color32::from_rgb(0xC4, 0x9B, 0x5F);
const ACCENT_BAD: Color32 = Color32::from_rgb(0xC0, 0x6C, 0x6C);

/// Persisted configuration for the floating Mini-HUD overlay.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct HudConfig {
    pub enabled: bool,
    pub click_through: bool,
    pub show_node: bool,
    pub show_ping: bool,
    pub show_speed: bool,
    pub show_uptime: bool,
    pub show_mode: bool,
    pub compact_layout: bool,
    pub opacity: f32,
    pub scale: f32,
    pub pos_x: Option<f32>,
    pub pos_y: Option<f32>,
    #[serde(skip)]
    pub reset_pos_pending: bool,
}

impl Default for HudConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            click_through: false,
            show_node: true,
            show_ping: true,
            show_speed: true,
            show_uptime: false,
            show_mode: true,
            compact_layout: false,
            opacity: 0.86,
            scale: 1.0,
            pos_x: None,
            pos_y: None,
            reset_pos_pending: false,
        }
    }
}

impl HudConfig {
    /// Clamps numeric fields to safe display ranges and repairs NaN/infinite values.
    pub fn clamp(&mut self) {
        if !self.opacity.is_finite() {
            self.opacity = Self::default().opacity;
        }
        if !self.scale.is_finite() {
            self.scale = Self::default().scale;
        }
        self.opacity = self.opacity.clamp(MIN_OPACITY, MAX_OPACITY);
        self.scale = self.scale.clamp(MIN_SCALE, MAX_SCALE);
    }
}

/// Live telemetry snapshot drawn inside the Mini-HUD pill.
pub struct HudData<'a> {
    pub connected: bool,
    pub node_name: &'a str,
    pub latency_ms: Option<i64>,
    pub down_bps: u64,
    pub up_bps: u64,
    pub uptime_secs: u64,
    pub mode_label: &'a str,
    pub accent: Color32,
}

fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

pub fn format_speed(bps: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let v = bps as f64;
    if v >= MB {
        format!("{:.1}M", v / MB)
    } else if v >= KB {
        format!("{:.0}K", v / KB)
    } else {
        format!("{bps}B")
    }
}

fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn ping_color(ms: i64) -> Color32 {
    if ms <= 0 || ms > 220 {
        ACCENT_BAD
    } else if ms > 100 {
        ACCENT_MID
    } else {
        ACCENT_OK
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

struct HudSegment {
    text: String,
    color: Color32,
    mono: bool,
}

fn build_segments(cfg: &HudConfig, data: &HudData<'_>) -> Vec<HudSegment> {
    let mut segs = Vec::with_capacity(5);
    let compact = cfg.compact_layout;

    if cfg.show_node {
        let label = if data.node_name.trim().is_empty() {
            "Offline".to_string()
        } else {
            truncate_chars(data.node_name.trim(), if compact { 10 } else { 16 })
        };
        segs.push(HudSegment {
            text: label,
            color: if data.connected { TEXT_PRIMARY } else { TEXT_MUTED },
            mono: false,
        });
    }

    if cfg.show_ping {
        let (text, color) = match data.latency_ms {
            Some(ms) if ms > 0 => (
                if compact { format!("{ms}") } else { format!("{ms} ms") },
                ping_color(ms),
            ),
            Some(_) => ("loss".to_string(), ACCENT_BAD),
            None => ("—".to_string(), TEXT_MUTED),
        };
        segs.push(HudSegment { text, color, mono: true });
    }

    if cfg.show_speed {
        let text = if compact {
            format!("↓{} ↑{}", format_speed(data.down_bps), format_speed(data.up_bps))
        } else {
            format!("↓ {}  ↑ {}", format_speed(data.down_bps), format_speed(data.up_bps))
        };
        segs.push(HudSegment {
            text,
            color: TEXT_SECONDARY,
            mono: true,
        });
    }

    if cfg.show_uptime {
        segs.push(HudSegment {
            text: format_uptime(data.uptime_secs),
            color: TEXT_SECONDARY,
            mono: true,
        });
    }

    if cfg.show_mode && !data.mode_label.trim().is_empty() {
        segs.push(HudSegment {
            text: data.mode_label.trim().to_ascii_uppercase(),
            color: with_alpha(data.accent, 220),
            mono: true,
        });
    }

    segs
}

/// Shows or updates the floating Mini-HUD overlay viewport.
pub fn draw_hud_viewport(ctx: &egui::Context, cfg: &mut HudConfig, data: &HudData<'_>) {
    if !cfg.enabled {
        return;
    }

    cfg.clamp();
    let scale = cfg.scale;
    let compact = cfg.compact_layout;
    let opacity = cfg.opacity;

    let segments = build_segments(cfg, data);
    let font_size = (if compact { 10.5 } else { 11.5 }) * scale;
    let pad_x = (if compact { 10.0 } else { 13.0 }) * scale;
    let height = (if compact { 26.0 } else { 32.0 }) * scale;
    let gap = (if compact { 8.0 } else { 11.0 }) * scale;
    let dot_r = (if compact { 2.8 } else { 3.3 }) * scale;

    // Measure text widths using the host context's font atlas.
    let mut widths = Vec::with_capacity(segments.len());
    let mut content_w = dot_r * 2.0 + if segments.is_empty() { 0.0 } else { gap };
    for (idx, seg) in segments.iter().enumerate() {
        let family = if seg.mono {
            FontFamily::Monospace
        } else {
            FontFamily::Proportional
        };
        let font_id = FontId::new(font_size, family);
        let w = ctx
            .fonts(|f| f.layout_no_wrap(seg.text.clone(), font_id, seg.color))
            .size()
            .x;
        widths.push(w);
        content_w += w;
        if idx + 1 < segments.len() {
            content_w += gap * 2.0 + 1.0;
        }
    }

    let pill_w = (content_w + pad_x * 2.0).ceil().max(48.0 * scale);
    let pill_size = Vec2::new(pill_w, height.ceil());

    let mut builder = ViewportBuilder::default()
        .with_title(HUD_TITLE)
        .with_always_on_top()
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size([pill_size.x, pill_size.y]);

    if cfg.reset_pos_pending {
        cfg.pos_x = None;
        cfg.pos_y = None;
    } else if let (Some(x), Some(y)) = (cfg.pos_x, cfg.pos_y) {
        if x.is_finite() && y.is_finite() {
            builder = builder.with_position(Pos2::new(x, y));
        }
    }

    let viewport_id = ViewportId::from_hash_of("aether_mini_hud");
    let reset_now = cfg.reset_pos_pending;
    cfg.reset_pos_pending = false;

    let mut new_pos: Option<Pos2> = None;
    let click_through = cfg.click_through;
    let connected = data.connected;
    let accent = data.accent;

    ctx.show_viewport_immediate(viewport_id, builder, |vctx, _class| {
        apply_win32_click_through(click_through);

        if reset_now {
            vctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(24.0, 24.0)));
        }

        let current_inner = vctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
        if let Some(cur) = current_inner {
            if (cur.x - pill_size.x).abs() > 1.0 || (cur.y - pill_size.y).abs() > 1.0 {
                vctx.send_viewport_cmd(ViewportCommand::InnerSize(pill_size));
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(vctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(
                    pill_size,
                    if click_through {
                        Sense::hover()
                    } else {
                        Sense::drag()
                    },
                );

                if !click_through && resp.drag_started_by(egui::PointerButton::Primary) {
                    vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                let painter = ui.painter();
                let radius = CornerRadius::same((pill_size.y * 0.5).round().clamp(6.0, 24.0) as u8);
                let bg_alpha = (232.0 * opacity).round().clamp(0.0, 255.0) as u8;
                let border_alpha = (38.0 * opacity).round().clamp(0.0, 255.0) as u8;
                let text_alpha = (255.0 * opacity.max(0.55)).round().clamp(0.0, 255.0) as u8;

                painter.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(10, 10, 14, bg_alpha));
                painter.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, border_alpha)),
                    StrokeKind::Inside,
                );

                let cy = rect.center().y;
                let mut x = rect.left() + pad_x;

                // Status dot.
                let dot_color = if connected {
                    with_alpha(accent, text_alpha)
                } else {
                    with_alpha(TEXT_MUTED, text_alpha)
                };
                if connected {
                    painter.circle_filled(
                        Pos2::new(x + dot_r, cy),
                        dot_r * 1.9,
                        with_alpha(accent, (52.0 * opacity).round() as u8),
                    );
                }
                painter.circle_filled(Pos2::new(x + dot_r, cy), dot_r, dot_color);
                x += dot_r * 2.0 + gap;

                // Enabled metric chips.
                let div_color = Color32::from_rgba_unmultiplied(255, 255, 255, (22.0 * opacity).round() as u8);
                for (idx, seg) in segments.iter().enumerate() {
                    let family = if seg.mono {
                        FontFamily::Monospace
                    } else {
                        FontFamily::Proportional
                    };
                    painter.text(
                        Pos2::new(x, cy),
                        Align2::LEFT_CENTER,
                        &seg.text,
                        FontId::new(font_size, family),
                        with_alpha(seg.color, text_alpha),
                    );
                    x += widths[idx];

                    if idx + 1 < segments.len() {
                        x += gap;
                        painter.line_segment(
                            [
                                Pos2::new(x, cy - height * 0.22),
                                Pos2::new(x, cy + height * 0.22),
                            ],
                            Stroke::new(1.0_f32, div_color),
                        );
                        x += 1.0 + gap;
                    }
                }
            });

        if !reset_now {
            if let Some(outer) = vctx.input(|i| i.viewport().outer_rect) {
                if outer.min.x.is_finite() && outer.min.y.is_finite() {
                    new_pos = Some(outer.min);
                }
            }
        }
    });

    if let Some(pos) = new_pos {
        cfg.pos_x = Some(pos.x);
        cfg.pos_y = Some(pos.y);
    }
}

fn hud_chip(ui: &mut egui::Ui, label: &str, active: bool, accent: Color32) -> egui::Response {
    let font_id = FontId::new(10.5, FontFamily::Proportional);
    let fg = if active { accent } else { TEXT_MUTED };
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font_id.clone(), fg));
    let size = Vec2::new((galley.size().x + 16.0).max(30.0), 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());

    let fill = if active {
        with_alpha(accent, if resp.hovered() { 42 } else { 28 })
    } else if resp.hovered() {
        SURFACE_CHIP_HOVER
    } else {
        SURFACE_CHIP
    };
    let border = if active {
        with_alpha(accent, 110)
    } else {
        BORDER_HAIRLINE
    };

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), fill);
    painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font_id, fg);
    resp
}

/// Obsidian-glass settings card for customizing the Mini-HUD overlay.
///
/// Returns `true` if any configuration value changed.
pub fn draw_hud_settings_card(ui: &mut egui::Ui, cfg: &mut HudConfig, accent: Color32) -> bool {
    let mut changed = false;
    cfg.clamp();

    egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(11, 11, 15, 225))
        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("GAME OVERLAY HUD")
                        .font(FontId::new(10.0, FontFamily::Proportional))
                        .color(TEXT_MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if cfg.enabled { "Active" } else { "Off" };
                    if hud_chip(ui, label, cfg.enabled, accent).clicked() {
                        cfg.enabled = !cfg.enabled;
                        changed = true;
                    }
                });
            });

            ui.add_space(8.0);

            // Behavior toggles.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                if hud_chip(ui, "Click-Through", cfg.click_through, accent).clicked() {
                    cfg.click_through = !cfg.click_through;
                    changed = true;
                }
                if hud_chip(ui, "Compact", cfg.compact_layout, accent).clicked() {
                    cfg.compact_layout = !cfg.compact_layout;
                    changed = true;
                }
                if hud_chip(ui, "Reset Position", false, TEXT_SECONDARY).clicked() {
                    cfg.pos_x = None;
                    cfg.pos_y = None;
                    cfg.reset_pos_pending = true;
                    changed = true;
                }
            });

            ui.add_space(8.0);

            // Visible field chips.
            ui.label(
                egui::RichText::new("FIELDS")
                    .font(FontId::new(9.5, FontFamily::Proportional))
                    .color(TEXT_MUTED),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                if hud_chip(ui, "Node", cfg.show_node, accent).clicked() {
                    cfg.show_node = !cfg.show_node;
                    changed = true;
                }
                if hud_chip(ui, "Ping", cfg.show_ping, accent).clicked() {
                    cfg.show_ping = !cfg.show_ping;
                    changed = true;
                }
                if hud_chip(ui, "Speed", cfg.show_speed, accent).clicked() {
                    cfg.show_speed = !cfg.show_speed;
                    changed = true;
                }
                if hud_chip(ui, "Uptime", cfg.show_uptime, accent).clicked() {
                    cfg.show_uptime = !cfg.show_uptime;
                    changed = true;
                }
                if hud_chip(ui, "Mode", cfg.show_mode, accent).clicked() {
                    cfg.show_mode = !cfg.show_mode;
                    changed = true;
                }
            });

            ui.add_space(10.0);

            // Opacity & Scale sliders.
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Opacity")
                        .font(FontId::new(10.5, FontFamily::Proportional))
                        .color(TEXT_SECONDARY),
                );
                let resp = ui.add(
                    egui::Slider::new(&mut cfg.opacity, MIN_OPACITY..=MAX_OPACITY)
                        .show_value(false),
                );
                if resp.changed() {
                    changed = true;
                }
                ui.label(
                    egui::RichText::new(format!("{:.0}%", cfg.opacity * 100.0))
                        .font(FontId::new(10.5, FontFamily::Monospace))
                        .color(TEXT_PRIMARY),
                );
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Scale")
                        .font(FontId::new(10.5, FontFamily::Proportional))
                        .color(TEXT_SECONDARY),
                );
                let resp = ui.add(
                    egui::Slider::new(&mut cfg.scale, MIN_SCALE..=MAX_SCALE)
                        .show_value(false),
                );
                if resp.changed() {
                    changed = true;
                }
                ui.label(
                    egui::RichText::new(format!("{:.2}×", cfg.scale))
                        .font(FontId::new(10.5, FontFamily::Monospace))
                        .color(TEXT_PRIMARY),
                );
            });
        });

    if changed {
        cfg.clamp();
    }
    changed
}

#[cfg(windows)]
fn apply_win32_click_through(click_through: bool) {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use std::sync::atomic::{AtomicI8, AtomicIsize, Ordering};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_LAYERED,
        WS_EX_TRANSPARENT,
    };

    static LAST_HWND: AtomicIsize = AtomicIsize::new(0);
    static LAST_STATE: AtomicI8 = AtomicI8::new(-1);

    let title_wide: Vec<u16> = std::ffi::OsStr::new(HUD_TITLE)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let hwnd = FindWindowW(null(), title_wide.as_ptr());
        if hwnd.is_null() {
            return;
        }
        let hwnd_val = hwnd as isize;
        let want = if click_through { 1i8 } else { 0i8 };
        if LAST_HWND.load(Ordering::Acquire) == hwnd_val
            && LAST_STATE.load(Ordering::Acquire) == want
        {
            return;
        }

        let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let desired = if click_through {
            current | (WS_EX_LAYERED as isize) | (WS_EX_TRANSPARENT as isize)
        } else {
            current & !(WS_EX_TRANSPARENT as isize)
        };

        if desired != current {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }

        LAST_HWND.store(hwnd_val, Ordering::Release);
        LAST_STATE.store(want, Ordering::Release);
    }
}

#[cfg(not(windows))]
fn apply_win32_click_through(_click_through: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_config_serde_roundtrip_and_clamp() {
        let cfg = HudConfig {
            enabled: true,
            click_through: true,
            show_node: false,
            show_ping: true,
            show_speed: true,
            show_uptime: true,
            show_mode: false,
            compact_layout: true,
            opacity: 0.72,
            scale: 1.25,
            pos_x: Some(120.5),
            pos_y: Some(48.0),
            reset_pos_pending: true,
        };

        let json = serde_json::to_string(&cfg).expect("serialize HudConfig");
        let parsed: HudConfig = serde_json::from_str(&json).expect("deserialize HudConfig");
        assert!(parsed.enabled);
        assert!(parsed.click_through);
        assert!(!parsed.show_node);
        assert!(parsed.show_uptime);
        assert!(!parsed.show_mode);
        assert!(parsed.compact_layout);
        assert!((parsed.opacity - 0.72).abs() < 1e-6);
        assert!((parsed.scale - 1.25).abs() < 1e-6);
        assert_eq!(parsed.pos_x, Some(120.5));
        assert_eq!(parsed.pos_y, Some(48.0));
        // reset_pos_pending is #[serde(skip)] so it must always deserialize as false.
        assert!(!parsed.reset_pos_pending);

        let mut extreme: HudConfig =
            serde_json::from_str(r#"{"opacity": 9.0, "scale": 0.1}"#).expect("partial json");
        extreme.clamp();
        assert!((extreme.opacity - MAX_OPACITY).abs() < 1e-6);
        assert!((extreme.scale - MIN_SCALE).abs() < 1e-6);
        assert!(extreme.show_node); // defaulted field

        let mut nan_cfg = HudConfig {
            opacity: f32::NAN,
            scale: f32::INFINITY,
            ..Default::default()
        };
        nan_cfg.clamp();
        assert!((nan_cfg.opacity - HudConfig::default().opacity).abs() < 1e-6);
        assert!((nan_cfg.scale - HudConfig::default().scale).abs() < 1e-6);
    }
}
