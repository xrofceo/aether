use crate::commands::RuntimeTracker;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tauri::State;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const PRIMARY_TOAST_AUMID: &str = "Aether";
#[cfg(windows)]
const FALLBACK_TOAST_AUMID: &str =
    r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";

const DEFAULT_PROBE_BYTES: u64 = 2_000_000;
const MIN_PROBE_BYTES: u64 = 250_000;
const MAX_PROBE_BYTES: u64 = 10_000_000;
const PROBE_TIMEOUT_SECS: u64 = 6;
const PROBE_BASE_URL: &str = "https://speed.cloudflare.com/__down";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyThroughputDto {
    pub download_mbps: f64,
    pub duration_ms: u64,
    pub bytes_downloaded: u64,
    pub error: Option<String>,
}

/// Escapes XML special characters so arbitrary text (including Cyrillic and symbols)
/// is safe inside a toast notification XML payload.
pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

/// Escapes text for use inside a PowerShell single-quoted string literal (`'...'`).
pub fn escape_ps_single_quoted(input: &str) -> String {
    input.replace('\'', "''")
}

/// Clamps the requested throughput probe payload size into the supported bounds.
pub fn clamp_probe_bytes(bytes: Option<u64>) -> u64 {
    bytes
        .unwrap_or(DEFAULT_PROBE_BYTES)
        .clamp(MIN_PROBE_BYTES, MAX_PROBE_BYTES)
}

/// Computes download throughput in Mbps rounded to 1 decimal place.
pub fn calculate_mbps(bytes_downloaded: u64, elapsed: Duration) -> f64 {
    if bytes_downloaded == 0 {
        return 0.0;
    }
    let secs = elapsed.as_secs_f64().max(0.001);
    let mbps = (bytes_downloaded as f64 * 8.0) / (secs * 1_000_000.0);
    (mbps * 10.0).round() / 10.0
}

#[cfg(windows)]
fn build_toast_script(title: &str, body: &str) -> String {
    let xml = format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape_xml(title),
        escape_xml(body)
    );
    let ps_xml = escape_ps_single_quoted(&xml);
    let ps_primary = escape_ps_single_quoted(PRIMARY_TOAST_AUMID);
    let ps_fallback = escape_ps_single_quoted(FALLBACK_TOAST_AUMID);

    format!(
        r#"$ErrorActionPreference = 'Stop'
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
$xmlDoc = New-Object Windows.Data.Xml.Dom.XmlDocument
$xmlDoc.LoadXml('{ps_xml}')
$toast = New-Object Windows.UI.Notifications.ToastNotification $xmlDoc
try {{
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{ps_primary}').Show($toast)
}} catch {{
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{ps_fallback}').Show($toast)
}}"#
    )
}

#[tauri::command]
pub async fn show_windows_notification(title: String, body: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            use std::os::windows::process::CommandExt;
            use std::process::Command;

            let script = build_toast_script(&title, &body);
            let output = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &script,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Failed to spawn PowerShell for notification: {e}"))?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let detail = if !stderr.is_empty() { stderr } else { stdout };
                return Err(format!("Windows notification failed: {detail}"));
            }

            Ok(())
        })
        .await
        .map_err(|e| format!("Notification task panicked: {e}"))?
    }

    #[cfg(not(windows))]
    {
        let _ = (title, body);
        Ok(())
    }
}

#[tauri::command]
pub fn get_foreground_process_name() -> Option<String> {
    #[cfg(windows)]
    {
        use std::path::Path;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };

        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return None;
            }

            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }

            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(handle);

            if ok == 0 || len == 0 {
                return None;
            }

            let full_path = String::from_utf16_lossy(&buf[..len as usize]);
            let file_name = Path::new(&full_path)
                .file_name()
                .and_then(|name| name.to_str())
                .map(|s| s.to_string())?;

            if file_name.is_empty() {
                None
            } else {
                Some(file_name)
            }
        }
    }

    #[cfg(not(windows))]
    {
        None
    }
}

fn error_dto(started_at: Instant, err: impl ToString) -> ProxyThroughputDto {
    ProxyThroughputDto {
        download_mbps: 0.0,
        duration_ms: started_at.elapsed().as_millis() as u64,
        bytes_downloaded: 0,
        error: Some(err.to_string()),
    }
}

#[tauri::command]
pub async fn probe_proxy_throughput(
    port: Option<u16>,
    bytes: Option<u64>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<ProxyThroughputDto, String> {
    let target_port = port
        .filter(|&p| p > 0)
        .unwrap_or_else(|| tracker.inbound_port());
    let clamped_bytes = clamp_probe_bytes(bytes);
    let url = format!("{PROBE_BASE_URL}?bytes={clamped_bytes}");
    let proxy_url = format!("http://127.0.0.1:{target_port}");

    let req_start = Instant::now();

    let proxy = match reqwest::Proxy::all(&proxy_url) {
        Ok(p) => p,
        Err(err) => return Ok(error_dto(req_start, err)),
    };

    let client = match reqwest::Client::builder()
        .proxy(proxy)
        .timeout(Duration::from_secs(PROBE_TIMEOUT_SECS))
        .build()
    {
        Ok(c) => c,
        Err(err) => return Ok(error_dto(req_start, err)),
    };

    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(err) => return Ok(error_dto(req_start, err)),
    };

    if !resp.status().is_success() {
        return Ok(error_dto(
            req_start,
            format!("HTTP {}", resp.status().as_u16()),
        ));
    }

    let mut stream = resp.bytes_stream();
    let mut bytes_downloaded: u64 = 0;
    let mut first_byte_at: Option<Instant> = None;

    while let Some(chunk_result) = stream.next().await {
        let chunk = match chunk_result {
            Ok(c) => c,
            Err(err) => return Ok(error_dto(first_byte_at.unwrap_or(req_start), err)),
        };
        if !chunk.is_empty() {
            if first_byte_at.is_none() {
                first_byte_at = Some(Instant::now());
            }
            bytes_downloaded += chunk.len() as u64;
        }
    }

    let elapsed = first_byte_at.unwrap_or(req_start).elapsed();
    let duration_ms = elapsed.as_millis() as u64;
    let download_mbps = calculate_mbps(bytes_downloaded, elapsed);

    Ok(ProxyThroughputDto {
        download_mbps,
        duration_ms,
        bytes_downloaded,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_xml_entities_and_preserves_cyrillic() {
        let input = "Aether & <Прокси> \"test\" 'ok'\r\nline2";
        let escaped = escape_xml(input);
        assert_eq!(
            escaped,
            "Aether &amp; &lt;Прокси&gt; &quot;test&quot; &apos;ok&apos;\nline2"
        );
    }

    #[test]
    fn escapes_powershell_single_quotes() {
        assert_eq!(
            escape_ps_single_quoted("it's a 'test'"),
            "it''s a ''test''"
        );
    }

    #[test]
    fn clamps_probe_bytes_to_bounds() {
        assert_eq!(clamp_probe_bytes(None), 2_000_000);
        assert_eq!(clamp_probe_bytes(Some(0)), 250_000);
        assert_eq!(clamp_probe_bytes(Some(100_000)), 250_000);
        assert_eq!(clamp_probe_bytes(Some(1_500_000)), 1_500_000);
        assert_eq!(clamp_probe_bytes(Some(50_000_000)), 10_000_000);
    }

    #[test]
    fn calculates_mbps_rounded_to_one_decimal() {
        assert_eq!(calculate_mbps(0, Duration::from_secs(2)), 0.0);
        // 2,000,000 bytes = 16,000,000 bits in 2s = 8.0 Mbps
        assert_eq!(calculate_mbps(2_000_000, Duration::from_secs(2)), 8.0);
        // 1,234,567 bytes in 1s = 9.876536 Mbps -> 9.9 Mbps
        assert_eq!(calculate_mbps(1_234_567, Duration::from_secs(1)), 9.9);
        // Zero duration clamps to 1ms without panic/inf
        assert!(calculate_mbps(1_000, Duration::ZERO).is_finite());
    }
}
