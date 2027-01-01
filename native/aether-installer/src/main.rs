#![windows_subsystem = "windows"]

mod installer;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;
use std::sync::{Arc, Mutex};

use installer::{
    can_write_dir, default_install_dir, detect_installed_location, detect_local_edition,
    schedule_self_delete, spawn_install, spawn_uninstall, Edition, InstallOptions, InstallPhase,
    InstallProgress, InstallScope, APP_VERSION, WM_INSTALL_PROGRESS,
};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
    GetDeviceCaps, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode,
    SetTextColor, UpdateWindow, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, DT_WORDBREAK, FF_DONTCARE, FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT,
    LOGPIXELSX, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassExW, SendMessageW,
    SetCursor, SetTimer, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HTCAPTION,
    IDC_ARROW, IDC_HAND, MSG, SM_CXSCREEN, SM_CYSCREEN, SW_MINIMIZE, SW_SHOW, WM_CLOSE, WM_CREATE,
    WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_NCLBUTTONDOWN,
    WM_PAINT, WM_TIMER, WNDCLASSEXW, WS_EX_APPWINDOW, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};

// ── Design Palette (Obsidian Aether) ─────────────────────────────────────────

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const C_BG: COLORREF = rgb(6, 6, 8);               // #060608
const C_PANEL: COLORREF = rgb(12, 12, 15);         // #0C0C0F
const C_CARD: COLORREF = rgb(15, 15, 19);          // #0F0F13
const C_CARD_HOVER: COLORREF = rgb(21, 21, 27);    // #15151B
const C_CARD_SEL: COLORREF = rgb(23, 23, 30);      // #17171E
const C_BADGE_BG: COLORREF = rgb(24, 24, 30);      // #18181E
const C_BADGE_SEL: COLORREF = rgb(34, 34, 42);     // #22222A
const C_BORDER: COLORREF = rgb(31, 31, 38);        // #1F1F26
const C_BORDER_HOVER: COLORREF = rgb(58, 58, 70);  // #3A3A46
const C_BORDER_SEL: COLORREF = rgb(244, 244, 246); // #F4F4F6
const C_TEXT: COLORREF = rgb(244, 244, 246);       // #F4F4F6
const C_TEXT_MUTED: COLORREF = rgb(155, 155, 166); // #9B9BA6
const C_TEXT_DIM: COLORREF = rgb(104, 104, 114);   // #686872
const C_BTN_BG: COLORREF = rgb(244, 244, 246);     // #F4F4F6
const C_BTN_HOVER: COLORREF = rgb(255, 255, 255);  // #FFFFFF
const C_BTN_TEXT: COLORREF = rgb(6, 6, 8);         // #060608
const C_SEC_BG: COLORREF = rgb(18, 18, 23);        // #121217
const C_SEC_HOVER: COLORREF = rgb(28, 28, 35);     // #1C1C23
const C_CLOSE_HOVER: COLORREF = rgb(44, 20, 24);   // #2C1418
const C_CLOSE_TXT: COLORREF = rgb(248, 113, 113);  // #F87171
const C_DANGER_BG: COLORREF = rgb(220, 62, 68);    // #DC3E44
const C_DANGER_HOVER: COLORREF = rgb(235, 76, 82); // #EB4C52
const C_ACCENT_OK: COLORREF = rgb(52, 211, 153);   // #34D399
const C_TRACK: COLORREF = rgb(28, 28, 34);         // #1C1C22

const LOGICAL_W: i32 = 680;
const LOGICAL_H: i32 = 520;
const TIMER_ANIM: usize = 1;

// ── UI State ─────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMode {
    Select,
    Progress,
    UninstallConfirm,
    UninstallProgress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    None,
    Header,
    Minimize,
    Close,
    Card(usize),
    ScopeToggle,
    ChkDesktop,
    ChkAutostart,
    ChkLaunch,
    PrimaryBtn,
    SecondaryBtn,
}

struct Fonts {
    brand: HFONT,
    title: HFONT,
    subtitle: HFONT,
    card_title: HFONT,
    card_sub: HFONT,
    body: HFONT,
    small: HFONT,
    label: HFONT,
    button: HFONT,
}

impl Fonts {
    fn create(dpi_scale: f32) -> Self {
        let mk = |logical_px: f32, weight: i32, face: &str| -> HFONT {
            let h = -((logical_px * dpi_scale).round() as i32);
            let face_w = wide(face);
            unsafe {
                CreateFontW(
                    h,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    OUT_DEFAULT_PRECIS as u32,
                    CLIP_DEFAULT_PRECIS as u32,
                    CLEARTYPE_QUALITY as u32,
                    (DEFAULT_PITCH | FF_DONTCARE) as u32,
                    face_w.as_ptr(),
                )
            }
        };
        let face = "Segoe UI Variable Display";
        let body_face = "Segoe UI Variable Text";
        Self {
            brand: mk(16.0, FW_SEMIBOLD as i32, face),
            title: mk(23.0, FW_SEMIBOLD as i32, face),
            subtitle: mk(13.0, FW_NORMAL as i32, body_face),
            card_title: mk(15.0, FW_SEMIBOLD as i32, face),
            card_sub: mk(11.5, FW_MEDIUM as i32, body_face),
            body: mk(12.0, FW_NORMAL as i32, body_face),
            small: mk(11.0, FW_MEDIUM as i32, body_face),
            label: mk(10.0, FW_BOLD as i32, body_face),
            button: mk(13.0, FW_SEMIBOLD as i32, body_face),
        }
    }

    fn destroy(&self) {
        unsafe {
            DeleteObject(self.brand);
            DeleteObject(self.title);
            DeleteObject(self.subtitle);
            DeleteObject(self.card_title);
            DeleteObject(self.card_sub);
            DeleteObject(self.body);
            DeleteObject(self.small);
            DeleteObject(self.label);
            DeleteObject(self.button);
        }
    }
}

struct AppState {
    hwnd: HWND,
    scale: f32,
    fonts: Fonts,
    view: ViewMode,
    edition: Edition,
    scope: InstallScope,
    install_dir: PathBuf,
    uninstall_dir: Option<PathBuf>,
    desktop_shortcut: bool,
    autostart: bool,
    launch_after: bool,
    hover: Hit,
    tracking_leave: bool,
    progress: Arc<Mutex<InstallProgress>>,
    local_ready: [bool; 3],
    pulse_tick: u32,
    inline_note: Option<String>,
}

impl AppState {
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }

    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        let l = self.s(x);
        let t = self.s(y);
        RECT {
            left: l,
            top: t,
            right: l + self.s(w),
            bottom: t + self.s(h),
        }
    }

    fn hit_test(&self, px: i32, py: i32) -> Hit {
        let in_r = |r: RECT| px >= r.left && px < r.right && py >= r.top && py < r.bottom;

        if in_r(self.rect(LOGICAL_W - 48, 0, 48, 48)) {
            return Hit::Close;
        }
        if in_r(self.rect(LOGICAL_W - 96, 0, 48, 48)) {
            return Hit::Minimize;
        }
        if in_r(self.rect(0, 0, LOGICAL_W, 52)) {
            return Hit::Header;
        }

        match self.view {
            ViewMode::Select => {
                for i in 0..3 {
                    let x = 32 + (i as i32) * (196 + 14);
                    if in_r(self.rect(x, 134, 196, 178)) {
                        return Hit::Card(i);
                    }
                }
                if in_r(self.rect(522, 338, 110, 28)) {
                    return Hit::ScopeToggle;
                }
                if in_r(self.rect(48, 388, 148, 28)) {
                    return Hit::ChkDesktop;
                }
                if in_r(self.rect(210, 388, 200, 28)) {
                    return Hit::ChkAutostart;
                }
                if in_r(self.rect(424, 388, 208, 28)) {
                    return Hit::ChkLaunch;
                }
                if in_r(self.rect(428, 448, 220, 44)) {
                    return Hit::PrimaryBtn;
                }
            }
            ViewMode::Progress | ViewMode::UninstallProgress => {
                let p = self.progress.lock().ok();
                let is_err = p.as_ref().is_some_and(|p| p.phase == InstallPhase::Error);
                let is_done = p.as_ref().is_some_and(|p| p.phase == InstallPhase::Done);
                drop(p);
                if is_done {
                    if in_r(self.rect(476, 448, 172, 44)) {
                        return Hit::PrimaryBtn;
                    }
                } else if is_err {
                    if in_r(self.rect(344, 448, 140, 44)) {
                        return Hit::SecondaryBtn;
                    }
                    if in_r(self.rect(498, 448, 150, 44)) {
                        return Hit::PrimaryBtn;
                    }
                }
            }
            ViewMode::UninstallConfirm => {
                if in_r(self.rect(344, 448, 140, 44)) {
                    return Hit::SecondaryBtn;
                }
                if in_r(self.rect(498, 448, 150, 44)) {
                    return Hit::PrimaryBtn;
                }
            }
        }
        Hit::None
    }

    fn start_install(&mut self) {
        self.inline_note = None;

        // If Machine scope isn't writable without elevation, relaunch elevated cleanly.
        if !can_write_dir(&self.install_dir) {
            if self.scope == InstallScope::Machine {
                if relaunch_elevated(self.edition, self.scope) {
                    unsafe { DestroyWindow(self.hwnd) };
                    return;
                }
                self.inline_note = Some(
                    "Administrator access declined — switched to Per-User.".to_string(),
                );
                self.scope = InstallScope::PerUser;
                self.install_dir = default_install_dir(InstallScope::PerUser);
                return;
            }
        }

        if let Ok(mut p) = self.progress.lock() {
            *p = InstallProgress {
                phase: InstallPhase::Checking,
                percent: 0.02,
                status: format!("Preparing {}...", self.edition.name()),
                detail: self.install_dir.display().to_string(),
                ..Default::default()
            };
        }
        self.view = ViewMode::Progress;
        self.hover = Hit::None;
        unsafe { SetTimer(self.hwnd, TIMER_ANIM, 45, None) };

        let opts = InstallOptions {
            edition: self.edition,
            install_dir: self.install_dir.clone(),
            desktop_shortcut: self.desktop_shortcut,
            autostart: self.autostart,
        };
        spawn_install(opts, Arc::clone(&self.progress), self.hwnd);
    }

    fn start_uninstall(&mut self) {
        let Some(dir) = self.uninstall_dir.clone() else {
            self.inline_note = Some("No existing Aether installation found.".to_string());
            return;
        };
        if let Ok(mut p) = self.progress.lock() {
            *p = InstallProgress {
                phase: InstallPhase::Removing,
                percent: 0.05,
                status: "Starting uninstall...".to_string(),
                detail: dir.display().to_string(),
                ..Default::default()
            };
        }
        self.view = ViewMode::UninstallProgress;
        self.hover = Hit::None;
        unsafe { SetTimer(self.hwnd, TIMER_ANIM, 45, None) };
        spawn_uninstall(dir, Arc::clone(&self.progress), self.hwnd);
    }
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn relaunch_elevated(edition: Edition, scope: InstallScope) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params = wide(&format!("--edition {} --scope {}", edition.id(), scope.id()));
    let rc = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            ptr::null(),
            SW_SHOW,
        )
    };
    (rc as isize) > 32
}

fn launch_app(path: &PathBuf) {
    let file = wide(&path.to_string_lossy());
    let wd = path
        .parent()
        .map(|p| wide(&p.to_string_lossy()))
        .unwrap_or_default();
    let wd_ptr = if wd.is_empty() {
        ptr::null()
    } else {
        wd.as_ptr()
    };
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            file.as_ptr(),
            ptr::null(),
            wd_ptr,
            SW_SHOW,
        );
    }
}

fn enable_dpi_awareness() {
    type SetCtx = unsafe extern "system" fn(isize) -> i32;
    let user32 = wide("user32.dll");
    unsafe {
        let hmod = GetModuleHandleW(user32.as_ptr());
        if !hmod.is_null() {
            if let Some(proc_addr) = GetProcAddress(hmod, b"SetProcessDpiAwarenessContext\0".as_ptr())
            {
                let f: SetCtx = std::mem::transmute(proc_addr);
                // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
                let _ = f(-4);
            }
        }
    }
}

fn get_system_scale(hwnd: HWND) -> f32 {
    unsafe {
        let hdc = windows_sys::Win32::Graphics::Gdi::GetDC(hwnd);
        let dpi = GetDeviceCaps(hdc, LOGPIXELSX as i32);
        windows_sys::Win32::Graphics::Gdi::ReleaseDC(hwnd, hdc);
        if dpi > 0 {
            (dpi as f32 / 96.0).clamp(1.0, 2.5)
        } else {
            1.0
        }
    }
}

// ── GDI Drawing Helpers ──────────────────────────────────────────────────────

unsafe fn fill_round_rect(
    hdc: HDC,
    r: RECT,
    radius: i32,
    fill: COLORREF,
    border: COLORREF,
    border_w: i32,
) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID as i32, border_w.max(1), border);
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn fill_solid_rect(hdc: HDC, r: RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, &r, brush);
    DeleteObject(brush);
}

unsafe fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF, width: i32) {
    let pen = CreatePen(PS_SOLID as i32, width.max(1), color);
    let old_p = SelectObject(hdc, pen);
    MoveToEx(hdc, x1, y1, ptr::null_mut());
    LineTo(hdc, x2, y2);
    SelectObject(hdc, old_p);
    DeleteObject(pen);
}

unsafe fn draw_circle(
    hdc: HDC,
    cx: i32,
    cy: i32,
    radius: i32,
    fill: COLORREF,
    border: COLORREF,
    border_w: i32,
) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID as i32, border_w.max(1), border);
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    Ellipse(hdc, cx - radius, cy - radius, cx + radius, cy + radius);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    mut r: RECT,
    font: HFONT,
    color: COLORREF,
    flags: u32,
) {
    let old_f = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    let w = wide(text);
    // Exclude null terminator from length.
    let len = w.len().saturating_sub(1) as i32;
    DrawTextW(hdc, w.as_ptr(), len, &mut r, flags | DT_NOPREFIX);
    SelectObject(hdc, old_f);
}

unsafe fn draw_header(hdc: HDC, st: &AppState) {
    // Minimal Aether diamond-ring logo mark + wordmark.
    let cx = st.s(38);
    let cy = st.s(26);
    draw_circle(hdc, cx, cy, st.s(7), C_BG, C_TEXT, st.s(2).max(1));
    draw_circle(hdc, cx, cy, st.s(2), C_TEXT, C_TEXT, 1);

    draw_text(
        hdc,
        "aether",
        st.rect(52, 0, 80, 52),
        st.fonts.brand,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Subtle version pill next to wordmark.
    let pill = st.rect(112, 16, 54, 20);
    fill_round_rect(hdc, pill, st.s(6), C_BADGE_BG, C_BORDER, 1);
    draw_text(
        hdc,
        &format!("v{APP_VERSION}"),
        pill,
        st.fonts.small,
        C_TEXT_DIM,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Minimize button.
    let min_r = st.rect(LOGICAL_W - 96, 0, 48, 48);
    if st.hover == Hit::Minimize {
        fill_solid_rect(hdc, min_r, C_CARD_HOVER);
    }
    let my = st.s(25);
    draw_line(
        hdc,
        st.s(LOGICAL_W - 78),
        my,
        st.s(LOGICAL_W - 66),
        my,
        if st.hover == Hit::Minimize {
            C_TEXT
        } else {
            C_TEXT_MUTED
        },
        st.s(1).max(1),
    );

    // Close button.
    let cls_r = st.rect(LOGICAL_W - 48, 0, 48, 48);
    if st.hover == Hit::Close {
        fill_solid_rect(hdc, cls_r, C_CLOSE_HOVER);
    }
    let cc = if st.hover == Hit::Close {
        C_CLOSE_TXT
    } else {
        C_TEXT_MUTED
    };
    let cw = st.s(5);
    let ccx = st.s(LOGICAL_W - 24);
    let ccy = st.s(24);
    draw_line(hdc, ccx - cw, ccy - cw, ccx + cw, ccy + cw, cc, st.s(1).max(1));
    draw_line(hdc, ccx + cw, ccy - cw, ccx - cw, ccy + cw, cc, st.s(1).max(1));

    // Hairline bottom divider under header.
    draw_line(hdc, st.s(1), st.s(52), st.s(LOGICAL_W - 1), st.s(52), C_BORDER, 1);
}

unsafe fn draw_checkbox(hdc: HDC, st: &AppState, x: i32, y: i32, w: i32, checked: bool, hovered: bool, label: &str) {
    let box_r = st.rect(x, y + 6, 16, 16);
    let fill = if checked { C_TEXT } else if hovered { C_CARD_HOVER } else { C_PANEL };
    let border = if checked { C_TEXT } else if hovered { C_BORDER_HOVER } else { C_BORDER };
    fill_round_rect(hdc, box_r, st.s(4), fill, border, 1);

    if checked {
        let bx = st.s(x);
        let by = st.s(y + 6);
        draw_line(hdc, bx + st.s(4), by + st.s(8), bx + st.s(7), by + st.s(11), C_BG, st.s(2).max(1));
        draw_line(hdc, bx + st.s(7), by + st.s(11), bx + st.s(12), by + st.s(5), C_BG, st.s(2).max(1));
    }

    draw_text(
        hdc,
        label,
        st.rect(x + 24, y, w - 24, 28),
        st.fonts.body,
        if checked || hovered { C_TEXT } else { C_TEXT_MUTED },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
}

unsafe fn draw_select_view(hdc: HDC, st: &AppState) {
    draw_text(
        hdc,
        "Choose your edition",
        st.rect(32, 68, 616, 30),
        st.fonts.title,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        "Three builds, one Headless Throne core. Switch anytime.",
        st.rect(32, 100, 616, 22),
        st.fonts.subtitle,
        C_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // 3 Edition Selector Cards.
    for (i, ed) in Edition::ALL.iter().enumerate() {
        let x = 32 + (i as i32) * (196 + 14);
        let selected = st.edition == *ed;
        let hovered = st.hover == Hit::Card(i);

        let fill = if selected {
            C_CARD_SEL
        } else if hovered {
            C_CARD_HOVER
        } else {
            C_CARD
        };
        let border = if selected {
            C_BORDER_SEL
        } else if hovered {
            C_BORDER_HOVER
        } else {
            C_BORDER
        };
        fill_round_rect(hdc, st.rect(x, 134, 196, 178), st.s(12), fill, border, 1);

        // Top-right selection indicator dot.
        let dx = st.s(x + 174);
        let dy = st.s(156);
        if selected {
            draw_circle(hdc, dx, dy, st.s(7), C_CARD_SEL, C_TEXT, 1);
            draw_circle(hdc, dx, dy, st.s(3), C_TEXT, C_TEXT, 1);
        } else {
            draw_circle(hdc, dx, dy, st.s(6), C_PANEL, if hovered { C_BORDER_HOVER } else { C_BORDER }, 1);
        }

        // Cached offline availability for zero I/O during paint.
        let local_ready = st.local_ready[i];

        // Edition title & engine subtitle.
        draw_text(
            hdc,
            ed.name(),
            st.rect(x + 16, 148, 146, 24),
            st.fonts.card_title,
            C_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            ed.subtitle(),
            st.rect(x + 16, 174, 164, 18),
            st.fonts.card_sub,
            if selected { C_TEXT_MUTED } else { C_TEXT_DIM },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Subtle divider.
        draw_line(
            hdc,
            st.s(x + 16),
            st.s(200),
            st.s(x + 180),
            st.s(200),
            C_BORDER,
            1,
        );

        // Description.
        draw_text(
            hdc,
            ed.description(),
            st.rect(x + 16, 210, 164, 52),
            st.fonts.body,
            if selected { C_TEXT } else { C_TEXT_MUTED },
            DT_LEFT | DT_WORDBREAK,
        );

        // Bottom RAM/perf badge.
        let badge_r = st.rect(x + 16, 272, 164, 24);
        fill_round_rect(
            hdc,
            badge_r,
            st.s(6),
            if selected { C_BADGE_SEL } else { C_BADGE_BG },
            if selected { C_BORDER_HOVER } else { C_BORDER },
            1,
        );
        draw_text(
            hdc,
            ed.badge(),
            badge_r,
            st.fonts.small,
            if local_ready && selected { C_ACCENT_OK } else { C_TEXT_MUTED },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    // Options panel.
    fill_round_rect(hdc, st.rect(32, 328, 616, 100), st.s(12), C_PANEL, C_BORDER, 1);

    // Row 1: Install Path + Per-User / Program Files toggle.
    draw_text(
        hdc,
        "INSTALL TO",
        st.rect(48, 341, 76, 22),
        st.fonts.label,
        C_TEXT_DIM,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let path_str = st.install_dir.to_string_lossy();
    draw_text(
        hdc,
        &path_str,
        st.rect(128, 338, 384, 28),
        st.fonts.body,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    let toggle_r = st.rect(522, 338, 110, 28);
    fill_round_rect(
        hdc,
        toggle_r,
        st.s(7),
        if st.hover == Hit::ScopeToggle {
            C_SEC_HOVER
        } else {
            C_SEC_BG
        },
        if st.hover == Hit::ScopeToggle {
            C_BORDER_HOVER
        } else {
            C_BORDER
        },
        1,
    );
    draw_text(
        hdc,
        st.scope.label(),
        toggle_r,
        st.fonts.small,
        C_TEXT,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Panel divider.
    draw_line(hdc, st.s(48), st.s(377), st.s(632), st.s(377), C_BORDER, 1);

    // Row 2: 3 Checkboxes.
    draw_checkbox(
        hdc,
        st,
        48,
        388,
        148,
        st.desktop_shortcut,
        st.hover == Hit::ChkDesktop,
        "Desktop shortcut",
    );
    draw_checkbox(
        hdc,
        st,
        210,
        388,
        200,
        st.autostart,
        st.hover == Hit::ChkAutostart,
        "Launch at Windows startup",
    );
    draw_checkbox(
        hdc,
        st,
        424,
        388,
        208,
        st.launch_after,
        st.hover == Hit::ChkLaunch,
        "Launch Aether after install",
    );

    // Action bar (left hint + right primary button).
    let hint = if let Some(ref note) = st.inline_note {
        (note.as_str(), C_CLOSE_TXT)
    } else if st.local_ready[Edition::ALL.iter().position(|e| *e == st.edition).unwrap_or(0)] {
        ("Local offline build detected · Ready to install", C_ACCENT_OK)
    } else {
        ("Downloads latest release from GitHub", C_TEXT_DIM)
    };
    draw_text(
        hdc,
        hint.0,
        st.rect(32, 448, 380, 44),
        st.fonts.body,
        hint.1,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    let btn_r = st.rect(428, 448, 220, 44);
    let btn_bg = if st.hover == Hit::PrimaryBtn {
        C_BTN_HOVER
    } else {
        C_BTN_BG
    };
    fill_round_rect(hdc, btn_r, st.s(10), btn_bg, btn_bg, 1);
    draw_text(
        hdc,
        &format!("Install {}", st.edition.name()),
        btn_r,
        st.fonts.button,
        C_BTN_TEXT,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

unsafe fn draw_progress_view(hdc: HDC, st: &AppState) {
    let snap = st
        .progress
        .lock()
        .map(|p| p.clone())
        .unwrap_or_default();

    let is_done = snap.phase == InstallPhase::Done;
    let is_err = snap.phase == InstallPhase::Error;
    let is_uninstall = st.view == ViewMode::UninstallProgress;

    let eyebrow = if is_uninstall {
        "UNINSTALLER"
    } else {
        st.edition.name()
    };
    draw_text(
        hdc,
        eyebrow,
        st.rect(32, 114, 616, 20),
        st.fonts.label,
        C_TEXT_DIM,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let heading = if is_done {
        if is_uninstall {
            "Aether removed"
        } else {
            "Installation complete"
        }
    } else if is_err {
        "Could not complete"
    } else {
        snap.phase.label()
    };
    draw_text(
        hdc,
        heading,
        st.rect(32, 138, 616, 36),
        st.fonts.title,
        if is_err {
            C_CLOSE_TXT
        } else if is_done {
            C_ACCENT_OK
        } else {
            C_TEXT
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Status card.
    fill_round_rect(hdc, st.rect(32, 198, 616, 178), st.s(14), C_PANEL, C_BORDER, 1);

    draw_text(
        hdc,
        &snap.status,
        st.rect(56, 224, 490, 26),
        st.fonts.card_title,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    if !is_err {
        let pct_txt = format!("{:.0}%", (snap.percent.clamp(0.0, 1.0)) * 100.0);
        draw_text(
            hdc,
            &pct_txt,
            st.rect(546, 224, 78, 26),
            st.fonts.card_title,
            if is_done { C_ACCENT_OK } else { C_TEXT },
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
    }

    // Progress bar track.
    let track = st.rect(56, 266, 568, 8);
    fill_round_rect(hdc, track, st.s(4), C_TRACK, C_TRACK, 1);

    let fill_color = if is_err {
        C_DANGER_BG
    } else if is_done {
        C_ACCENT_OK
    } else {
        C_TEXT
    };

    let fill_w = (568.0 * snap.percent.clamp(0.0, 1.0)).round() as i32;
    if fill_w > 6 {
        let bar = st.rect(56, 266, fill_w.min(568), 8);
        fill_round_rect(hdc, bar, st.s(4), fill_color, fill_color, 1);
    } else if !is_done && !is_err {
        // Subtle sliding shimmer bar while waiting for first byte.
        let travel = 468;
        let offset = ((st.pulse_tick as i32 * 8) % (travel * 2)) - travel;
        let pos = offset.unsigned_abs() as i32;
        let bar = st.rect(56 + pos, 266, 100, 8);
        fill_round_rect(hdc, bar, st.s(4), C_BORDER_HOVER, C_BORDER_HOVER, 1);
    }

    // Detail / Error message.
    let msg_text = if is_err {
        snap.error.as_deref().unwrap_or(&snap.detail)
    } else {
        &snap.detail
    };
    draw_text(
        hdc,
        msg_text,
        st.rect(56, 294, 568, 62),
        st.fonts.body,
        if is_err { C_CLOSE_TXT } else { C_TEXT_MUTED },
        DT_LEFT | DT_WORDBREAK,
    );

    // Bottom action bar.
    if is_done {
        let note = if !is_uninstall && st.launch_after {
            "Clicking Finish will launch Aether."
        } else {
            "All changes saved."
        };
        draw_text(
            hdc,
            note,
            st.rect(32, 448, 420, 44),
            st.fonts.body,
            C_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let btn_r = st.rect(476, 448, 172, 44);
        let bg = if st.hover == Hit::PrimaryBtn {
            C_BTN_HOVER
        } else {
            C_BTN_BG
        };
        fill_round_rect(hdc, btn_r, st.s(10), bg, bg, 1);
        draw_text(
            hdc,
            "Finish",
            btn_r,
            st.fonts.button,
            C_BTN_TEXT,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    } else if is_err {
        let back_r = st.rect(344, 448, 140, 44);
        fill_round_rect(
            hdc,
            back_r,
            st.s(10),
            if st.hover == Hit::SecondaryBtn {
                C_SEC_HOVER
            } else {
                C_SEC_BG
            },
            if st.hover == Hit::SecondaryBtn {
                C_BORDER_HOVER
            } else {
                C_BORDER
            },
            1,
        );
        draw_text(
            hdc,
            "Back",
            back_r,
            st.fonts.button,
            C_TEXT,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let close_r = st.rect(498, 448, 150, 44);
        let bg = if st.hover == Hit::PrimaryBtn {
            C_BTN_HOVER
        } else {
            C_BTN_BG
        };
        fill_round_rect(hdc, close_r, st.s(10), bg, bg, 1);
        draw_text(
            hdc,
            "Close",
            close_r,
            st.fonts.button,
            C_BTN_TEXT,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    } else {
        draw_text(
            hdc,
            "Please keep this window open until finished.",
            st.rect(32, 448, 480, 44),
            st.fonts.body,
            C_TEXT_DIM,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

unsafe fn draw_uninstall_confirm(hdc: HDC, st: &AppState) {
    draw_text(
        hdc,
        "UNINSTALLER",
        st.rect(32, 92, 616, 20),
        st.fonts.label,
        C_TEXT_DIM,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        "Uninstall Aether?",
        st.rect(32, 116, 616, 36),
        st.fonts.title,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        "This will cleanly remove application files, shortcuts, and Windows entries.",
        st.rect(32, 154, 616, 24),
        st.fonts.subtitle,
        C_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    fill_round_rect(hdc, st.rect(32, 202, 616, 160), st.s(14), C_PANEL, C_BORDER, 1);
    draw_text(
        hdc,
        "INSTALLATION DIRECTORY",
        st.rect(56, 224, 568, 18),
        st.fonts.label,
        C_TEXT_DIM,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let path_txt = st
        .uninstall_dir
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "No installation found".to_string());
    draw_text(
        hdc,
        &path_txt,
        st.rect(56, 246, 568, 28),
        st.fonts.card_title,
        if st.uninstall_dir.is_some() {
            C_TEXT
        } else {
            C_CLOSE_TXT
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    draw_line(hdc, st.s(56), st.s(288), st.s(624), st.s(288), C_BORDER, 1);
    draw_text(
        hdc,
        "Removes Desktop & Start Menu shortcuts, startup registration, and the Throne runtime folder inside the install directory.",
        st.rect(56, 302, 568, 44),
        st.fonts.body,
        C_TEXT_MUTED,
        DT_LEFT | DT_WORDBREAK,
    );

    if let Some(ref note) = st.inline_note {
        draw_text(
            hdc,
            note,
            st.rect(32, 448, 300, 44),
            st.fonts.body,
            C_CLOSE_TXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    let cancel_r = st.rect(344, 448, 140, 44);
    fill_round_rect(
        hdc,
        cancel_r,
        st.s(10),
        if st.hover == Hit::SecondaryBtn {
            C_SEC_HOVER
        } else {
            C_SEC_BG
        },
        if st.hover == Hit::SecondaryBtn {
            C_BORDER_HOVER
        } else {
            C_BORDER
        },
        1,
    );
    draw_text(
        hdc,
        "Cancel",
        cancel_r,
        st.fonts.button,
        C_TEXT,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let rm_r = st.rect(498, 448, 150, 44);
    let bg = if st.uninstall_dir.is_none() {
        C_TRACK
    } else if st.hover == Hit::PrimaryBtn {
        C_DANGER_HOVER
    } else {
        C_DANGER_BG
    };
    fill_round_rect(hdc, rm_r, st.s(10), bg, bg, 1);
    draw_text(
        hdc,
        "Uninstall",
        rm_r,
        st.fonts.button,
        if st.uninstall_dir.is_none() {
            C_TEXT_DIM
        } else {
            C_BTN_HOVER
        },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

unsafe fn paint(hwnd: HWND, st: &AppState) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;

    // Double-buffered backbuffer for zero flicker.
    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp);

    SetBkMode(mem_dc, TRANSPARENT as i32);
    fill_solid_rect(mem_dc, rc, C_BG);

    // Subtle crisp obsidian window border (matches Win11 DWMWCP_ROUND 8px radius).
    fill_round_rect(mem_dc, rc, st.s(8), C_BG, C_BORDER, 1);

    draw_header(mem_dc, st);

    match st.view {
        ViewMode::Select => draw_select_view(mem_dc, st),
        ViewMode::Progress | ViewMode::UninstallProgress => draw_progress_view(mem_dc, st),
        ViewMode::UninstallConfirm => draw_uninstall_confirm(mem_dc, st),
    }

    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp);
    DeleteDC(mem_dc);
    EndPaint(hwnd, &ps);
}

// ── Window Procedure ─────────────────────────────────────────────────────────

static mut APP_PTR: *mut AppState = ptr::null_mut();

fn mouse_xy(lparam: LPARAM) -> (i32, i32) {
    ((lparam & 0xFFFF) as i16 as i32, ((lparam >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            // Apply Windows 11 rounded corners, dark mode, and hairline border.
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark as *const _ as *const _,
                4,
            );
            let corner: i32 = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner as *const _ as *const _,
                4,
            );
            let border_col: COLORREF = C_BORDER;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                &border_col as *const _ as *const _,
                4,
            );
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            if !APP_PTR.is_null() {
                paint(hwnd, &*APP_PTR);
            }
            0
        }
        WM_MOUSEMOVE => {
            if !APP_PTR.is_null() {
                let st = &mut *APP_PTR;
                if !st.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    st.tracking_leave = true;
                }
                let (x, y) = mouse_xy(lparam);
                let hit = st.hit_test(x, y);
                let cursor_id = match hit {
                    Hit::None | Hit::Header => IDC_ARROW,
                    _ => IDC_HAND,
                };
                SetCursor(LoadCursorW(ptr::null_mut(), cursor_id));
                if hit != st.hover {
                    st.hover = hit;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if !APP_PTR.is_null() {
                let st = &mut *APP_PTR;
                st.tracking_leave = false;
                if st.hover != Hit::None {
                    st.hover = Hit::None;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            if !APP_PTR.is_null() {
                let st = &mut *APP_PTR;
                let (x, y) = mouse_xy(lparam);
                let hit = st.hit_test(x, y);
                match hit {
                    Hit::Header => {
                        ReleaseCapture();
                        SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                    }
                    Hit::Minimize => {
                        ShowWindow(hwnd, SW_MINIMIZE);
                    }
                    Hit::Close => {
                        DestroyWindow(hwnd);
                    }
                    Hit::Card(i) => {
                        st.edition = Edition::ALL[i];
                        st.inline_note = None;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    Hit::ScopeToggle => {
                        st.scope = st.scope.toggle();
                        st.install_dir = default_install_dir(st.scope);
                        st.inline_note = None;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    Hit::ChkDesktop => {
                        st.desktop_shortcut = !st.desktop_shortcut;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    Hit::ChkAutostart => {
                        st.autostart = !st.autostart;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    Hit::ChkLaunch => {
                        st.launch_after = !st.launch_after;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    Hit::PrimaryBtn => match st.view {
                        ViewMode::Select => {
                            st.start_install();
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                        ViewMode::UninstallConfirm => {
                            if st.uninstall_dir.is_some() {
                                st.start_uninstall();
                                InvalidateRect(hwnd, ptr::null(), 0);
                            }
                        }
                        ViewMode::Progress | ViewMode::UninstallProgress => {
                            let snap = st.progress.lock().map(|p| p.clone()).unwrap_or_default();
                            if snap.phase == InstallPhase::Done {
                                if st.view == ViewMode::Progress && st.launch_after {
                                    if let Some(ref exe) = snap.installed_exe {
                                        launch_app(exe);
                                    }
                                }
                                if let Some(ref dir) = snap.self_delete_dir {
                                    schedule_self_delete(dir);
                                }
                            }
                            DestroyWindow(hwnd);
                        }
                    },
                    Hit::SecondaryBtn => match st.view {
                        ViewMode::UninstallConfirm => {
                            DestroyWindow(hwnd);
                        }
                        ViewMode::Progress => {
                            st.view = ViewMode::Select;
                            st.hover = Hit::None;
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                        ViewMode::UninstallProgress => {
                            st.view = ViewMode::UninstallConfirm;
                            st.hover = Hit::None;
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                        ViewMode::Select => {}
                    },
                    Hit::None => {}
                }
            }
            0
        }
        WM_INSTALL_PROGRESS => {
            if !APP_PTR.is_null() {
                let st = &*APP_PTR;
                let done = st.progress.lock().is_ok_and(|p| p.finished);
                if done {
                    KillTimer(hwnd, TIMER_ANIM);
                }
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ANIM && !APP_PTR.is_null() {
                let st = &mut *APP_PTR;
                st.pulse_tick = st.pulse_tick.wrapping_add(1);
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE as usize {
                DestroyWindow(hwnd);
            } else if wparam == VK_RETURN as usize && !APP_PTR.is_null() {
                let st = &mut *APP_PTR;
                if st.view == ViewMode::Select {
                    st.start_install();
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_ANIM);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

struct CliArgs {
    uninstall: bool,
    edition: Edition,
    scope: InstallScope,
}

fn parse_args() -> CliArgs {
    let mut uninstall = false;
    let mut edition = Edition::Native;
    let mut scope = InstallScope::PerUser;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].to_ascii_lowercase().as_str() {
            "--uninstall" | "/uninstall" | "-u" => uninstall = true,
            "--edition" if i + 1 < args.len() => {
                if let Some(ed) = Edition::from_arg(&args[i + 1]) {
                    edition = ed;
                }
                i += 1;
            }
            "--scope" if i + 1 < args.len() => {
                if let Some(sc) = InstallScope::from_arg(&args[i + 1]) {
                    scope = sc;
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    CliArgs {
        uninstall,
        edition,
        scope,
    }
}

fn main() {
    enable_dpi_awareness();
    let cli = parse_args();

    unsafe {
        let hinstance = GetModuleHandleW(ptr::null());
        let class_name = wide("AetherSetupWindow");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let title = wide(if cli.uninstall {
            "Uninstall Aether"
        } else {
            "Aether Setup"
        });

        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            0,
            0,
            LOGICAL_W,
            LOGICAL_H,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }

        let scale = get_system_scale(hwnd);
        let win_w = (LOGICAL_W as f32 * scale).round() as i32;
        let win_h = (LOGICAL_H as f32 * scale).round() as i32;
        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let pos_x = ((sx - win_w) / 2).max(0);
        let pos_y = ((sy - win_h) / 2).max(0);
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
            hwnd,
            ptr::null_mut(),
            pos_x,
            pos_y,
            win_w,
            win_h,
            0,
        );

        let fonts = Fonts::create(scale);
        let view = if cli.uninstall {
            ViewMode::UninstallConfirm
        } else {
            ViewMode::Select
        };
        let uninstall_dir = if cli.uninstall {
            detect_installed_location()
        } else {
            None
        };

        let local_ready = [
            detect_local_edition(Edition::Web).is_some(),
            detect_local_edition(Edition::Native).is_some(),
            detect_local_edition(Edition::Lite).is_some(),
        ];

        let mut state = Box::new(AppState {
            hwnd,
            scale,
            fonts,
            view,
            edition: cli.edition,
            scope: cli.scope,
            install_dir: default_install_dir(cli.scope),
            uninstall_dir,
            desktop_shortcut: true,
            autostart: false,
            launch_after: true,
            hover: Hit::None,
            tracking_leave: false,
            progress: Arc::new(Mutex::new(InstallProgress::default())),
            local_ready,
            pulse_tick: 0,
            inline_note: None,
        });
        APP_PTR = state.as_mut();

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        state.fonts.destroy();
        APP_PTR = ptr::null_mut();
        drop(state);
    }
}
