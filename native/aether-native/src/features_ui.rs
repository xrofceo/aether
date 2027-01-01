//! Pure-egui obsidian-glass feature modules:
//! - [`PingHistory`] and [`draw_ping_sparkline`]
//! - [`SmartProfileRule`] and [`SmartProfilesStore`]
//! - [`ClipboardToastState`] (focus-edge clipboard detection with zero background polling)

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

const APP_DATA_FOLDER: &str = "app.aether.vpn";
const MAX_PING_SAMPLES: usize = 20;

// Exact obsidian-glass hairline palette matching aether-native.
const BG_CANVAS: Color32 = Color32::from_rgb(0x06, 0x06, 0x08);
const BORDER_HAIRLINE: Color32 = Color32::from_rgba_premultiplied(16, 16, 16, 16); // ~rgba(255,255,255,0.06)
const BORDER_RIM: Color32 = Color32::from_rgba_premultiplied(32, 32, 32, 32);
const SURFACE_CHIP: Color32 = Color32::from_rgba_premultiplied(12, 12, 12, 12);
const SURFACE_CHIP_HOVER: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF4, 0xF4, 0xF6);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA4);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x6E, 0x6E, 0x78);
const ACCENT_OK: Color32 = Color32::from_rgb(0x4E, 0xA8, 0x85);
const ACCENT_MID: Color32 = Color32::from_rgb(0xC4, 0x9B, 0x5F);
const ACCENT_BAD: Color32 = Color32::from_rgb(0xC0, 0x6C, 0x6C);

/// Valid smart-profile rule actions: `(value, display_label)`.
pub const SMART_ACTIONS: &[(&str, &str)] = &[
    ("disconnect", "Disconnect"),
    ("auto-best", "Auto Best"),
    ("connect", "Connect"),
    ("bypass-ru", "Bypass RU"),
];

fn app_data_path(file_name: &str) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_DATA_FOLDER).join(file_name)
}

fn load_json<T: for<'de> Deserialize<'de> + Default>(file_name: &str) -> T {
    let path = app_data_path(file_name);
    let Ok(raw) = std::fs::read_to_string(path) else {
        return T::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_json<T: Serialize>(file_name: &str, value: &T) {
    let path = app_data_path(file_name);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(value) {
        let _ = std::fs::write(path, json);
    }
}

// ============================================================================
// Ping History & Sparkline
// ============================================================================

/// Stores the last 20 latency samples per profile ID.
///
/// Positive values represent round-trip time in milliseconds; zero or negative
/// values represent a timeout / packet loss.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PingHistory {
    #[serde(default)]
    series: HashMap<String, Vec<i64>>,
}

impl PingHistory {
    const FILE_NAME: &'static str = "ping-history.json";

    /// Loads persisted ping history from `%LOCALAPPDATA%\app.aether.vpn\ping-history.json`.
    pub fn load() -> Self {
        let mut history: Self = load_json(Self::FILE_NAME);
        for samples in history.series.values_mut() {
            if samples.len() > MAX_PING_SAMPLES {
                let drop_count = samples.len() - MAX_PING_SAMPLES;
                samples.drain(0..drop_count);
            }
        }
        history
    }

    /// Writes the current ping history to disk.
    pub fn save(&self) {
        save_json(Self::FILE_NAME, self);
    }

    /// Appends a latency sample (`ms > 0` for success, `<= 0` for timeout/loss)
    /// and retains at most the last 20 entries for `id`.
    pub fn record(&mut self, id: &str, ms: i64) {
        let samples = self.series.entry(id.to_string()).or_default();
        samples.push(ms);
        if samples.len() > MAX_PING_SAMPLES {
            let drop_count = samples.len() - MAX_PING_SAMPLES;
            samples.drain(0..drop_count);
        }
        self.save();
    }

    /// Returns the stored sample slice for `id`, oldest first.
    pub fn samples(&self, id: &str) -> &[i64] {
        self.series.get(id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Computes `(jitter_ms, loss_percent)` for `id`.
    ///
    /// - `jitter_ms`: mean absolute difference between consecutive valid (`> 0`)
    ///   samples, or `None` when fewer than 2 valid samples are recorded.
    /// - `loss_percent`: percentage (`0.0..=100.0`) of timeout (`<= 0`) samples.
    pub fn jitter_and_loss(&self, id: &str) -> (Option<f32>, f32) {
        let samples = self.samples(id);
        if samples.is_empty() {
            return (None, 0.0);
        }

        let mut lost = 0usize;
        let mut prev_valid: Option<i64> = None;
        let mut diff_sum = 0.0f32;
        let mut diff_count = 0usize;

        for &ms in samples {
            if ms <= 0 {
                lost += 1;
            } else {
                if let Some(prev) = prev_valid {
                    diff_sum += (ms - prev).abs() as f32;
                    diff_count += 1;
                }
                prev_valid = Some(ms);
            }
        }

        let loss_pct = (lost as f32 / samples.len() as f32) * 100.0;
        let jitter = if diff_count > 0 {
            Some(diff_sum / diff_count as f32)
        } else {
            None
        };
        (jitter, loss_pct)
    }
}

fn ping_color(ms: i64, accent_ok: Color32, accent_mid: Color32, accent_bad: Color32) -> Color32 {
    if ms <= 0 || ms > 220 {
        accent_bad
    } else if ms > 100 {
        accent_mid
    } else {
        accent_ok
    }
}

fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Draws a crisp inline ping sparkline with loss markers and an accented end dot.
pub fn draw_ping_sparkline(
    painter: &egui::Painter,
    rect: Rect,
    samples: &[i64],
    accent_ok: Color32,
    accent_mid: Color32,
    accent_bad: Color32,
) {
    if rect.width() < 8.0 || rect.height() < 4.0 {
        return;
    }

    let pad_x = 2.5;
    let pad_y = 2.5;
    let left = rect.left() + pad_x;
    let right = rect.right() - pad_x;
    let top = rect.top() + pad_y;
    let bottom = rect.bottom() - pad_y;
    let inner_w = (right - left).max(1.0);
    let inner_h = (bottom - top).max(1.0);

    // Subtle hairline baseline matching rgba(255,255,255,0.06).
    painter.line_segment(
        [Pos2::new(left, bottom), Pos2::new(right, bottom)],
        Stroke::new(1.0_f32, BORDER_HAIRLINE),
    );

    if samples.is_empty() {
        return;
    }

    let mut min_ms = i64::MAX;
    let mut max_ms = i64::MIN;
    for &ms in samples {
        if ms > 0 {
            min_ms = min_ms.min(ms);
            max_ms = max_ms.max(ms);
        }
    }

    let has_valid = min_ms != i64::MAX;
    let span = if has_valid {
        (max_ms - min_ms).max(20) as f32
    } else {
        1.0
    };
    let mid_y = top + inner_h * 0.5;
    let count = samples.len();

    let x_for = |idx: usize| -> f32 {
        if count <= 1 {
            right
        } else {
            left + inner_w * (idx as f32 / (count - 1) as f32)
        }
    };

    let y_for = |ms: i64| -> f32 {
        if max_ms == min_ms {
            mid_y
        } else {
            let norm = ((ms - min_ms) as f32 / span).clamp(0.0, 1.0);
            bottom - norm * inner_h
        }
    };

    let mut prev_pt: Option<(Pos2, i64)> = None;
    let mut last_pt: Option<(Pos2, i64)> = None;

    for (idx, &ms) in samples.iter().enumerate() {
        let x = x_for(idx);
        if ms <= 0 {
            let loss_pt = Pos2::new(x, bottom);
            painter.circle_filled(loss_pt, 1.6, accent_bad);
            prev_pt = None;
            last_pt = Some((loss_pt, ms));
            continue;
        }

        let pt = Pos2::new(x, y_for(ms));
        if let Some((prev, _)) = prev_pt {
            let seg_color = ping_color(ms, accent_ok, accent_mid, accent_bad);
            painter.line_segment([prev, pt], Stroke::new(1.25_f32, with_alpha(seg_color, 210)));
        }
        prev_pt = Some((pt, ms));
        last_pt = Some((pt, ms));
    }

    if let Some((pt, ms)) = last_pt {
        let end_color = ping_color(ms, accent_ok, accent_mid, accent_bad);
        painter.circle_filled(pt, 3.6, with_alpha(end_color, 52));
        painter.circle_filled(pt, 2.0, end_color);
    }
}

// ============================================================================
// Smart Profiles Store
// ============================================================================

/// A per-executable automatic VPN action rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartProfileRule {
    pub exe: String,
    pub action: String,
}

impl SmartProfileRule {
    /// Creates a normalized rule. Unknown actions fall back to `"disconnect"`.
    pub fn new(exe: impl Into<String>, action: impl Into<String>) -> Self {
        let mut rule = Self {
            exe: exe.into().trim().to_string(),
            action: action.into().trim().to_lowercase(),
        };
        rule.sanitize();
        rule
    }

    /// Normalizes whitespace and ensures `action` is one of [`SMART_ACTIONS`].
    pub fn sanitize(&mut self) {
        self.exe = self.exe.trim().to_string();
        let lower = self.action.trim().to_lowercase();
        if SMART_ACTIONS.iter().any(|(key, _)| *key == lower) {
            self.action = lower;
        } else {
            self.action = "disconnect".to_string();
        }
    }

    /// Returns the human-readable label for this rule's action.
    pub fn action_label(&self) -> &'static str {
        SMART_ACTIONS
            .iter()
            .find(|(key, _)| *key == self.action)
            .map(|(_, label)| *label)
            .unwrap_or("Disconnect")
    }
}

/// Persisted list of smart-profile executable rules.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SmartProfilesStore {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub rules: Vec<SmartProfileRule>,
}

impl SmartProfilesStore {
    const FILE_NAME: &'static str = "smart-profiles.json";

    /// Loads smart-profile rules from `%LOCALAPPDATA%\app.aether.vpn\smart-profiles.json`.
    pub fn load() -> Self {
        let mut store: Self = load_json(Self::FILE_NAME);
        store.sanitize();
        store
    }

    /// Persists smart-profile rules to disk.
    pub fn save(&self) {
        save_json(Self::FILE_NAME, self);
    }

    fn sanitize(&mut self) {
        for rule in &mut self.rules {
            rule.sanitize();
        }
        self.rules.retain(|r| !r.exe.is_empty());
    }

    /// Adds a new rule or updates the existing rule matching `exe` (case-insensitive).
    /// Returns `false` if `exe` is empty after trimming.
    pub fn add_or_update(&mut self, exe: impl Into<String>, action: impl Into<String>) -> bool {
        let candidate = SmartProfileRule::new(exe, action);
        if candidate.exe.is_empty() {
            return false;
        }
        if let Some(existing) = self
            .rules
            .iter_mut()
            .find(|r| r.exe.eq_ignore_ascii_case(&candidate.exe))
        {
            existing.action = candidate.action;
        } else {
            self.rules.push(candidate);
        }
        self.save();
        true
    }

    /// Removes the rule at `index` if in bounds and persists the change.
    pub fn remove(&mut self, index: usize) {
        if index < self.rules.len() {
            self.rules.remove(index);
            self.save();
        }
    }

    /// Finds the first matching rule for a process executable name (case-insensitive).
    pub fn match_exe(&self, exe_name: &str) -> Option<&SmartProfileRule> {
        if !self.enabled {
            return None;
        }
        let needle = exe_name.trim();
        self.rules
            .iter()
            .find(|r| r.exe.eq_ignore_ascii_case(needle))
    }
}

/// Renders an obsidian-glass editor card for [`SmartProfilesStore`].
/// Returns `true` if any rule or toggle changed.
pub fn draw_smart_profiles_card(
    ui: &mut egui::Ui,
    store: &mut SmartProfilesStore,
    draft_exe: &mut String,
    draft_action_idx: &mut usize,
) -> bool {
    let mut changed = false;
    let action_idx = (*draft_action_idx).min(SMART_ACTIONS.len() - 1);
    *draft_action_idx = action_idx;

    egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(11, 11, 15, 225))
        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("SMART PROFILES")
                        .font(FontId::new(10.0, FontFamily::Proportional))
                        .color(TEXT_MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let toggle_label = if store.enabled { "Active" } else { "Paused" };
                    let toggle_color = if store.enabled { ACCENT_OK } else { TEXT_MUTED };
                    if hairline_chip(ui, toggle_label, toggle_color).clicked() {
                        store.enabled = !store.enabled;
                        store.save();
                        changed = true;
                    }
                });
            });

            ui.add_space(8.0);

            if store.rules.is_empty() {
                ui.label(
                    egui::RichText::new("No process rules yet. Example: cs2.exe -> disconnect")
                        .font(FontId::new(11.0, FontFamily::Proportional))
                        .color(TEXT_MUTED),
                );
            } else {
                let mut remove_idx: Option<usize> = None;
                for (idx, rule) in store.rules.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&rule.exe)
                                .font(FontId::new(11.5, FontFamily::Monospace))
                                .color(TEXT_PRIMARY),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if hairline_chip(ui, "×", TEXT_MUTED).clicked() {
                                remove_idx = Some(idx);
                            }
                            let badge_color = match rule.action.as_str() {
                                "disconnect" => ACCENT_BAD,
                                "auto-best" => ACCENT_OK,
                                "bypass-ru" => ACCENT_MID,
                                _ => TEXT_SECONDARY,
                            };
                            ui.label(
                                egui::RichText::new(rule.action_label())
                                    .font(FontId::new(10.5, FontFamily::Proportional))
                                    .color(badge_color),
                            );
                        });
                    });
                    if idx + 1 < store.rules.len() {
                        let rect = ui.allocate_space(Vec2::new(ui.available_width(), 5.0)).1;
                        let y = rect.center().y;
                        ui.painter().line_segment(
                            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                            Stroke::new(1.0_f32, BORDER_HAIRLINE),
                        );
                    }
                }
                if let Some(idx) = remove_idx {
                    store.remove(idx);
                    changed = true;
                }
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let input_w = (ui.available_width() - 146.0).max(90.0);
                ui.add_sized(
                    [input_w, 26.0],
                    egui::TextEdit::singleline(draft_exe)
                        .hint_text("game.exe")
                        .font(FontId::new(11.5, FontFamily::Monospace)),
                );

                let (_, label) = SMART_ACTIONS[*draft_action_idx];
                if hairline_chip(ui, label, TEXT_SECONDARY).clicked() {
                    *draft_action_idx = (*draft_action_idx + 1) % SMART_ACTIONS.len();
                }

                if hairline_chip(ui, "Add", ACCENT_OK).clicked() {
                    let (action_key, _) = SMART_ACTIONS[*draft_action_idx];
                    if store.add_or_update(draft_exe.clone(), action_key) {
                        draft_exe.clear();
                        changed = true;
                    }
                }
            });
        });

    changed
}

/// Small inline monospace ping readout (`128 ms` tabular alignment).
pub fn draw_ping_badge(
    ui: &mut egui::Ui,
    ms: Option<i64>,
    jitter: Option<f32>,
    loss_pct: f32,
) {
    let (text, color) = match ms {
        Some(v) if v > 0 => (
            format!("{v:>3} ms"),
            ping_color(v, ACCENT_OK, ACCENT_MID, ACCENT_BAD),
        ),
        Some(_) => ("loss".to_string(), ACCENT_BAD),
        None => (" — ".to_string(), TEXT_MUTED),
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new(text)
                .font(FontId::new(11.0, FontFamily::Monospace))
                .color(color),
        );
        if let Some(j) = jitter {
            ui.label(
                egui::RichText::new(format!("±{j:.0}"))
                    .font(FontId::new(10.0, FontFamily::Monospace))
                    .color(TEXT_MUTED),
            );
        }
        if loss_pct > 0.0 {
            ui.label(
                egui::RichText::new(format!("{loss_pct:.0}%"))
                    .font(FontId::new(10.0, FontFamily::Monospace))
                    .color(ACCENT_BAD),
            );
        }
    });
}

fn hairline_chip(ui: &mut egui::Ui, label: &str, color: Color32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(10.5, FontFamily::Proportional),
        color,
    );
    let size = Vec2::new(galley.size().x + 16.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.hovered() {
        SURFACE_CHIP_HOVER
    } else {
        SURFACE_CHIP
    };
    let border = if resp.hovered() {
        BORDER_RIM
    } else {
        BORDER_HAIRLINE
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), fill);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, color);
    resp
}

// ============================================================================
// Focus-Edge Clipboard Detection Toast
// ============================================================================

/// Outcome returned from [`ClipboardToastState::draw_toast`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardToastAction {
    None,
    Import(String),
    Dismiss,
}

/// Polls the system clipboard strictly when the window transitions from
/// unfocused to focused (zero background polling when unfocused).
#[derive(Clone, Debug, Default)]
pub struct ClipboardToastState {
    dismissed: HashSet<String>,
    candidate: Option<String>,
    last_focus: bool,
}

impl ClipboardToastState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks for a new importable VPN URI or subscription URL if and only if
    /// the window just gained focus.
    pub fn poll_on_focus(&mut self, ctx: &egui::Context) -> Option<&str> {
        let focused = ctx.input(|i| i.focused);
        let gained_focus = focused && !self.last_focus;
        self.last_focus = focused;

        if !gained_focus {
            return self.candidate.as_deref();
        }

        if let Some(raw) = read_clipboard_text_os() {
            if let Some(found) = extract_importable_link(&raw) {
                if !self.dismissed.contains(&found) {
                    self.candidate = Some(found);
                }
            }
        }

        self.candidate.as_deref()
    }

    /// Returns the currently offered clipboard candidate, if any.
    pub fn candidate(&self) -> Option<&str> {
        self.candidate.as_deref()
    }

    /// Dismisses the current candidate so it will not prompt again.
    pub fn dismiss(&mut self) {
        if let Some(value) = self.candidate.take() {
            self.dismissed.insert(value);
        }
    }

    /// Marks the current candidate dismissed and returns it for import.
    pub fn consume(&mut self) -> Option<String> {
        let value = self.candidate.take()?;
        self.dismissed.insert(value.clone());
        Some(value)
    }

    /// Draws an obsidian-glass hairline toast at the bottom of the viewport
    /// whenever a candidate link is waiting.
    pub fn draw_toast(&mut self, ctx: &egui::Context, bottom_offset: f32) -> ClipboardToastAction {
        let Some(candidate) = self.candidate.clone() else {
            return ClipboardToastAction::None;
        };

        let preview = truncate_preview(&candidate, 30);
        let screen = ctx.screen_rect();
        let width = (screen.width() - 28.0).clamp(240.0, 352.0);
        let height = 40.0;
        let rect = Rect::from_min_size(
            Pos2::new(
                screen.center().x - width * 0.5,
                screen.bottom() - bottom_offset - height,
            ),
            Vec2::new(width, height),
        );

        let mut action = ClipboardToastAction::None;
        egui::Area::new(egui::Id::new("aether_clipboard_toast"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                let (card_rect, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(card_rect, CornerRadius::same(10), BG_CANVAS);
                painter.rect_filled(
                    card_rect,
                    CornerRadius::same(10),
                    Color32::from_rgba_unmultiplied(16, 16, 22, 230),
                );
                painter.rect_stroke(
                    card_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.0_f32, BORDER_RIM),
                    StrokeKind::Inside,
                );

                // Leading status dot.
                painter.circle_filled(
                    Pos2::new(card_rect.left() + 13.0, card_rect.center().y),
                    2.8,
                    ACCENT_OK,
                );

                // Label + truncated URI preview.
                painter.text(
                    Pos2::new(card_rect.left() + 24.0, card_rect.center().y - 6.0),
                    Align2::LEFT_CENTER,
                    "Link detected in clipboard",
                    FontId::new(10.0, FontFamily::Proportional),
                    TEXT_MUTED,
                );
                painter.text(
                    Pos2::new(card_rect.left() + 24.0, card_rect.center().y + 7.0),
                    Align2::LEFT_CENTER,
                    preview,
                    FontId::new(10.5, FontFamily::Monospace),
                    TEXT_PRIMARY,
                );

                // Dismiss button.
                let dismiss_rect = Rect::from_min_size(
                    Pos2::new(card_rect.right() - 28.0, card_rect.center().y - 11.0),
                    Vec2::new(20.0, 22.0),
                );
                let dismiss_resp = ui.interact(
                    dismiss_rect,
                    egui::Id::new("aether_clipboard_dismiss"),
                    Sense::click(),
                );
                painter.text(
                    dismiss_rect.center(),
                    Align2::CENTER_CENTER,
                    "×",
                    FontId::new(13.0, FontFamily::Proportional),
                    if dismiss_resp.hovered() {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    },
                );

                // Import chip.
                let import_rect = Rect::from_min_size(
                    Pos2::new(card_rect.right() - 86.0, card_rect.center().y - 11.0),
                    Vec2::new(54.0, 22.0),
                );
                let import_resp = ui.interact(
                    import_rect,
                    egui::Id::new("aether_clipboard_import"),
                    Sense::click(),
                );
                painter.rect_filled(
                    import_rect,
                    CornerRadius::same(6),
                    if import_resp.hovered() {
                        with_alpha(ACCENT_OK, 54)
                    } else {
                        with_alpha(ACCENT_OK, 34)
                    },
                );
                painter.rect_stroke(
                    import_rect,
                    CornerRadius::same(6),
                    Stroke::new(1.0_f32, with_alpha(ACCENT_OK, 110)),
                    StrokeKind::Inside,
                );
                painter.text(
                    import_rect.center(),
                    Align2::CENTER_CENTER,
                    "Import",
                    FontId::new(10.5, FontFamily::Proportional),
                    ACCENT_OK,
                );

                if import_resp.clicked() {
                    if let Some(value) = self.consume() {
                        action = ClipboardToastAction::Import(value);
                    }
                } else if dismiss_resp.clicked() {
                    self.dismiss();
                    action = ClipboardToastAction::Dismiss;
                }
            });

        action
    }
}

fn truncate_preview(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

fn extract_importable_link(raw: &str) -> Option<String> {
    const PROXY_SCHEMES: &[&str] = &[
        "vless://",
        "vmess://",
        "trojan://",
        "ss://",
        "ssr://",
        "hysteria://",
        "hysteria2://",
        "hy2://",
        "tuic://",
        "wireguard://",
        "wg://",
    ];

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.len() > 8192 {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if PROXY_SCHEMES.iter().any(|prefix| lower.starts_with(prefix)) {
            return Some(trimmed.to_string());
        }
        if (lower.starts_with("https://") || lower.starts_with("http://"))
            && !trimmed.chars().any(char::is_whitespace)
            && (lower.contains("/sub")
                || lower.contains("subscription")
                || lower.contains("token=")
                || lower.contains("clash")
                || lower.contains("config"))
        {
            return Some(trimmed.to_string());
        }
    }
    None
}

#[cfg(windows)]
fn read_clipboard_text_os() -> Option<String> {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::null_mut;

    const CF_UNICODETEXT: u32 = 13;
    const MAX_CHARS: usize = 65_536;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd_new_owner: *mut c_void) -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalSize(h_mem: *mut c_void) -> usize;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
    }

    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }

        let handle = GetClipboardData(CF_UNICODETEXT);
        let result = if !handle.is_null() {
            let max_u16 = (GlobalSize(handle) / size_of::<u16>()).min(MAX_CHARS);
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() && max_u16 > 0 {
                let mut len = 0usize;
                while len < max_u16 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let text = String::from_utf16_lossy(slice);
                GlobalUnlock(handle);
                let trimmed = text.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            } else {
                if !ptr.is_null() {
                    GlobalUnlock(handle);
                }
                None
            }
        } else {
            None
        };

        CloseClipboard();
        result
    }
}

#[cfg(not(windows))]
fn read_clipboard_text_os() -> Option<String> {
    None
}
