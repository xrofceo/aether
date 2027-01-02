//! Windows `.exe` icon extraction and caching for process rows in Поток.
//!
//! Uses `CreateToolhelp32Snapshot` / `QueryFullProcessImageNameW` (throttled to
//! at most one refresh every 3 seconds) to resolve running executable paths,
//! extracts small shell icons via `SHGetFileInfoW` (with `ExtractIconExW`
//! fallback), renders them into a 32x32 top-down DIB with proper alpha
//! handling, and uploads them as linear-filtered `egui::TextureHandle`s.

use eframe::egui;
use std::collections::HashMap;
use std::time::Instant;

/// Caches resolved process paths and extracted `egui` icon textures.
pub struct AppIconCache {
    textures: HashMap<String, Option<egui::TextureHandle>>,
    #[allow(dead_code)]
    path_cache: HashMap<String, String>,
    #[allow(dead_code)]
    last_scan: Option<Instant>,
}

impl Default for AppIconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl AppIconCache {
    /// Creates an empty icon cache.
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
            path_cache: HashMap::new(),
            last_scan: None,
        }
    }

    /// Returns a cached texture for `process_label_or_exe`, loading it on first lookup.
    ///
    /// Returns `None` on non-Windows platforms or when no executable/icon can be resolved.
    #[cfg(windows)]
    pub fn get_or_load(
        &mut self,
        ctx: &egui::Context,
        process_label_or_exe: &str,
    ) -> Option<&egui::TextureHandle> {
        let key = normalize_cache_key(process_label_or_exe);
        if key.is_empty() {
            return None;
        }

        if !self.textures.contains_key(&key) {
            let resolved_path = self.resolve_exe_path(process_label_or_exe, &key);
            let texture = resolved_path
                .as_deref()
                .and_then(extract_icon_rgba)
                .map(|(size, rgba)| {
                    let img = egui::ColorImage::from_rgba_unmultiplied([size, size], &rgba);
                    ctx.load_texture(format!("aether_app_icon_{key}"), img, egui::TextureOptions::LINEAR)
                });
            self.textures.insert(key.clone(), texture);
        }

        self.textures.get(&key).and_then(Option::as_ref)
    }

    #[cfg(not(windows))]
    pub fn get_or_load(
        &mut self,
        _ctx: &egui::Context,
        _process_label_or_exe: &str,
    ) -> Option<&egui::TextureHandle> {
        None
    }

    #[cfg(windows)]
    fn resolve_exe_path(&mut self, raw: &str, key: &str) -> Option<String> {
        let trimmed = raw.trim().trim_matches('"');
        if !trimmed.is_empty() && std::path::Path::new(trimmed).is_file() {
            return Some(trimmed.to_string());
        }

        let target_exe = if key.ends_with(".exe") {
            key.to_string()
        } else {
            format!("{key}.exe")
        };

        if let Some(cached) = self.path_cache.get(&target_exe) {
            return Some(cached.clone());
        }

        let should_scan = self
            .last_scan
            .map(|t| t.elapsed() >= std::time::Duration::from_secs(3))
            .unwrap_or(true);
        if should_scan {
            self.refresh_process_paths();
        }

        self.path_cache.get(&target_exe).cloned()
    }

    #[cfg(windows)]
    fn refresh_process_paths(&mut self) {
        self.last_scan = Some(Instant::now());
        win::collect_running_process_paths(&mut self.path_cache);
    }
}

/// Normalizes a process label or file path into a stable lowercase lookup key.
#[cfg_attr(not(windows), allow(dead_code))]
fn normalize_cache_key(input: &str) -> String {
    let trimmed = input.trim().trim_matches('"');
    if trimmed.is_empty() {
        return String::new();
    }
    let base = trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed)
        .trim();
    base.to_ascii_lowercase()
}

/// Converts a BGRA pixel buffer to RGBA, preserving existing alpha when present.
///
/// Older GDI icons leave all alpha bytes at `0`. In that case, alpha is derived
/// from `mask_bgra` (drawn via `DI_MASK`, where dark pixels are opaque) when
/// available, or from non-zero RGB channels as a fallback.
pub(crate) fn bgra_to_rgba(bgra: &[u8], mask_bgra: Option<&[u8]>) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(bgra.len());
    let has_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);

    let usable_mask = mask_bgra.filter(|m| {
        m.len() == bgra.len()
            && {
                let mut saw_opaque = false;
                let mut saw_transparent = false;
                for px in m.chunks_exact(4) {
                    if px[0] < 128 {
                        saw_opaque = true;
                    } else {
                        saw_transparent = true;
                    }
                    if saw_opaque && saw_transparent {
                        return true;
                    }
                }
                false
            }
    });

    for (idx, px) in bgra.chunks_exact(4).enumerate() {
        let b = px[0];
        let g = px[1];
        let r = px[2];
        let a = if has_alpha {
            px[3]
        } else if let Some(mask) = usable_mask {
            if mask[idx * 4] < 128 { 255 } else { 0 }
        } else if r != 0 || g != 0 || b != 0 {
            255
        } else {
            0
        };
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a);
    }

    rgba
}

#[cfg(windows)]
fn extract_icon_rgba(path: &str) -> Option<(usize, Vec<u8>)> {
    win::extract_icon_rgba(path)
}

#[cfg(windows)]
mod win {
    use super::bgra_to_rgba;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Shell::{
        ExtractIconExW, SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, DrawIconEx, DI_MASK, DI_NORMAL, HICON,
    };

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const MAX_PATH_LEN: usize = 260;
    const ICON_SIZE: i32 = 32;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct PROCESSENTRY32W {
        dwSize: u32,
        cntUsage: u32,
        th32ProcessID: u32,
        th32DefaultHeapID: usize,
        th32ModuleID: u32,
        cntThreads: u32,
        th32ParentProcessID: u32,
        pcPriClassBase: i32,
        dwFlags: u32,
        szExeFile: [u16; MAX_PATH_LEN],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> HANDLE;
        fn Process32FirstW(h_snapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> i32;
        fn Process32NextW(h_snapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> i32;
    }

    // Declared locally because windows-sys gates SHGetFileInfoW behind Win32_Storage_FileSystem.
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetFileInfoW(
            psz_path: *const u16,
            dw_file_attributes: u32,
            psfi: *mut SHFILEINFOW,
            cb_file_info: u32,
            u_flags: u32,
        ) -> usize;
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        Path::new(s)
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn collect_running_process_paths(out: &mut HashMap<String, String>) {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == INVALID_HANDLE_VALUE {
                return;
            }

            let mut entry: PROCESSENTRY32W = zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

            if Process32FirstW(snap, &mut entry) != 0 {
                let mut buf = vec![0u16; 1024];
                loop {
                    let pid = entry.th32ProcessID;
                    if pid != 0 {
                        let name_len = entry
                            .szExeFile
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(entry.szExeFile.len());
                        let exe_name =
                            String::from_utf16_lossy(&entry.szExeFile[..name_len]).to_ascii_lowercase();

                        if !exe_name.is_empty() && !out.contains_key(&exe_name) {
                            let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                            if !hproc.is_null() {
                                let mut len = buf.len() as u32;
                                if QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut len) != 0
                                    && len > 0
                                {
                                    let full_path =
                                        String::from_utf16_lossy(&buf[..len as usize]);
                                    out.insert(exe_name, full_path);
                                }
                                CloseHandle(hproc);
                            }
                        }
                    }

                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }

            CloseHandle(snap);
        }
    }

    fn acquire_hicon(path: &str) -> Option<HICON> {
        let wide = to_wide_null(path);
        unsafe {
            let mut info: SHFILEINFOW = zeroed();
            let res = SHGetFileInfoW(
                wide.as_ptr(),
                0,
                &mut info,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_SMALLICON,
            );
            if res != 0 && !info.hIcon.is_null() {
                return Some(info.hIcon);
            }

            let mut large: HICON = null_mut();
            let mut small: HICON = null_mut();
            let count = ExtractIconExW(wide.as_ptr(), 0, &mut large, &mut small, 1);
            if count > 0 {
                if !small.is_null() {
                    if !large.is_null() {
                        DestroyIcon(large);
                    }
                    return Some(small);
                }
                if !large.is_null() {
                    return Some(large);
                }
            }
            None
        }
    }

    fn render_icon_dib(hicon: HICON, size: i32, flags: u32, fill_byte: u8) -> Option<Vec<u8>> {
        unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            if hdc.is_null() {
                return None;
            }

            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };

            let mut bits: *mut c_void = null_mut();
            let hbm = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if hbm.is_null() || bits.is_null() {
                if !hbm.is_null() {
                    DeleteObject(hbm);
                }
                DeleteDC(hdc);
                return None;
            }

            let byte_len = (size as usize) * (size as usize) * 4;
            let old_obj: HGDIOBJ = SelectObject(hdc, hbm);
            let slice = std::slice::from_raw_parts_mut(bits as *mut u8, byte_len);
            slice.fill(fill_byte);

            let ok = DrawIconEx(hdc, 0, 0, hicon, size, size, 0, null_mut(), flags) != 0;
            let out = if ok { Some(slice.to_vec()) } else { None };

            SelectObject(hdc, old_obj);
            DeleteObject(hbm);
            DeleteDC(hdc);
            out
        }
    }

    pub fn extract_icon_rgba(path: &str) -> Option<(usize, Vec<u8>)> {
        let hicon = acquire_hicon(path)?;
        let result = (|| {
            let bgra = render_icon_dib(hicon, ICON_SIZE, DI_NORMAL, 0)?;
            let has_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
            let mask = if has_alpha {
                None
            } else {
                render_icon_dib(hicon, ICON_SIZE, DI_MASK, 0xFF)
            };
            let rgba = bgra_to_rgba(&bgra, mask.as_deref());
            Some((ICON_SIZE as usize, rgba))
        })();
        unsafe {
            DestroyIcon(hicon);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::bgra_to_rgba;

    #[test]
    fn bgra_to_rgba_preserves_alpha_and_swaps_channels() {
        // One translucent pixel (B=10, G=20, R=30, A=128) and one transparent pixel.
        let bgra = [10, 20, 30, 128, 0, 0, 0, 0];
        let rgba = bgra_to_rgba(&bgra, None);
        assert_eq!(rgba, vec![30, 20, 10, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn bgra_to_rgba_derives_alpha_from_rgb_when_zero() {
        // All alpha bytes are 0; first pixel has RGB, second is black.
        let bgra = [50, 100, 150, 0, 0, 0, 0, 0];
        let rgba = bgra_to_rgba(&bgra, None);
        assert_eq!(rgba, vec![150, 100, 50, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn bgra_to_rgba_uses_mask_to_keep_opaque_black_pixels() {
        // Both pixels have RGB=0 and A=0; mask marks pixel 0 opaque (0x00) and pixel 1 transparent (0xFF).
        let bgra = [0, 0, 0, 0, 0, 0, 0, 0];
        let mask = [0, 0, 0, 0, 255, 255, 255, 255];
        let rgba = bgra_to_rgba(&bgra, Some(&mask));
        assert_eq!(rgba, vec![0, 0, 0, 255, 0, 0, 0, 0]);
    }
}
