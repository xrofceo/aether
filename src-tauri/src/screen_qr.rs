use tauri::{AppHandle, Manager};

/// Captures the full virtual desktop (all monitors) as raw RGBA bytes for local QR decoding.
/// Binary layout: `[width: u32 LE][height: u32 LE][rgba pixels...]`.
/// Briefly hides the main window when `hide_window` is true so overlapping QR codes are uncovered.
#[tauri::command]
pub async fn capture_screen_rgba(
    app: AppHandle,
    hide_window: Option<bool>,
) -> Result<tauri::ipc::Response, String> {
    let should_hide = hide_window.unwrap_or(true);
    let main_window = app.get_webview_window("main");
    let was_visible = main_window
        .as_ref()
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    if should_hide && was_visible {
        if let Some(ref w) = main_window {
            let _ = w.hide();
        }
        // Let DWM finish composing underlying windows before reading the framebuffer.
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    let result = tokio::task::spawn_blocking(capture_virtual_screen_rgba_sync)
        .await
        .map_err(|e| format!("capture task failed: {e}"))?;

    if should_hide && was_visible {
        if let Some(ref w) = main_window {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }

    result.map(tauri::ipc::Response::new)
}

#[cfg(windows)]
fn capture_virtual_screen_rgba_sync() -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
        DIB_RGB_COLORS, RGBQUAD, SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

        if width <= 0 || height <= 0 {
            return Err("invalid virtual screen dimensions".to_string());
        }

        // Guard against extreme multi-monitor allocations.
        let w = width as usize;
        let h = height as usize;
        if w.saturating_mul(h).saturating_mul(4) > 160 * 1024 * 1024 {
            return Err("virtual screen resolution exceeds capture limit".to_string());
        }

        let hdc_screen = GetDC(std::ptr::null_mut());
        if hdc_screen.is_null() {
            return Err("GetDC failed".to_string());
        }

        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.is_null() {
            ReleaseDC(std::ptr::null_mut(), hdc_screen);
            return Err("CreateCompatibleDC failed".to_string());
        }

        let hbmp = CreateCompatibleBitmap(hdc_screen, width, height);
        if hbmp.is_null() {
            DeleteDC(hdc_mem);
            ReleaseDC(std::ptr::null_mut(), hdc_screen);
            return Err("CreateCompatibleBitmap failed".to_string());
        }

        let old_obj = SelectObject(hdc_mem, hbmp);
        let blt_ok = BitBlt(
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

        if blt_ok == 0 {
            SelectObject(hdc_mem, old_obj);
            DeleteObject(hbmp);
            DeleteDC(hdc_mem);
            ReleaseDC(std::ptr::null_mut(), hdc_screen);
            return Err("BitBlt failed".to_string());
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative height requests a top-down DIB matching Canvas ImageData.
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

        let pixel_bytes_len = w * h * 4;
        let mut out = vec![0u8; 8 + pixel_bytes_len];
        out[0..4].copy_from_slice(&(width as u32).to_le_bytes());
        out[4..8].copy_from_slice(&(height as u32).to_le_bytes());

        let scanlines = GetDIBits(
            hdc_mem,
            hbmp,
            0,
            height as u32,
            out[8..].as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS,
        );

        SelectObject(hdc_mem, old_obj);
        DeleteObject(hbmp);
        DeleteDC(hdc_mem);
        ReleaseDC(std::ptr::null_mut(), hdc_screen);

        if scanlines == 0 {
            return Err("GetDIBits failed".to_string());
        }

        // Convert BGRA -> RGBA and force opaque alpha for jsQR.
        for px in out[8..].chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }

        Ok(out)
    }
}

#[cfg(not(windows))]
fn capture_virtual_screen_rgba_sync() -> Result<Vec<u8>, String> {
    Err("screen QR capture is currently supported on Windows only".to_string())
}
