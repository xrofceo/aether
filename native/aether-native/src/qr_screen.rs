//! Native Windows full-screen QR code capture and decoder for `aether-rust`.

use crate::share_bundle::{decode_share_bundle, ShareBundle};

#[derive(Debug, Clone)]
pub enum QrScanOutcome {
    Subscription { name: String, url: String },
    Profile { uri: String },
    Bundle(ShareBundle),
    NotFound,
    Error(String),
}

const SUB_PROTOCOLS: &[&str] = &["http://", "https://"];
const NODE_PROTOCOLS: &[&str] = &[
    "vless://",
    "vmess://",
    "trojan://",
    "ss://",
    "ssr://",
    "hy2://",
    "hysteria2://",
    "hysteria://",
    "tuic://",
    "wg://",
    "wireguard://",
    "naive+",
    "socks://",
    "socks5://",
];

pub fn derive_subscription_name(url: &str) -> String {
    let without_scheme = url
        .trim()
        .strip_prefix("https://")
        .or_else(|| url.trim().strip_prefix("http://"))
        .unwrap_or(url.trim());
    let host = without_scheme
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .trim_start_matches("www.")
        .trim();
    if host.is_empty() {
        "Subscription".to_string()
    } else {
        host.to_string()
    }
}

pub fn parse_qr_payload(raw: &str) -> QrScanOutcome {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();

    if let Some(bundle) = decode_share_bundle(trimmed) {
        return QrScanOutcome::Bundle(bundle);
    }

    if lower.starts_with("aether://") {
        if let Some((_, query)) = trimmed.split_once('?') {
            for pair in query.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    let kl = k.to_ascii_lowercase();
                    if kl == "url" || kl == "uri" {
                        let decoded = percent_decode(v);
                        if !decoded.is_empty() {
                            return parse_qr_payload(&decoded);
                        }
                    }
                }
            }
        }
    }

    if lower.starts_with("sub://") {
        if let Some(decoded) = decode_base64_str(&trimmed[6..]) {
            let dec_trim = decoded.trim();
            let dec_lower = dec_trim.to_ascii_lowercase();
            if SUB_PROTOCOLS.iter().any(|p| dec_lower.starts_with(p)) {
                return QrScanOutcome::Subscription {
                    name: derive_subscription_name(dec_trim),
                    url: dec_trim.to_string(),
                };
            }
        }
    }

    if SUB_PROTOCOLS.iter().any(|p| lower.starts_with(p)) {
        return QrScanOutcome::Subscription {
            name: derive_subscription_name(trimmed),
            url: trimmed.to_string(),
        };
    }

    if NODE_PROTOCOLS.iter().any(|p| lower.starts_with(p)) {
        return QrScanOutcome::Profile {
            uri: trimmed.to_string(),
        };
    }

    QrScanOutcome::Error(format!(
        "QR найден, но формат не поддерживается: {}",
        trimmed.chars().take(48).collect::<String>()
    ))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn decode_base64_str(input: &str) -> Option<String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
        .map(|b| match b {
            b'-' => b'+',
            b'_' => b'/',
            _ => b,
        })
        .collect();
    if clean.is_empty() {
        return None;
    }
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut i = 0;
    while i < clean.len() {
        let a = val(clean[i])?;
        let b = if i + 1 < clean.len() { val(clean[i + 1])? } else { 0 };
        let c = if i + 2 < clean.len() { val(clean[i + 2])? } else { 0 };
        let d = if i + 3 < clean.len() { val(clean[i + 3])? } else { 0 };
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xFF) as u8);
        if i + 2 < clean.len() {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if i + 3 < clean.len() {
            out.push((n & 0xFF) as u8);
        }
        i += 4;
    }
    String::from_utf8(out).ok()
}

fn decode_qr_from_luma(luma: &[u8], w: usize, h: usize) -> Option<String> {
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| luma[y * w + x]);
    for grid in img.detect_grids() {
        if let Ok((_meta, content)) = grid.decode() {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn decode_qr_tile(
    full_luma: &[u8],
    full_w: usize,
    full_h: usize,
    x0: usize,
    y0: usize,
    tw: usize,
    th: usize,
) -> Option<String> {
    let x0 = x0.min(full_w.saturating_sub(1));
    let y0 = y0.min(full_h.saturating_sub(1));
    let tw = tw.min(full_w - x0).max(1);
    let th = th.min(full_h - y0).max(1);

    let mut tile = Vec::with_capacity(tw * th);
    for y in y0..(y0 + th) {
        let start = y * full_w + x0;
        tile.extend_from_slice(&full_luma[start..start + tw]);
    }
    if let Some(found) = decode_qr_from_luma(&tile, tw, th) {
        return Some(found);
    }
    // Try inverted colors (dark-mode QR codes: white modules on black background).
    for px in &mut tile {
        *px = 255u8.saturating_sub(*px);
    }
    decode_qr_from_luma(&tile, tw, th)
}

fn decode_virtual_screen_luma(luma: &[u8], w: usize, h: usize) -> Option<String> {
    if w == 0 || h == 0 || luma.len() < w * h {
        return None;
    }

    // 1. Full desktop pass (normal + inverted).
    if let Some(hit) = decode_qr_from_luma(luma, w, h) {
        return Some(hit);
    }
    let inv: Vec<u8> = luma.iter().map(|&p| 255u8.saturating_sub(p)).collect();
    if let Some(hit) = decode_qr_from_luma(&inv, w, h) {
        return Some(hit);
    }
    drop(inv);

    // 2. Center crop & overlapping 2x2 quadrants for small QR codes on large displays.
    let cw = (w * 6) / 10;
    let ch = (h * 6) / 10;
    let tiles = [
        ((w - cw) / 2, (h - ch) / 2, cw, ch),
        (0, 0, (w * 55) / 100, (h * 55) / 100),
        ((w * 45) / 100, 0, (w * 55) / 100, (h * 55) / 100),
        (0, (h * 45) / 100, (w * 55) / 100, (h * 55) / 100),
        ((w * 45) / 100, (h * 45) / 100, (w * 55) / 100, (h * 55) / 100),
    ];
    for (x, y, tw, th) in tiles {
        if let Some(hit) = decode_qr_tile(luma, w, h, x, y, tw, th) {
            return Some(hit);
        }
    }

    None
}

#[cfg(windows)]
pub fn scan_screen_qr_blocking(hwnd_raw: isize) -> QrScanOutcome {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
        DIB_RGB_COLORS, RGBQUAD, SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SetForegroundWindow, ShowWindow, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOW,
    };

    let hwnd = hwnd_raw as HWND;
    let hid = !hwnd.is_null();
    if hid {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
        std::thread::sleep(std::time::Duration::from_millis(220));
    }

    let capture_res = unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

        if width <= 0 || height <= 0 {
            Err("Invalid virtual screen dimensions".to_string())
        } else {
            let w = width as usize;
            let h = height as usize;
            if w.saturating_mul(h).saturating_mul(4) > 160 * 1024 * 1024 {
                Err("Screen resolution exceeds QR capture limit".to_string())
            } else {
                let hdc_screen = GetDC(std::ptr::null_mut());
                if hdc_screen.is_null() {
                    Err("GetDC failed".to_string())
                } else {
                    let hdc_mem = CreateCompatibleDC(hdc_screen);
                    let hbmp = CreateCompatibleBitmap(hdc_screen, width, height);
                    if hdc_mem.is_null() || hbmp.is_null() {
                        if !hbmp.is_null() {
                            DeleteObject(hbmp);
                        }
                        if !hdc_mem.is_null() {
                            DeleteDC(hdc_mem);
                        }
                        ReleaseDC(std::ptr::null_mut(), hdc_screen);
                        Err("GDI bitmap creation failed".to_string())
                    } else {
                        let old_obj = SelectObject(hdc_mem, hbmp);
                        let ok = BitBlt(
                            hdc_mem,
                            0,
                            0,
                            width,
                            height,
                            hdc_screen,
                            vx,
                            vy,
                            SRCCOPY | CAPTUREBLT,
                        );
                        let mut res = Err("BitBlt failed".to_string());
                        if ok != 0 {
                            let mut bmi = BITMAPINFO {
                                bmiHeader: BITMAPINFOHEADER {
                                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                                    biWidth: width,
                                    biHeight: -height,
                                    biPlanes: 1,
                                    biBitCount: 32,
                                    biCompression: BI_RGB,
                                    biSizeImage: 0,
                                    biXPelsPerMeter: 0,
                                    biYPelsPerMeter: 0,
                                    biClrUsed: 0,
                                    biClrImportant: 0,
                                },
                                bmiColors: [RGBQUAD {
                                    rgbBlue: 0,
                                    rgbGreen: 0,
                                    rgbRed: 0,
                                    rgbReserved: 0,
                                }],
                            };
                            let mut bgra = vec![0u8; w * h * 4];
                            let lines = GetDIBits(
                                hdc_mem,
                                hbmp,
                                0,
                                height as u32,
                                bgra.as_mut_ptr() as *mut _,
                                &mut bmi,
                                DIB_RGB_COLORS,
                            );
                            if lines != 0 {
                                let mut luma = Vec::with_capacity(w * h);
                                for px in bgra.chunks_exact(4) {
                                    // Rec. 601 luminance from BGRA.
                                    let b = px[0] as u32;
                                    let g = px[1] as u32;
                                    let r = px[2] as u32;
                                    luma.push(((r * 299 + g * 587 + b * 114) / 1000) as u8);
                                }
                                res = Ok((luma, w, h));
                            }
                        }
                        SelectObject(hdc_mem, old_obj);
                        DeleteObject(hbmp);
                        DeleteDC(hdc_mem);
                        ReleaseDC(std::ptr::null_mut(), hdc_screen);
                        res
                    }
                }
            }
        }
    };

    if hid {
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        }
    }

    match capture_res {
        Ok((luma, w, h)) => match decode_virtual_screen_luma(&luma, w, h) {
            Some(payload) => parse_qr_payload(&payload),
            None => QrScanOutcome::NotFound,
        },
        Err(e) => QrScanOutcome::Error(e),
    }
}

#[cfg(not(windows))]
pub fn scan_screen_qr_blocking(_hwnd_raw: isize) -> QrScanOutcome {
    QrScanOutcome::Error("Screen QR scan is supported on Windows only".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_subscription_and_node_qr_payloads() {
        match parse_qr_payload("https://sub.example.com/api/v1/client?token=abc") {
            QrScanOutcome::Subscription { name, url } => {
                assert_eq!(name, "sub.example.com");
                assert!(url.starts_with("https://sub.example.com"));
            }
            other => panic!("expected subscription, got {other:?}"),
        }
        match parse_qr_payload("vless://uuid@host:443#Germany") {
            QrScanOutcome::Profile { uri } => assert!(uri.starts_with("vless://")),
            other => panic!("expected profile, got {other:?}"),
        }
        // sub://https://sub.example.com/feed
        match parse_qr_payload("sub://aHR0cHM6Ly9zdWIuZXhhbXBsZS5jb20vZmVlZA") {
            QrScanOutcome::Subscription { name, .. } => assert_eq!(name, "sub.example.com"),
            other => panic!("expected sub:// subscription, got {other:?}"),
        }
    }
}
