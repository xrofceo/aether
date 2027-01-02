use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const PRIMARY_TOAST_AUMID: &str = "Aether";
#[cfg(windows)]
const FALLBACK_TOAST_AUMID: &str =
    r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";

const MIN_PROBE_BYTES: u64 = 250_000;
const MAX_PROBE_BYTES: u64 = 10_000_000;
const PROBE_TIMEOUT_SECS: u64 = 6;
const PROBE_BASE_URL: &str = "https://speed.cloudflare.com/__down";
const SUBSCRIPTION_TIMEOUT_SECS: u64 = 8;
const SUBSCRIPTION_USER_AGENT: &str = concat!("Aether-VPN/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyThroughput {
    pub download_mbps: f64,
    pub duration_ms: u64,
    pub bytes_downloaded: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubUserInfo {
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub total_bytes: u64,
    pub expire_unix: Option<i64>,
}

/// Escapes XML special characters so arbitrary text (including Cyrillic and symbols)
/// is safe inside a Windows toast notification XML payload.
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

/// Clamps the requested throughput probe payload size into `250_000..=10_000_000`.
pub fn clamp_probe_bytes(bytes: u64) -> u64 {
    bytes.clamp(MIN_PROBE_BYTES, MAX_PROBE_BYTES)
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

fn error_result(started_at: Instant, err: impl ToString) -> ProxyThroughput {
    ProxyThroughput {
        download_mbps: 0.0,
        duration_ms: started_at.elapsed().as_millis() as u64,
        bytes_downloaded: 0,
        error: Some(err.to_string()),
    }
}

/// Measures download throughput through the local HTTP proxy on `127.0.0.1:<port>`.
pub async fn probe_proxy_throughput(port: u16, bytes: u64) -> ProxyThroughput {
    let req_start = Instant::now();

    if port == 0 {
        return error_result(req_start, "Invalid proxy port 0");
    }

    let clamped_bytes = clamp_probe_bytes(bytes);
    let url = format!("{PROBE_BASE_URL}?bytes={clamped_bytes}");
    let proxy_url = format!("http://127.0.0.1:{port}");

    let proxy = match reqwest::Proxy::all(&proxy_url) {
        Ok(p) => p,
        Err(err) => return error_result(req_start, err),
    };

    let client = match reqwest::Client::builder()
        .proxy(proxy)
        .timeout(Duration::from_secs(PROBE_TIMEOUT_SECS))
        .build()
    {
        Ok(c) => c,
        Err(err) => return error_result(req_start, err),
    };

    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(err) => return error_result(req_start, err),
    };

    if !resp.status().is_success() {
        return error_result(req_start, format!("HTTP {}", resp.status().as_u16()));
    }

    let mut stream = resp.bytes_stream();
    let mut bytes_downloaded: u64 = 0;
    let mut first_byte_at: Option<Instant> = None;

    while let Some(chunk_result) = stream.next().await {
        let chunk = match chunk_result {
            Ok(c) => c,
            Err(err) => return error_result(first_byte_at.unwrap_or(req_start), err),
        };
        if !chunk.is_empty() {
            if first_byte_at.is_none() {
                first_byte_at = Some(Instant::now());
            }
            bytes_downloaded += chunk.len() as u64;
        }
    }

    let elapsed = first_byte_at.unwrap_or(req_start).elapsed();
    ProxyThroughput {
        download_mbps: calculate_mbps(bytes_downloaded, elapsed),
        duration_ms: elapsed.as_millis() as u64,
        bytes_downloaded,
        error: None,
    }
}

/// Returns the executable file name of the current foreground window's owning process.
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
                .map(str::to_string)?;

            (!file_name.is_empty()).then_some(file_name)
        }
    }

    #[cfg(not(windows))]
    {
        None
    }
}

/// Alias for `get_foreground_process_name`.
pub fn foreground_process_name() -> Option<String> {
    get_foreground_process_name()
}

/// Parses a standard `subscription-userinfo` HTTP header:
/// `upload=...; download=...; total=...; expire=...`
pub fn parse_subscription_userinfo(header: &str) -> Option<SubUserInfo> {
    let mut upload_bytes = 0u64;
    let mut download_bytes = 0u64;
    let mut total_bytes = 0u64;
    let mut expire_unix: Option<i64> = None;
    let mut matched_any = false;

    for part in header.split(';') {
        let Some((key, val)) = part.trim().split_once('=') else {
            continue;
        };
        let val_trimmed = val.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "upload" => {
                if let Ok(v) = val_trimmed.parse::<u64>() {
                    upload_bytes = v;
                    matched_any = true;
                }
            }
            "download" => {
                if let Ok(v) = val_trimmed.parse::<u64>() {
                    download_bytes = v;
                    matched_any = true;
                }
            }
            "total" => {
                if let Ok(v) = val_trimmed.parse::<u64>() {
                    total_bytes = v;
                    matched_any = true;
                }
            }
            "expire" => {
                if let Ok(v) = val_trimmed.parse::<i64>() {
                    expire_unix = (v > 0).then_some(v);
                    matched_any = true;
                }
            }
            _ => {}
        }
    }

    matched_any.then_some(SubUserInfo {
        upload_bytes,
        download_bytes,
        total_bytes,
        expire_unix,
    })
}

/// Fetches and parses the `subscription-userinfo` response header from a subscription URL.
/// Attempts a lightweight `HEAD` request first, then falls back to `GET` with `Range: bytes=0-0`.
pub async fn fetch_subscription_info(url: &str) -> Option<SubUserInfo> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(SUBSCRIPTION_TIMEOUT_SECS))
        .user_agent(SUBSCRIPTION_USER_AGENT)
        .build()
        .ok()?;

    let head_header = client
        .head(trimmed)
        .send()
        .await
        .ok()
        .and_then(|resp| {
            resp.headers()
                .get("subscription-userinfo")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        });

    let header_value = match head_header {
        Some(val) => val,
        None => client
            .get(trimmed)
            .header("Range", "bytes=0-0")
            .send()
            .await
            .ok()?
            .headers()
            .get("subscription-userinfo")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)?,
    };

    parse_subscription_userinfo(&header_value)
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

/// Shows a native Windows toast notification asynchronously on a detached thread
/// using hidden PowerShell with `CREATE_NO_WINDOW`.
pub fn show_windows_toast(title: &str, body: &str) {
    #[cfg(windows)]
    {
        let script = build_toast_script(title, body);
        let _ = std::thread::Builder::new()
            .name("aether-toast".to_string())
            .spawn(move || {
                use std::os::windows::process::CommandExt;
                use std::process::{Command, Stdio};

                let _ = Command::new("powershell")
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-WindowStyle",
                        "Hidden",
                        "-Command",
                        &script,
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            });
    }

    #[cfg(not(windows))]
    {
        let _ = (title, body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_xml_entities_and_preserves_cyrillic() {
        let input = "Aether & <Прокси> \"test\" 'ok'\r\nline2";
        assert_eq!(
            escape_xml(input),
            "Aether &amp; &lt;Прокси&gt; &quot;test&quot; &apos;ok&apos;\nline2"
        );
    }

    #[test]
    fn escapes_powershell_single_quotes() {
        assert_eq!(escape_ps_single_quoted("it's a 'test'"), "it''s a ''test''");
    }

    #[test]
    fn clamps_probe_bytes_to_bounds() {
        assert_eq!(clamp_probe_bytes(0), 250_000);
        assert_eq!(clamp_probe_bytes(100_000), 250_000);
        assert_eq!(clamp_probe_bytes(1_500_000), 1_500_000);
        assert_eq!(clamp_probe_bytes(50_000_000), 10_000_000);
    }

    #[test]
    fn calculates_mbps_rounded_to_one_decimal() {
        assert_eq!(calculate_mbps(0, Duration::from_secs(2)), 0.0);
        assert_eq!(calculate_mbps(2_000_000, Duration::from_secs(2)), 8.0);
        assert_eq!(calculate_mbps(1_234_567, Duration::from_secs(1)), 9.9);
        assert!(calculate_mbps(1_000, Duration::ZERO).is_finite());
    }

    #[test]
    fn parses_subscription_userinfo_header() {
        let parsed = parse_subscription_userinfo(
            "upload=1024; download=2048; total=1048576; expire=1800000000",
        )
        .expect("should parse valid header");
        assert_eq!(
            parsed,
            SubUserInfo {
                upload_bytes: 1024,
                download_bytes: 2048,
                total_bytes: 1_048_576,
                expire_unix: Some(1_800_000_000),
            }
        );

        let no_expire = parse_subscription_userinfo("download=512; expire=0")
            .expect("should parse partial header");
        assert_eq!(no_expire.expire_unix, None);
        assert_eq!(no_expire.download_bytes, 512);

        assert_eq!(parse_subscription_userinfo("invalid header"), None);
    }
}
