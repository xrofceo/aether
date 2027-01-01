#![windows_subsystem = "windows"]

use aether_core::{AetherEngine, EngineSnapshot, SimpleProfile};
use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use windows_sys::Win32::Foundation::{
    COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWCP_ROUND};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection,
    CreateFontW, CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse,
    EnumFontFamiliesExW, FillRect, GetTextExtentPoint32W, InvalidateRect, RoundRect,
    SelectObject, SetBkMode, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS,
    DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    FF_SWISS, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ, HPEN,
    LOGFONTW, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_NULL, PS_SOLID, SRCCOPY, TEXTMETRICW,
    TRANSPARENT,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, OpenClipboard,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
    GetMessageW, IsWindowVisible, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetForegroundWindow, SetTimer, ShowWindow,
    SystemParametersInfoW, TrackPopupMenu, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HICON,
    HTCAPTION, ICONINFO, ICON_BIG, ICON_SMALL, IDC_ARROW, IDC_HAND, MF_GRAYED, MF_SEPARATOR,
    MF_STRING, MSG, SPI_GETWORKAREA, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCLBUTTONDOWN, WM_PAINT, WM_RBUTTONUP, WM_SETICON, WM_TIMER, WNDCLASSEXW, WS_EX_APPWINDOW,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};

// ============================================================================
// Constants & Palette
// ============================================================================

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const LOGICAL_W: i32 = 380;
const LOGICAL_H: i32 = 560;

const TITLEBAR_H: i32 = 38;
const PAD_X: i32 = 16;

const HERO_Y: i32 = 52;
const HERO_H: i32 = 96;

const STATUS_STRIP_Y: i32 = 158;
const STATUS_STRIP_H: i32 = 30;

const NOTICE_Y: i32 = 190;
const NOTICE_H: i32 = 22;

const ACTION_Y: i32 = 218;
const ACTION_H: i32 = 34;
const ACTION_GAP: i32 = 6;

const LIST_HEADER_Y: i32 = 264;
const LIST_HEADER_H: i32 = 24;
const LIST_Y: i32 = LIST_HEADER_Y + LIST_HEADER_H;
const QUICK_H: i32 = 48;
const LIST_BOTTOM: i32 = LOGICAL_H - QUICK_H - 1;
const LIST_H: i32 = LIST_BOTTOM - LIST_Y;
const ROW_H: i32 = 38;

const COLOR_BG: COLORREF = rgb(6, 6, 8);
const COLOR_ELEVATED: COLORREF = rgb(13, 13, 18);
const COLOR_ELEVATED_HOVER: COLORREF = rgb(20, 20, 27);
const COLOR_ELEVATED_ACTIVE: COLORREF = rgb(22, 24, 32);
const COLOR_BADGE_BG: COLORREF = rgb(16, 16, 22);
const COLOR_HAIRLINE: COLORREF = rgb(28, 28, 34);
const COLOR_ACTIVE_RIM: COLORREF = rgb(82, 82, 96);
const COLOR_SCROLL_THUMB: COLORREF = rgb(52, 52, 64);

const COLOR_TEXT_PRIMARY: COLORREF = rgb(244, 244, 246);
const COLOR_TEXT_SECONDARY: COLORREF = rgb(154, 154, 164);
const COLOR_TEXT_MUTED: COLORREF = rgb(110, 110, 120);

const COLOR_EMERALD: COLORREF = rgb(78, 168, 133);
const COLOR_EMERALD_BG: COLORREF = rgb(16, 30, 26);
const COLOR_AMBER: COLORREF = rgb(196, 155, 95);
const COLOR_AMBER_BG: COLORREF = rgb(30, 25, 17);
const COLOR_CRIMSON: COLORREF = rgb(192, 108, 108);
const COLOR_CRIMSON_BG: COLORREF = rgb(36, 18, 20);
const COLOR_IDLE: COLORREF = rgb(94, 94, 104);

const WM_ENGINE_WAKE: u32 = WM_APP + 1;
const WM_TRAY_ICON: u32 = WM_APP + 2;
const WM_MOUSELEAVE: u32 = 0x02A3;

const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;

const TIMER_UPTIME: usize = 1;
const TRAY_ICON_ID: u32 = 1;
const CF_UNICODETEXT: u32 = 13;

const IDM_SHOW_HIDE: usize = 1001;
const IDM_TOGGLE_CONNECT: usize = 1002;
const IDM_AUTO_BEST: usize = 1003;
const IDM_QUIT: usize = 1004;

// ============================================================================
// Safe GDI RAII Wrappers
// ============================================================================

struct OwnedBrush(HBRUSH);
impl Drop for OwnedBrush {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}

struct OwnedPen(HPEN);
impl Drop for OwnedPen {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}

struct OwnedFont(HFONT);
impl Drop for OwnedFont {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}

struct OwnedBitmap(HBITMAP);
impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}

struct OwnedDc(HDC);
impl Drop for OwnedDc {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteDC(self.0);
            }
        }
    }
}

struct OwnedIcon(HICON);
impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DestroyIcon(self.0);
            }
        }
    }
}

struct SelectGuard {
    hdc: HDC,
    prev: HGDIOBJ,
}

impl SelectGuard {
    unsafe fn select(hdc: HDC, obj: HGDIOBJ) -> Self {
        let prev = SelectObject(hdc, obj);
        Self { hdc, prev }
    }
}

impl Drop for SelectGuard {
    fn drop(&mut self) {
        if !self.prev.is_null() {
            unsafe {
                SelectObject(self.hdc, self.prev);
            }
        }
    }
}

struct FontSet {
    title: OwnedFont,
    badge: OwnedFont,
    hero_state: OwnedFont,
    uptime: OwnedFont,
    body: OwnedFont,
    body_bold: OwnedFont,
    small: OwnedFont,
    micro: OwnedFont,
    icon_btn: OwnedFont,
}

impl FontSet {
    fn create(dpi: u32) -> Self {
        let family = if has_font_family("Segoe UI Variable Text") {
            "Segoe UI Variable Text"
        } else {
            "Segoe UI"
        };
        let display = if has_font_family("Segoe UI Variable Display") {
            "Segoe UI Variable Display"
        } else {
            family
        };

        Self {
            title: make_font(family, px(13, dpi), FW_SEMIBOLD as i32),
            badge: make_font(family, px(10, dpi), FW_MEDIUM as i32),
            hero_state: make_font(display, px(14, dpi), FW_SEMIBOLD as i32),
            uptime: make_font(display, px(28, dpi), FW_NORMAL as i32),
            body: make_font(family, px(12, dpi), FW_NORMAL as i32),
            body_bold: make_font(family, px(12, dpi), FW_SEMIBOLD as i32),
            small: make_font(family, px(11, dpi), FW_NORMAL as i32),
            micro: make_font(family, px(9, dpi), FW_SEMIBOLD as i32),
            icon_btn: make_font("Segoe UI", px(14, dpi), FW_NORMAL as i32),
        }
    }
}

fn px(logical: i32, dpi: u32) -> i32 {
    (((logical as i64 * dpi as i64) + 48) / 96) as i32
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn has_font_family(name: &str) -> bool {
    struct Probe {
        found: bool,
    }
    unsafe extern "system" fn callback(
        _lpelfe: *const LOGFONTW,
        _lpntme: *const TEXTMETRICW,
        _font_type: u32,
        lparam: LPARAM,
    ) -> i32 {
        let probe = &mut *(lparam as *mut Probe);
        probe.found = true;
        0
    }

    let mut lf: LOGFONTW = unsafe { zeroed() };
    lf.lfCharSet = DEFAULT_CHARSET as u8;
    let wide = to_wide(name);
    let len = wide.len().min(lf.lfFaceName.len());
    lf.lfFaceName[..len].copy_from_slice(&wide[..len]);

    let mut probe = Probe { found: false };
    unsafe {
        let hdc = CreateCompatibleDC(null_mut());
        if !hdc.is_null() {
            EnumFontFamiliesExW(
                hdc,
                &lf,
                Some(callback),
                &mut probe as *mut Probe as LPARAM,
                0,
            );
            DeleteDC(hdc);
        }
    }
    probe.found
}

fn make_font(family: &str, height_px: i32, weight: i32) -> OwnedFont {
    let mut lf: LOGFONTW = unsafe { zeroed() };
    lf.lfHeight = -height_px.max(8);
    lf.lfWeight = weight;
    lf.lfCharSet = DEFAULT_CHARSET as u8;
    lf.lfOutPrecision = OUT_DEFAULT_PRECIS as u8;
    lf.lfClipPrecision = CLIP_DEFAULT_PRECIS as u8;
    lf.lfQuality = CLEARTYPE_QUALITY as u8;
    lf.lfPitchAndFamily = (DEFAULT_PITCH | FF_SWISS) as u8;
    let wide = to_wide(family);
    let len = wide.len().min(lf.lfFaceName.len());
    lf.lfFaceName[..len].copy_from_slice(&wide[..len]);
    unsafe { OwnedFont(CreateFontW(
        lf.lfHeight,
        0,
        0,
        0,
        lf.lfWeight,
        0,
        0,
        0,
        lf.lfCharSet as u32,
        lf.lfOutPrecision as u32,
        lf.lfClipPrecision as u32,
        lf.lfQuality as u32,
        lf.lfPitchAndFamily as u32,
        lf.lfFaceName.as_ptr(),
    )) }
}

fn make_tray_icon(connected: bool) -> OwnedIcon {
    const SIZE: i32 = 32;
    let mut bmi: BITMAPINFO = unsafe { zeroed() };
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = SIZE;
    bmi.bmiHeader.biHeight = -SIZE;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits_ptr: *mut c_void = null_mut();
    let hbm_color = unsafe {
        CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits_ptr, null_mut(), 0)
    };
    if hbm_color.is_null() || bits_ptr.is_null() {
        if !hbm_color.is_null() {
            unsafe { DeleteObject(hbm_color) };
        }
        return OwnedIcon(null_mut());
    }
    let _color_guard = OwnedBitmap(hbm_color);

    let pixels =
        unsafe { std::slice::from_raw_parts_mut(bits_ptr as *mut u32, (SIZE * SIZE) as usize) };

    let accent_rgb: (f32, f32, f32) = if connected {
        (78.0, 168.0, 133.0)
    } else {
        (160.0, 160.0, 174.0)
    };

    for y in 0..SIZE {
        for x in 0..SIZE {
            let fx = (x as f32 + 0.5) - 16.0;
            let fy = (y as f32 + 0.5) - 16.0;
            let dist = (fx * fx + fy * fy).sqrt();

            // Outer obsidian circle with smooth alpha edge
            let circle_a = (15.5 - dist).clamp(0.0, 1.0);
            if circle_a <= 0.0 {
                pixels[(y * SIZE + x) as usize] = 0;
                continue;
            }

            let mut r = 10.0_f32;
            let mut g = 10.0_f32;
            let mut b = 14.0_f32;

            // Subtle rim ring
            let ring = (1.0 - (dist - 13.6).abs()).clamp(0.0, 1.0);
            let ring_mix = ring * if connected { 0.85 } else { 0.45 };
            r = r * (1.0 - ring_mix) + accent_rgb.0 * ring_mix;
            g = g * (1.0 - ring_mix) + accent_rgb.1 * ring_mix;
            b = b * (1.0 - ring_mix) + accent_rgb.2 * ring_mix;

            // Center minimal diamond glyph
            let manhattan = fx.abs() + fy.abs();
            let diamond_a = (8.0 - manhattan).clamp(0.0, 1.0)
                * ((manhattan - 4.2).clamp(0.0, 1.0));
            let core_dot = (3.0 - dist).clamp(0.0, 1.0);
            let glyph_mix = diamond_a.max(core_dot);

            r = r * (1.0 - glyph_mix) + accent_rgb.0 * glyph_mix;
            g = g * (1.0 - glyph_mix) + accent_rgb.1 * glyph_mix;
            b = b * (1.0 - glyph_mix) + accent_rgb.2 * glyph_mix;

            let a = (circle_a * 255.0).round() as u32;
            // Premultiplied BGRA
            let pr = ((r * circle_a).round() as u32).min(255);
            let pg = ((g * circle_a).round() as u32).min(255);
            let pb = ((b * circle_a).round() as u32).min(255);
            pixels[(y * SIZE + x) as usize] = (a << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }

    let mask_bits = [0u8; (SIZE * SIZE / 8) as usize];
    let hbm_mask = unsafe {
        windows_sys::Win32::Graphics::Gdi::CreateBitmap(
            SIZE,
            SIZE,
            1,
            1,
            mask_bits.as_ptr() as *const c_void,
        )
    };
    let _mask_guard = OwnedBitmap(hbm_mask);

    let info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    unsafe { OwnedIcon(CreateIconIndirect(&info)) }
}

// ============================================================================
// Hit Targets & State
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    None,
    Minimize,
    CloseToTray,
    TitleDrag,
    HeroConnect,
    ActionAutoBest,
    ActionTestPing,
    ActionRuBypass,
    ActionSysProxy,
    ActionTun,
    ServerRow(usize),
    QuickImport,
    QuickSync,
    QuickQuit,
}

struct AppState {
    dpi: u32,
    engine: AetherEngine,
    snap: EngineSnapshot,
    fonts: FontSet,
    icon_idle: OwnedIcon,
    icon_connected: OwnedIcon,
    tray_added: bool,
    tray_connected: bool,
    timer_running: bool,
    scroll_y: i32,
    hover: Hit,
    pressed: Hit,
    tracking_mouse: bool,
    local_notice: Option<String>,
    shut_down: bool,
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

impl AppState {
    fn r(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: px(x, self.dpi),
            top: px(y, self.dpi),
            right: px(x + w, self.dpi),
            bottom: px(y + h, self.dpi),
        }
    }

    fn max_scroll(&self) -> i32 {
        let content_h = (self.snap.profiles.len() as i32) * ROW_H;
        (content_h - LIST_H).max(0)
    }

    fn clamp_scroll(&mut self) {
        let max = self.max_scroll();
        self.scroll_y = self.scroll_y.clamp(0, max);
    }

    fn sync_from_engine(&mut self) -> (bool, bool, bool) {
        self.snap = self.engine.snapshot();
        if self.snap.notice.is_some() {
            self.local_notice = None;
        }
        self.clamp_scroll();
        let connected = self.snap.connection_state == "connected";
        let busy = self.snap.connection_state == "connecting"
            || self.snap.connection_state == "disconnecting";
        let need_timer = connected || busy;
        let need_tray_update = self.tray_added && self.tray_connected != connected;
        (need_timer, need_tray_update, connected)
    }

    fn action_rects(&self) -> [RECT; 5] {
        let total_w = LOGICAL_W - PAD_X * 2;
        let btn_w = (total_w - ACTION_GAP * 3) / 4;
        let x0 = PAD_X;
        let x1 = x0 + btn_w + ACTION_GAP;
        let x2 = x1 + btn_w + ACTION_GAP;
        let x3 = x2 + btn_w + ACTION_GAP;
        let rem_w = (LOGICAL_W - PAD_X) - x3;
        let half = rem_w / 2;
        [
            self.r(x0, ACTION_Y, btn_w, ACTION_H),
            self.r(x1, ACTION_Y, btn_w, ACTION_H),
            self.r(x2, ACTION_Y, btn_w, ACTION_H),
            self.r(x3, ACTION_Y, half, ACTION_H),
            self.r(x3 + half, ACTION_Y, rem_w - half, ACTION_H),
        ]
    }

    fn quick_rects(&self) -> [RECT; 3] {
        let y = LOGICAL_H - QUICK_H + 8;
        let h = QUICK_H - 16;
        let gap = 8;
        let x_import = PAD_X;
        let w_import = 166;
        let x_sync = x_import + w_import + gap;
        let w_sync = 104;
        let x_quit = x_sync + w_sync + gap;
        let w_quit = (LOGICAL_W - PAD_X) - x_quit;
        [
            self.r(x_import, y, w_import, h),
            self.r(x_sync, y, w_sync, h),
            self.r(x_quit, y, w_quit, h),
        ]
    }

    fn hit_test(&self, mx: i32, my: i32) -> Hit {
        let pt = POINT { x: mx, y: my };

        let min_rect = self.r(LOGICAL_W - 76, 0, 38, TITLEBAR_H);
        if pt_in_rect(&min_rect, pt) {
            return Hit::Minimize;
        }
        let close_rect = self.r(LOGICAL_W - 38, 0, 38, TITLEBAR_H);
        if pt_in_rect(&close_rect, pt) {
            return Hit::CloseToTray;
        }
        let title_rect = self.r(0, 0, LOGICAL_W, TITLEBAR_H);
        if pt_in_rect(&title_rect, pt) {
            return Hit::TitleDrag;
        }

        let hero_rect = self.r(PAD_X, HERO_Y, LOGICAL_W - PAD_X * 2, HERO_H);
        if pt_in_rect(&hero_rect, pt) {
            return Hit::HeroConnect;
        }

        let [ab, tp, ru, sp, tn] = self.action_rects();
        if pt_in_rect(&ab, pt) {
            return Hit::ActionAutoBest;
        }
        if pt_in_rect(&tp, pt) {
            return Hit::ActionTestPing;
        }
        if pt_in_rect(&ru, pt) {
            return Hit::ActionRuBypass;
        }
        if pt_in_rect(&sp, pt) {
            return Hit::ActionSysProxy;
        }
        if pt_in_rect(&tn, pt) {
            return Hit::ActionTun;
        }

        let list_rect = self.r(0, LIST_Y, LOGICAL_W, LIST_H);
        if pt_in_rect(&list_rect, pt) {
            let logical_y = (my as f32 * 96.0 / self.dpi as f32).round() as i32;
            let rel_y = logical_y - LIST_Y + self.scroll_y;
            if rel_y >= 0 {
                let idx = (rel_y / ROW_H) as usize;
                if idx < self.snap.profiles.len() {
                    return Hit::ServerRow(idx);
                }
            }
        }

        let [imp, sync, quit] = self.quick_rects();
        if pt_in_rect(&imp, pt) {
            return Hit::QuickImport;
        }
        if pt_in_rect(&sync, pt) {
            return Hit::QuickSync;
        }
        if pt_in_rect(&quit, pt) {
            return Hit::QuickQuit;
        }

        Hit::None
    }
}

fn pt_in_rect(r: &RECT, p: POINT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

// ============================================================================
// Drawing Helpers
// ============================================================================

fn fill_rect_color(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = OwnedBrush(unsafe { CreateSolidBrush(color) });
    unsafe { FillRect(hdc, rect, brush.0) };
}

fn draw_round_box(
    hdc: HDC,
    rect: &RECT,
    radius: i32,
    fill: COLORREF,
    border: Option<COLORREF>,
    border_w: i32,
) {
    let brush = OwnedBrush(unsafe { CreateSolidBrush(fill) });
    let pen = match border {
        Some(c) => OwnedPen(unsafe { CreatePen(PS_SOLID, border_w.max(1), c) }),
        None => OwnedPen(unsafe { CreatePen(PS_NULL, 0, 0) }),
    };
    unsafe {
        let _bg = SelectGuard::select(hdc, brush.0);
        let _pg = SelectGuard::select(hdc, pen.0);
        let diam = (radius * 2).max(2);
        RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, diam, diam);
    }
}

fn draw_dot(hdc: HDC, cx: i32, cy: i32, radius: i32, color: COLORREF) {
    let brush = OwnedBrush(unsafe { CreateSolidBrush(color) });
    let pen = OwnedPen(unsafe { CreatePen(PS_NULL, 0, 0) });
    unsafe {
        let _bg = SelectGuard::select(hdc, brush.0);
        let _pg = SelectGuard::select(hdc, pen.0);
        Ellipse(
            hdc,
            cx - radius,
            cy - radius,
            cx + radius + 1,
            cy + radius + 1,
        );
    }
}

fn draw_ring(hdc: HDC, cx: i32, cy: i32, radius: i32, border: COLORREF, width: i32, fill: COLORREF) {
    let brush = OwnedBrush(unsafe { CreateSolidBrush(fill) });
    let pen = OwnedPen(unsafe { CreatePen(PS_SOLID, width.max(1), border) });
    unsafe {
        let _bg = SelectGuard::select(hdc, brush.0);
        let _pg = SelectGuard::select(hdc, pen.0);
        Ellipse(hdc, cx - radius, cy - radius, cx + radius, cy + radius);
    }
}

fn draw_text(hdc: HDC, text: &str, rect: &RECT, font: HFONT, color: COLORREF, flags: u32) {
    let wide = to_wide(text);
    let len = wide.len().saturating_sub(1) as i32;
    if len <= 0 {
        return;
    }
    let mut rc = *rect;
    unsafe {
        let _fg = SelectGuard::select(hdc, font);
        SetTextColor(hdc, color);
        DrawTextW(hdc, wide.as_ptr(), len, &mut rc, flags | DT_NOPREFIX);
    }
}

/// Renders `HH:MM:SS` with fixed-width digit cells so uptime never jitters.
fn draw_tabular_clock(hdc: HDC, text: &str, left: i32, top: i32, height: i32, font: HFONT, color: COLORREF) {
    unsafe {
        let _fg = SelectGuard::select(hdc, font);
        SetTextColor(hdc, color);

        let mut digit_sz = SIZE { cx: 0, cy: 0 };
        let zero = ['0' as u16];
        GetTextExtentPoint32W(hdc, zero.as_ptr(), 1, &mut digit_sz);
        let mut colon_sz = SIZE { cx: 0, cy: 0 };
        let colon = [':' as u16];
        GetTextExtentPoint32W(hdc, colon.as_ptr(), 1, &mut colon_sz);

        let digit_w = digit_sz.cx.max(1);
        let colon_w = colon_sz.cx.max(4) + 2;

        let mut x = left;
        for ch in text.chars() {
            let cell_w = if ch == ':' { colon_w } else { digit_w };
            let mut rc = RECT {
                left: x,
                top,
                right: x + cell_w,
                bottom: top + height,
            };
            let buf = [ch as u16];
            DrawTextW(
                hdc,
                buf.as_ptr(),
                1,
                &mut rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            x += cell_w;
        }
    }
}

fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn format_speed(bps: u64) -> String {
    if bps >= 1024 * 1024 * 1024 {
        format!("{:.1} GB/s", bps as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bps >= 1024 * 1024 {
        format!("{:.1} MB/s", bps as f64 / (1024.0 * 1024.0))
    } else if bps >= 1024 {
        format!("{:.0} KB/s", bps as f64 / 1024.0)
    } else {
        format!("{bps} B/s")
    }
}

fn latency_color(ms: Option<i64>) -> COLORREF {
    match ms {
        Some(v) if v > 0 && v < 100 => COLOR_EMERALD,
        Some(v) if v > 0 && v < 250 => COLOR_AMBER,
        Some(v) if v >= 250 => COLOR_CRIMSON,
        _ => COLOR_IDLE,
    }
}

fn paint_scene(hdc: HDC, client_w: i32, client_h: i32, st: &AppState) {
    unsafe { SetBkMode(hdc, TRANSPARENT as i32) };

    // Full background fill
    let full = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    fill_rect_color(hdc, &full, COLOR_BG);

    // 1. Titlebar
    let tb = st.r(0, 0, LOGICAL_W, TITLEBAR_H);
    fill_rect_color(hdc, &tb, COLOR_ELEVATED);
    let tb_line = RECT {
        left: 0,
        top: px(TITLEBAR_H - 1, st.dpi),
        right: client_w,
        bottom: px(TITLEBAR_H, st.dpi),
    };
    fill_rect_color(hdc, &tb_line, COLOR_HAIRLINE);

    let state_dot_color = match st.snap.connection_state.as_str() {
        "connected" => COLOR_EMERALD,
        "connecting" | "disconnecting" => COLOR_AMBER,
        _ => {
            if st.snap.core_state == "failed" {
                COLOR_CRIMSON
            } else {
                COLOR_IDLE
            }
        }
    };
    draw_dot(
        hdc,
        px(PAD_X + 4, st.dpi),
        px(TITLEBAR_H / 2, st.dpi),
        px(3, st.dpi),
        state_dot_color,
    );

    let wordmark_rc = st.r(PAD_X + 14, 0, 90, TITLEBAR_H);
    draw_text(
        hdc,
        "aether lite",
        &wordmark_rc,
        st.fonts.title.0,
        COLOR_TEXT_PRIMARY,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Subtle `~10MB` badge
    let badge_rc = st.r(PAD_X + 94, 10, 48, 18);
    draw_round_box(
        hdc,
        &badge_rc,
        px(5, st.dpi),
        COLOR_BADGE_BG,
        Some(COLOR_HAIRLINE),
        1,
    );
    draw_text(
        hdc,
        "~10MB",
        &badge_rc,
        st.fonts.badge.0,
        COLOR_TEXT_MUTED,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Window controls: minimize & hide-to-tray
    let min_rc = st.r(LOGICAL_W - 76, 0, 38, TITLEBAR_H - 1);
    if st.hover == Hit::Minimize {
        fill_rect_color(hdc, &min_rc, COLOR_ELEVATED_HOVER);
    }
    draw_text(
        hdc,
        "—",
        &min_rc,
        st.fonts.small.0,
        if st.hover == Hit::Minimize {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_SECONDARY
        },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let close_rc = st.r(LOGICAL_W - 38, 0, 38, TITLEBAR_H - 1);
    if st.hover == Hit::CloseToTray {
        fill_rect_color(hdc, &close_rc, COLOR_CRIMSON_BG);
    }
    draw_text(
        hdc,
        "×",
        &close_rc,
        st.fonts.icon_btn.0,
        if st.hover == Hit::CloseToTray {
            COLOR_CRIMSON
        } else {
            COLOR_TEXT_SECONDARY
        },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // 2. Hero Connect Pill
    let hero_rc = st.r(PAD_X, HERO_Y, LOGICAL_W - PAD_X * 2, HERO_H);
    let is_connected = st.snap.connection_state == "connected";
    let is_busy = st.snap.connection_state == "connecting"
        || st.snap.connection_state == "disconnecting";
    let hero_hovered = st.hover == Hit::HeroConnect;

    let (hero_fill, hero_border, state_label, state_color) = if is_connected {
        (
            if hero_hovered {
                rgb(18, 32, 27)
            } else {
                COLOR_EMERALD_BG
            },
            COLOR_EMERALD,
            "Connected",
            COLOR_EMERALD,
        )
    } else if st.snap.connection_state == "connecting" {
        (
            COLOR_AMBER_BG,
            COLOR_AMBER,
            "Connecting...",
            COLOR_AMBER,
        )
    } else if st.snap.connection_state == "disconnecting" {
        (
            COLOR_AMBER_BG,
            COLOR_AMBER,
            "Disconnecting...",
            COLOR_AMBER,
        )
    } else {
        (
            if hero_hovered {
                COLOR_ELEVATED_HOVER
            } else {
                COLOR_ELEVATED
            },
            if hero_hovered {
                COLOR_ACTIVE_RIM
            } else {
                COLOR_HAIRLINE
            },
            "Disconnected",
            COLOR_TEXT_SECONDARY,
        )
    };

    draw_round_box(hdc, &hero_rc, px(14, st.dpi), hero_fill, Some(hero_border), 1);

    // Status dot + label inside hero
    draw_dot(
        hdc,
        px(PAD_X + 20, st.dpi),
        px(HERO_Y + 24, st.dpi),
        px(4, st.dpi),
        if is_connected {
            COLOR_EMERALD
        } else if is_busy {
            COLOR_AMBER
        } else {
            COLOR_IDLE
        },
    );
    let state_rc = st.r(PAD_X + 32, HERO_Y + 12, 180, 24);
    draw_text(
        hdc,
        state_label,
        &state_rc,
        st.fonts.hero_state.0,
        if is_connected {
            COLOR_TEXT_PRIMARY
        } else {
            state_color
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Minimal circular power emblem on the right side of the hero pill
    let emblem_cx = px(LOGICAL_W - PAD_X - 42, st.dpi);
    let emblem_cy = px(HERO_Y + HERO_H / 2, st.dpi);
    let emblem_r = px(23, st.dpi);
    draw_ring(
        hdc,
        emblem_cx,
        emblem_cy,
        emblem_r,
        if is_connected {
            COLOR_EMERALD
        } else if is_busy {
            COLOR_AMBER
        } else if hero_hovered {
            COLOR_ACTIVE_RIM
        } else {
            rgb(44, 44, 54)
        },
        px(1, st.dpi).max(1),
        COLOR_BG,
    );
    // Inner power dot/ring glyph
    let power_pen = OwnedPen(unsafe {
        CreatePen(
            PS_SOLID,
            px(2, st.dpi).max(2),
            if is_connected {
                COLOR_EMERALD
            } else if is_busy {
                COLOR_AMBER
            } else {
                COLOR_TEXT_PRIMARY
            },
        )
    });
    unsafe {
        let _pg = SelectGuard::select(hdc, power_pen.0);
        let ir = px(8, st.dpi);
        let _ = windows_sys::Win32::Graphics::Gdi::Arc(
            hdc,
            emblem_cx - ir,
            emblem_cy - ir,
            emblem_cx + ir,
            emblem_cy + ir,
            emblem_cx + px(5, st.dpi),
            emblem_cy - px(6, st.dpi),
            emblem_cx - px(5, st.dpi),
            emblem_cy - px(6, st.dpi),
        );
        let _ = windows_sys::Win32::Graphics::Gdi::MoveToEx(
            hdc,
            emblem_cx,
            emblem_cy - ir - px(2, st.dpi),
            null_mut(),
        );
        let _ = windows_sys::Win32::Graphics::Gdi::LineTo(hdc, emblem_cx, emblem_cy);
    }

    // Tabular uptime clock inside hero
    let uptime_str = format_uptime(if is_connected {
        st.snap.uptime_secs
    } else {
        0
    });
    draw_tabular_clock(
        hdc,
        &uptime_str,
        px(PAD_X + 18, st.dpi),
        px(HERO_Y + 42, st.dpi),
        px(36, st.dpi),
        st.fonts.uptime.0,
        if is_connected {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        },
    );

    // Subtle action hint inside bottom right of clock area
    let hint_text = if is_connected {
        "Click to disconnect"
    } else if st.snap.core_state == "starting" {
        "Starting core..."
    } else if st.snap.core_state == "failed" {
        "Core error"
    } else {
        "Click to connect"
    };
    let hint_rc = st.r(PAD_X + 18, HERO_Y + 75, 190, 16);
    draw_text(
        hdc,
        hint_text,
        &hint_rc,
        st.fonts.micro.0,
        if st.snap.core_state == "failed" && !is_connected {
            COLOR_CRIMSON
        } else {
            COLOR_TEXT_MUTED
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // 3. Active Node + Ping + Live Speed Strip
    let active_label = if !st.snap.active_profile_name.is_empty() {
        st.snap.active_profile_name.clone()
    } else if let Some(first) = st.snap.profiles.first() {
        first.name.clone()
    } else {
        "No node selected".to_string()
    };
    let ping_str = st
        .snap
        .active_latency_ms
        .filter(|&v| v > 0)
        .map(|v| format!("{v} ms"))
        .unwrap_or_else(|| "—".to_string());

    let node_rc = st.r(PAD_X, STATUS_STRIP_Y, 152, STATUS_STRIP_H);
    draw_text(
        hdc,
        &active_label,
        &node_rc,
        st.fonts.small.0,
        COLOR_TEXT_PRIMARY,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    let ping_rc = st.r(PAD_X + 154, STATUS_STRIP_Y, 48, STATUS_STRIP_H);
    draw_text(
        hdc,
        &ping_str,
        &ping_rc,
        st.fonts.micro.0,
        latency_color(st.snap.active_latency_ms),
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let speed_text = format!(
        "↓ {}  ↑ {}",
        format_speed(st.snap.down_bps),
        format_speed(st.snap.up_bps)
    );
    let speed_rc = st.r(PAD_X + 196, STATUS_STRIP_Y, LOGICAL_W - PAD_X * 2 - 196, STATUS_STRIP_H);
    draw_text(
        hdc,
        &speed_text,
        &speed_rc,
        st.fonts.micro.0,
        if is_connected {
            COLOR_TEXT_SECONDARY
        } else {
            COLOR_TEXT_MUTED
        },
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
    );

    // Notice line (fixed slot, zero layout shift)
    let notice_rc = st.r(PAD_X, NOTICE_Y, LOGICAL_W - PAD_X * 2, NOTICE_H);
    if let Some(msg) = st.snap.notice.as_deref().or(st.local_notice.as_deref()) {
        draw_text(
            hdc,
            msg,
            &notice_rc,
            st.fonts.micro.0,
            if st.snap.core_state == "failed" {
                COLOR_CRIMSON
            } else {
                COLOR_AMBER
            },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    } else if st.snap.testing_latency {
        draw_text(
            hdc,
            "Testing latency across servers...",
            &notice_rc,
            st.fonts.micro.0,
            COLOR_AMBER,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    } else {
        let mode_str = if st.snap.tun_enabled {
            "Mode: TUN · full device tunnel"
        } else if st.snap.sysproxy_enabled {
            "Mode: SYS · system proxy active"
        } else {
            "Mode: Idle"
        };
        draw_text(
            hdc,
            mode_str,
            &notice_rc,
            st.fonts.micro.0,
            COLOR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }

    // 4. Compact Action Strip
    let [ab_rc, tp_rc, ru_rc, sp_rc, tn_rc] = st.action_rects();
    let ping_label = if st.snap.testing_latency {
        "Testing..."
    } else {
        "Test Ping"
    };
    draw_chip_button(
        hdc,
        &ab_rc,
        "Auto Best",
        st.hover == Hit::ActionAutoBest,
        false,
        COLOR_TEXT_SECONDARY,
        st,
    );
    draw_chip_button(
        hdc,
        &tp_rc,
        ping_label,
        st.hover == Hit::ActionTestPing,
        st.snap.testing_latency,
        if st.snap.testing_latency {
            COLOR_AMBER
        } else {
            COLOR_TEXT_SECONDARY
        },
        st,
    );
    draw_chip_button(
        hdc,
        &ru_rc,
        "RU без VPN",
        st.hover == Hit::ActionRuBypass,
        false,
        COLOR_TEXT_SECONDARY,
        st,
    );

    // Split SYS / TUN toggle
    let sys_on = st.snap.sysproxy_enabled;
    let tun_on = st.snap.tun_enabled;
    draw_split_button(
        hdc,
        &sp_rc,
        "SYS",
        st.hover == Hit::ActionSysProxy,
        sys_on,
        st,
    );
    draw_split_button(
        hdc,
        &tn_rc,
        "TUN",
        st.hover == Hit::ActionTun,
        tun_on,
        st,
    );

    // 5. Scrollable Borderless Server List
    let div_top = RECT {
        left: 0,
        top: px(LIST_HEADER_Y - 2, st.dpi),
        right: client_w,
        bottom: px(LIST_HEADER_Y - 1, st.dpi),
    };
    fill_rect_color(hdc, &div_top, COLOR_HAIRLINE);

    let hdr_left = st.r(PAD_X, LIST_HEADER_Y, 160, LIST_HEADER_H);
    draw_text(
        hdc,
        "SERVERS",
        &hdr_left,
        st.fonts.micro.0,
        COLOR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let count_str = format!("{}", st.snap.profiles.len());
    let hdr_right = st.r(LOGICAL_W - PAD_X - 60, LIST_HEADER_Y, 60, LIST_HEADER_H);
    draw_text(
        hdc,
        &count_str,
        &hdr_right,
        st.fonts.micro.0,
        COLOR_TEXT_MUTED,
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
    );

    let list_clip = st.r(0, LIST_Y, LOGICAL_W, LIST_H);
    let saved = unsafe { windows_sys::Win32::Graphics::Gdi::SaveDC(hdc) };
    unsafe {
        windows_sys::Win32::Graphics::Gdi::IntersectClipRect(
            hdc,
            list_clip.left,
            list_clip.top,
            list_clip.right,
            list_clip.bottom,
        );
    }

    if st.snap.profiles.is_empty() {
        let empty_msg = if st.snap.core_state == "starting" {
            "Starting Aether core..."
        } else if let Some(ref err) = st.snap.core_error {
            err.as_str()
        } else {
            "No servers yet — click Import Clipboard"
        };
        let empty_rc = st.r(PAD_X + 12, LIST_Y + 48, LOGICAL_W - PAD_X * 2 - 24, 60);
        draw_text(
            hdc,
            empty_msg,
            &empty_rc,
            st.fonts.small.0,
            if st.snap.core_error.is_some() {
                COLOR_CRIMSON
            } else {
                COLOR_TEXT_MUTED
            },
            DT_CENTER | DT_VCENTER | windows_sys::Win32::Graphics::Gdi::DT_WORDBREAK,
        );
    } else {
        for (idx, profile) in st.snap.profiles.iter().enumerate() {
            let row_logical_y = LIST_Y + (idx as i32) * ROW_H - st.scroll_y;
            if row_logical_y + ROW_H < LIST_Y || row_logical_y > LIST_BOTTOM {
                continue;
            }
            paint_server_row(hdc, profile, idx, row_logical_y, st);
        }

        // Minimal scrollbar thumb
        let max_scroll = st.max_scroll();
        if max_scroll > 0 {
            let content_h = (st.snap.profiles.len() as i32) * ROW_H;
            let thumb_h = ((LIST_H * LIST_H) / content_h).max(24);
            let track_avail = LIST_H - thumb_h;
            let thumb_y = LIST_Y + (track_avail * st.scroll_y) / max_scroll;
            let thumb_rc = st.r(LOGICAL_W - 6, thumb_y + 2, 3, (thumb_h - 4).max(16));
            draw_round_box(hdc, &thumb_rc, px(2, st.dpi), COLOR_SCROLL_THUMB, None, 0);
        }
    }
    unsafe { windows_sys::Win32::Graphics::Gdi::RestoreDC(hdc, saved) };

    // 6. Bottom Quick Strip
    let bottom_y = LOGICAL_H - QUICK_H;
    let bottom_bg = RECT {
        left: 0,
        top: px(bottom_y, st.dpi),
        right: client_w,
        bottom: client_h,
    };
    fill_rect_color(hdc, &bottom_bg, COLOR_ELEVATED);
    let bottom_line = RECT {
        left: 0,
        top: px(bottom_y, st.dpi),
        right: client_w,
        bottom: px(bottom_y + 1, st.dpi),
    };
    fill_rect_color(hdc, &bottom_line, COLOR_HAIRLINE);

    let [imp_rc, sync_rc, quit_rc] = st.quick_rects();
    draw_chip_button(
        hdc,
        &imp_rc,
        "Import Clipboard",
        st.hover == Hit::QuickImport,
        false,
        COLOR_TEXT_PRIMARY,
        st,
    );
    draw_chip_button(
        hdc,
        &sync_rc,
        "Sync Subs",
        st.hover == Hit::QuickSync,
        false,
        COLOR_TEXT_SECONDARY,
        st,
    );
    draw_chip_button(
        hdc,
        &quit_rc,
        "Quit",
        st.hover == Hit::QuickQuit,
        false,
        if st.hover == Hit::QuickQuit {
            COLOR_CRIMSON
        } else {
            COLOR_TEXT_MUTED
        },
        st,
    );
}

fn paint_server_row(hdc: HDC, profile: &SimpleProfile, idx: usize, row_y: i32, st: &AppState) {
    let is_active = st.snap.active_profile_id == Some(profile.id);
    let is_connected_row = is_active && st.snap.connection_state == "connected";
    let is_hovered = st.hover == Hit::ServerRow(idx);

    let row_rc = st.r(8, row_y + 1, LOGICAL_W - 16, ROW_H - 2);
    if is_active {
        draw_round_box(
            hdc,
            &row_rc,
            px(7, st.dpi),
            if is_hovered {
                rgb(26, 28, 38)
            } else {
                COLOR_ELEVATED_ACTIVE
            },
            Some(if is_connected_row {
                COLOR_EMERALD
            } else {
                COLOR_ACTIVE_RIM
            }),
            1,
        );
    } else if is_hovered {
        draw_round_box(hdc, &row_rc, px(7, st.dpi), COLOR_ELEVATED_HOVER, None, 0);
    }

    // Status dot
    let dot_color = latency_color(profile.latency_ms);
    draw_dot(
        hdc,
        px(PAD_X + 6, st.dpi),
        px(row_y + ROW_H / 2, st.dpi),
        px(3, st.dpi),
        if is_connected_row {
            COLOR_EMERALD
        } else {
            dot_color
        },
    );

    // Name (never filter or hide any row — display verbatim)
    let name_rc = st.r(PAD_X + 18, row_y, 206, ROW_H);
    draw_text(
        hdc,
        &profile.name,
        &name_rc,
        if is_active {
            st.fonts.body_bold.0
        } else {
            st.fonts.body.0
        },
        if is_active || is_hovered {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_SECONDARY
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Protocol label
    let proto_rc = st.r(LOGICAL_W - PAD_X - 118, row_y, 68, ROW_H);
    draw_text(
        hdc,
        &profile.protocol,
        &proto_rc,
        st.fonts.micro.0,
        COLOR_TEXT_MUTED,
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Ping ms
    let ping_text = match profile.latency_ms {
        Some(ms) if ms > 0 => format!("{ms} ms"),
        _ => "—".to_string(),
    };
    let ping_rc = st.r(LOGICAL_W - PAD_X - 48, row_y, 44, ROW_H);
    draw_text(
        hdc,
        &ping_text,
        &ping_rc,
        st.fonts.micro.0,
        dot_color,
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
    );
}

fn draw_chip_button(
    hdc: HDC,
    rect: &RECT,
    label: &str,
    hovered: bool,
    active: bool,
    text_color: COLORREF,
    st: &AppState,
) {
    let fill = if active {
        COLOR_AMBER_BG
    } else if hovered {
        COLOR_ELEVATED_HOVER
    } else {
        COLOR_ELEVATED
    };
    let border = if active {
        COLOR_AMBER
    } else if hovered {
        COLOR_ACTIVE_RIM
    } else {
        COLOR_HAIRLINE
    };
    draw_round_box(hdc, rect, px(7, st.dpi), fill, Some(border), 1);
    draw_text(
        hdc,
        label,
        rect,
        st.fonts.micro.0,
        if hovered && !active {
            COLOR_TEXT_PRIMARY
        } else {
            text_color
        },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

fn draw_split_button(
    hdc: HDC,
    rect: &RECT,
    label: &str,
    hovered: bool,
    active: bool,
    st: &AppState,
) {
    let fill = if active {
        COLOR_EMERALD_BG
    } else if hovered {
        COLOR_ELEVATED_HOVER
    } else {
        COLOR_ELEVATED
    };
    let border = if active {
        COLOR_EMERALD
    } else if hovered {
        COLOR_ACTIVE_RIM
    } else {
        COLOR_HAIRLINE
    };
    draw_round_box(hdc, rect, px(5, st.dpi), fill, Some(border), 1);
    draw_text(
        hdc,
        label,
        rect,
        st.fonts.micro.0,
        if active {
            COLOR_EMERALD
        } else if hovered {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

// ============================================================================
// Clipboard & Tray Helpers
// ============================================================================

fn read_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let result = if !handle.is_null() {
            let max_u16 = (GlobalSize(handle) / size_of::<u16>()).min(65_536);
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

fn fill_tray_data(hwnd: HWND, icon: HICON, tip: &str) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_ICON;
    nid.hIcon = icon;
    let wide = to_wide(tip);
    let len = wide.len().min(nid.szTip.len());
    nid.szTip[..len].copy_from_slice(&wide[..len]);
    nid
}

fn add_tray_icon(hwnd: HWND, icon: HICON) -> bool {
    let nid = fill_tray_data(hwnd, icon, "Aether Lite");
    unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 }
}

fn update_tray_icon(hwnd: HWND, icon: HICON, connected: bool) {
    let tip = if connected {
        "Aether Lite — Connected"
    } else {
        "Aether Lite"
    };
    let nid = fill_tray_data(hwnd, icon, tip);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn toggle_window_visibility(hwnd: HWND) {
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            ShowWindow(hwnd, SW_HIDE);
        } else {
            ShowWindow(hwnd, SW_RESTORE);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        }
    }
}

fn show_tray_menu(hwnd: HWND, is_visible: bool, is_connected: bool, is_busy: bool) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let show_txt = to_wide(if is_visible { "Hide" } else { "Show" });
        let conn_txt = to_wide(if is_connected {
            "Disconnect"
        } else if is_busy {
            "Connecting..."
        } else {
            "Connect"
        });
        let best_txt = to_wide("Auto Best");
        let quit_txt = to_wide("Quit");

        AppendMenuW(menu, MF_STRING, IDM_SHOW_HIDE, show_txt.as_ptr());
        AppendMenuW(
            menu,
            MF_STRING | if is_busy { MF_GRAYED } else { 0 },
            IDM_TOGGLE_CONNECT,
            conn_txt.as_ptr(),
        );
        AppendMenuW(menu, MF_STRING, IDM_AUTO_BEST, best_txt.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, IDM_QUIT, quit_txt.as_ptr());

        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(menu);
    }
}

fn apply_dwm_frame(hwnd: HWND) {
    let corner_pref: u32 = DWMWCP_ROUND as u32;
    let border_color: COLORREF = COLOR_HAIRLINE;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_color as *const COLORREF as *const c_void,
            size_of::<COLORREF>() as u32,
        );
    }
}

fn sync_timer(hwnd: HWND, should_run: bool) {
    let mut changed = None;
    APP.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            if let Some(st) = slot.as_mut() {
                if st.timer_running != should_run {
                    st.timer_running = should_run;
                    changed = Some(should_run);
                }
            }
        }
    });
    if let Some(run) = changed {
        unsafe {
            if run {
                SetTimer(hwnd, TIMER_UPTIME, 1000, None);
            } else {
                KillTimer(hwnd, TIMER_UPTIME);
            }
        }
    }
}

fn handle_engine_wake(hwnd: HWND) {
    let mut timer_need = None;
    let mut tray_update = None;
    APP.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            if let Some(st) = slot.as_mut() {
                let (need_timer, need_tray, connected) = st.sync_from_engine();
                timer_need = Some(need_timer);
                if need_tray {
                    st.tray_connected = connected;
                    tray_update = Some((
                        if connected {
                            st.icon_connected.0
                        } else {
                            st.icon_idle.0
                        },
                        connected,
                    ));
                }
            }
        }
    });
    if let Some(run) = timer_need {
        sync_timer(hwnd, run);
    }
    if let Some((icon, connected)) = tray_update {
        update_tray_icon(hwnd, icon, connected);
    }
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}

fn execute_hit_action(hwnd: HWND, hit: Hit) {
    enum PostAction {
        None,
        Minimize,
        Hide,
        Quit,
        ImportClipboard,
    }

    let mut post = PostAction::None;
    let mut need_repaint = false;

    APP.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            if let Some(st) = slot.as_mut() {
                match hit {
                    Hit::Minimize => post = PostAction::Minimize,
                    Hit::CloseToTray => post = PostAction::Hide,
                    Hit::HeroConnect => {
                        st.local_notice = None;
                        st.engine.toggle_connection();
                        need_repaint = true;
                    }
                    Hit::ActionAutoBest => {
                        st.local_notice = None;
                        st.engine.auto_best();
                        need_repaint = true;
                    }
                    Hit::ActionTestPing => {
                        st.local_notice = None;
                        st.engine.test_latency();
                        need_repaint = true;
                    }
                    Hit::ActionRuBypass => {
                        st.local_notice = None;
                        st.engine.apply_ru_bypass();
                        need_repaint = true;
                    }
                    Hit::ActionSysProxy => {
                        st.local_notice = None;
                        st.engine.toggle_sysproxy();
                        need_repaint = true;
                    }
                    Hit::ActionTun => {
                        st.local_notice = None;
                        st.engine.toggle_tun();
                        need_repaint = true;
                    }
                    Hit::ServerRow(idx) => {
                        if let Some(p) = st.snap.profiles.get(idx) {
                            st.local_notice = None;
                            st.engine.connect_profile(p.id);
                            need_repaint = true;
                        }
                    }
                    Hit::QuickImport => post = PostAction::ImportClipboard,
                    Hit::QuickSync => {
                        st.local_notice = None;
                        st.engine.sync_subscriptions();
                        need_repaint = true;
                    }
                    Hit::QuickQuit => post = PostAction::Quit,
                    Hit::None | Hit::TitleDrag => {}
                }
            }
        }
    });

    match post {
        PostAction::Minimize => unsafe {
            ShowWindow(hwnd, SW_MINIMIZE);
        },
        PostAction::Hide => unsafe {
            ShowWindow(hwnd, SW_HIDE);
        },
        PostAction::Quit => unsafe {
            DestroyWindow(hwnd);
        },
        PostAction::ImportClipboard => {
            let text = read_clipboard_text(hwnd);
            APP.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        match text {
                            Some(uri) => {
                                st.local_notice = None;
                                st.engine.import_uri(uri);
                            }
                            None => {
                                st.local_notice =
                                    Some("Clipboard is empty — copy a URI or URL first.".into());
                            }
                        }
                    }
                }
            });
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        PostAction::None => {
            if need_repaint {
                unsafe {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
        }
    }
}

fn shutdown_cleanly(hwnd: HWND) {
    let mut engine_to_stop = None;
    let mut had_tray = false;
    let mut had_timer = false;
    APP.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            if let Some(st) = slot.as_mut() {
                if !st.shut_down {
                    st.shut_down = true;
                    had_tray = st.tray_added;
                    st.tray_added = false;
                    had_timer = st.timer_running;
                    st.timer_running = false;
                    engine_to_stop = Some(st.engine.clone());
                }
            }
        }
    });
    if had_timer {
        unsafe {
            KillTimer(hwnd, TIMER_UPTIME);
        }
    }
    if had_tray {
        remove_tray_icon(hwnd);
    }
    if let Some(engine) = engine_to_stop {
        engine.shutdown();
    }
    APP.with(|cell| {
        let _ = cell.borrow_mut().take();
    });
}

// ============================================================================
// Window Procedure
// ============================================================================

fn lo_word_signed(v: isize) -> i32 {
    (v & 0xFFFF) as u16 as i16 as i32
}

fn hi_word_signed(v: isize) -> i32 {
    ((v >> 16) & 0xFFFF) as u16 as i16 as i32
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            apply_dwm_frame(hwnd);

            let dpi = {
                let d = GetDpiForWindow(hwnd);
                if d == 0 { 96 } else { d }
            };

            let engine = AetherEngine::with_edition("lite");
            let hwnd_val = hwnd as isize;
            engine.set_wake_callback(Arc::new(move || {
                PostMessageW(hwnd_val as HWND, WM_ENGINE_WAKE, 0, 0);
            }));

            let icon_idle = make_tray_icon(false);
            let icon_connected = make_tray_icon(true);
            if !icon_idle.0.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon_idle.0 as isize);
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icon_idle.0 as isize);
            }
            let tray_added = add_tray_icon(hwnd, icon_idle.0);

            let snap = engine.snapshot();
            let state = AppState {
                dpi,
                engine: engine.clone(),
                snap,
                fonts: FontSet::create(dpi),
                icon_idle,
                icon_connected,
                tray_added,
                tray_connected: false,
                timer_running: false,
                scroll_y: 0,
                hover: Hit::None,
                pressed: Hit::None,
                tracking_mouse: false,
                local_notice: None,
                shut_down: false,
            };

            APP.with(|cell| {
                *cell.borrow_mut() = Some(state);
            });

            engine.start_background();
            0
        }

        WM_ERASEBKGND => 1,

        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc_screen = BeginPaint(hwnd, &mut ps);
            if !hdc_screen.is_null() {
                let mut client: RECT = zeroed();
                GetClientRect(hwnd, &mut client);
                let w = (client.right - client.left).max(1);
                let h = (client.bottom - client.top).max(1);

                let mem_dc = OwnedDc(CreateCompatibleDC(hdc_screen));
                let mem_bmp = OwnedBitmap(CreateCompatibleBitmap(hdc_screen, w, h));
                if !mem_dc.0.is_null() && !mem_bmp.0.is_null() {
                    let _bmp_guard = SelectGuard::select(mem_dc.0, mem_bmp.0);
                    APP.with(|cell| {
                        if let Ok(slot) = cell.try_borrow() {
                            if let Some(st) = slot.as_ref() {
                                paint_scene(mem_dc.0, w, h, st);
                            }
                        }
                    });
                    BitBlt(hdc_screen, 0, 0, w, h, mem_dc.0, 0, 0, SRCCOPY);
                }
            }
            windows_sys::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
            0
        }

        WM_ENGINE_WAKE => {
            handle_engine_wake(hwnd);
            0
        }

        WM_TIMER => {
            if wparam == TIMER_UPTIME {
                let mut repaint = false;
                APP.with(|cell| {
                    if let Ok(mut slot) = cell.try_borrow_mut() {
                        if let Some(st) = slot.as_mut() {
                            if st.snap.connection_state == "connected" {
                                st.snap.uptime_secs = st.snap.uptime_secs.saturating_add(1);
                                repaint = true;
                            }
                        }
                    }
                });
                if repaint {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }

        WM_MOUSEMOVE => {
            let x = lo_word_signed(lparam);
            let y = hi_word_signed(lparam);
            let mut changed = false;
            let mut need_track = false;
            let mut is_interactive = false;

            APP.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        if !st.tracking_mouse {
                            st.tracking_mouse = true;
                            need_track = true;
                        }
                        let new_hover = st.hit_test(x, y);
                        is_interactive = !matches!(new_hover, Hit::None | Hit::TitleDrag);
                        if new_hover != st.hover {
                            st.hover = new_hover;
                            changed = true;
                        }
                    }
                }
            });

            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }

            let cursor = LoadCursorW(null_mut(), if is_interactive { IDC_HAND } else { IDC_ARROW });
            windows_sys::Win32::UI::WindowsAndMessaging::SetCursor(cursor);

            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }

        WM_MOUSELEAVE => {
            let mut changed = false;
            APP.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        st.tracking_mouse = false;
                        if st.hover != Hit::None {
                            st.hover = Hit::None;
                            changed = true;
                        }
                        st.pressed = Hit::None;
                    }
                }
            });
            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }

        WM_LBUTTONDOWN => {
            let x = lo_word_signed(lparam);
            let y = hi_word_signed(lparam);
            let mut hit = Hit::None;
            APP.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        hit = st.hit_test(x, y);
                        st.pressed = hit;
                    }
                }
            });

            if hit == Hit::TitleDrag {
                ReleaseCapture();
                SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
            }
            0
        }

        WM_LBUTTONUP => {
            let x = lo_word_signed(lparam);
            let y = hi_word_signed(lparam);
            let mut fire = Hit::None;
            APP.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        let up_hit = st.hit_test(x, y);
                        if up_hit == st.pressed && !matches!(up_hit, Hit::None | Hit::TitleDrag) {
                            fire = up_hit;
                        }
                        st.pressed = Hit::None;
                    }
                }
            });

            if fire != Hit::None {
                execute_hit_action(hwnd, fire);
            }
            0
        }

        WM_MOUSEWHEEL => {
            let delta = hi_word_signed(wparam as isize);
            let mut scrolled = false;
            APP.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        let old = st.scroll_y;
                        let step = -((delta as f32 / 120.0) * 44.0).round() as i32;
                        st.scroll_y = (st.scroll_y + step).clamp(0, st.max_scroll());
                        scrolled = st.scroll_y != old;
                    }
                }
            });
            if scrolled {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }

        WM_TRAY_ICON => {
            let event = (lparam & 0xFFFF) as u32;
            match event {
                WM_LBUTTONUP => {
                    toggle_window_visibility(hwnd);
                }
                WM_RBUTTONUP => {
                    let is_visible = IsWindowVisible(hwnd) != 0;
                    let mut is_connected = false;
                    let mut is_busy = false;
                    APP.with(|cell| {
                        if let Ok(slot) = cell.try_borrow() {
                            if let Some(st) = slot.as_ref() {
                                is_connected = st.snap.connection_state == "connected";
                                is_busy = st.snap.connection_state == "connecting"
                                    || st.snap.connection_state == "disconnecting";
                            }
                        }
                    });
                    show_tray_menu(hwnd, is_visible, is_connected, is_busy);
                }
                _ => {}
            }
            0
        }

        WM_COMMAND => {
            let cmd = wparam & 0xFFFF;
            match cmd {
                IDM_SHOW_HIDE => toggle_window_visibility(hwnd),
                IDM_TOGGLE_CONNECT => {
                    APP.with(|cell| {
                        if let Ok(slot) = cell.try_borrow() {
                            if let Some(st) = slot.as_ref() {
                                st.engine.toggle_connection();
                            }
                        }
                    });
                }
                IDM_AUTO_BEST => {
                    APP.with(|cell| {
                        if let Ok(slot) = cell.try_borrow() {
                            if let Some(st) = slot.as_ref() {
                                st.engine.auto_best();
                            }
                        }
                    });
                }
                IDM_QUIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }

        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            let suggested = lparam as *const RECT;
            if new_dpi > 0 {
                APP.with(|cell| {
                    if let Ok(mut slot) = cell.try_borrow_mut() {
                        if let Some(st) = slot.as_mut() {
                            st.dpi = new_dpi;
                            st.fonts = FontSet::create(new_dpi);
                        }
                    }
                });
            }
            if !suggested.is_null() {
                let rc = *suggested;
                windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
                    hwnd,
                    null_mut(),
                    rc.left,
                    rc.top,
                    rc.right - rc.left,
                    rc.bottom - rc.top,
                    windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                        | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                );
            }
            InvalidateRect(hwnd, null(), 0);
            0
        }

        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }

        WM_DESTROY => {
            shutdown_cleanly(hwnd);
            PostQuitMessage(0);
            0
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hinstance = GetModuleHandleW(null());
        let class_name = to_wide("AetherLiteWindowClass");

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };

        if RegisterClassExW(&wc) == 0 {
            return;
        }

        // Compute centered coordinates on primary work area
        let mut work: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut c_void, 0);
        let init_dpi = windows_sys::Win32::UI::HiDpi::GetDpiForSystem();
        let dpi = if init_dpi == 0 { 96 } else { init_dpi };
        let win_w = px(LOGICAL_W, dpi);
        let win_h = px(LOGICAL_H, dpi);
        let x = work.left + ((work.right - work.left) - win_w) / 2;
        let y = work.top + ((work.bottom - work.top) - win_h) / 2;

        let title = to_wide("Aether Lite");
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
            x,
            y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }

        ShowWindow(hwnd, SW_SHOW);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
