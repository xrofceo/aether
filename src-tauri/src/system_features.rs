use crate::commands::RuntimeTracker;
use crate::sysproxy::SysProxyManager;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager, State};

pub const EVENT_SYSTEM_RESUMED: &str = "aether://system-resumed";
pub const EVENT_HOTKEY_TOGGLE: &str = "aether://hotkey-toggle";
pub const EVENT_HOTKEY_OPTIMAL: &str = "aether://hotkey-optimal";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const RUN_VALUE_NAME: &str = "Aether";

const IP_API_URL: &str = "http://ip-api.com/json/?fields=query,country,isp,status";
const IPIFY_URL: &str = "https://api.ipify.org?format=json";
const SPEEDTEST_URL: &str = "https://speed.cloudflare.com/__down?bytes=5000000";
const SUBSCRIPTION_USER_AGENT: &str = "Aether-VPN/0.2.0";

// ============================================================================
// DTOs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunningAppDto {
    pub name: String,
    pub exe: String,
    pub path: String,
    #[serde(default)]
    pub running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpDiagnosticsDto {
    pub direct_ip: Option<String>,
    pub direct_country: Option<String>,
    pub proxy_ip: Option<String>,
    pub proxy_country: Option<String>,
    pub proxy_isp: Option<String>,
    pub dns_leak_warning: bool,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedtestResultDto {
    pub download_mbps: f64,
    pub bytes_downloaded: u64,
    pub duration_ms: u64,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionUserInfoDto {
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub total_bytes: u64,
    pub expire_unix: Option<i64>,
}

// ============================================================================
// Startup Arguments & Autostart Registry
// ============================================================================

pub fn should_start_minimized() -> bool {
    std::env::args().any(|arg| arg == "--minimized")
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[tauri::command]
pub fn get_autostart() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_SZ,
        };

        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(RUN_VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();

        let status =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
        if status != ERROR_SUCCESS {
            return false;
        }

        let mut value_type: u32 = 0;
        let mut data_len: u32 = 0;
        let query_status = unsafe {
            RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                std::ptr::null_mut(),
                &mut value_type,
                std::ptr::null_mut(),
                &mut data_len,
            )
        };
        unsafe { RegCloseKey(hkey) };

        query_status == ERROR_SUCCESS && value_type == REG_SZ && data_len > 2
    }

    #[cfg(not(windows))]
    {
        false
    }
}

#[tauri::command]
pub fn set_autostart(enabled: bool, start_minimized: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
            KEY_SET_VALUE, REG_SZ,
        };

        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(RUN_VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();

        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!("Failed to open Run registry key (error {status})"));
        }

        let result = if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed to resolve current executable: {e}"))?;
            let mut command = format!("\"{}\"", exe.to_string_lossy());
            if start_minimized {
                command.push_str(" --minimized");
            }
            let wide = to_wide_null(&command);
            let bytes_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
            let write_status = unsafe {
                RegSetValueExW(
                    hkey,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    bytes_len,
                )
            };
            if write_status == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!(
                    "Failed to write autostart value (error {write_status})"
                ))
            }
        } else {
            let del_status = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
            if del_status == ERROR_SUCCESS || del_status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!(
                    "Failed to remove autostart value (error {del_status})"
                ))
            }
        };

        unsafe { RegCloseKey(hkey) };
        result
    }

    #[cfg(not(windows))]
    {
        let _ = (enabled, start_minimized);
        Err("Autostart is only supported on Windows".to_string())
    }
}

// ============================================================================
// Wi-Fi SSID & Running Applications
// ============================================================================

/// Parses the active Wi-Fi `SSID` from `netsh wlan show interfaces` output.
/// Works across English and Russian Windows locales since the `SSID` field name is fixed,
/// while explicitly skipping `BSSID` lines.
pub fn parse_wifi_ssid(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let key_trimmed = key.trim();
        if key_trimmed.eq_ignore_ascii_case("SSID") {
            let ssid = value.trim();
            if !ssid.is_empty() {
                return Some(ssid.to_string());
            }
        }
    }
    None
}

#[tauri::command]
pub fn get_current_wifi_ssid() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        let output = Command::new("netsh")
            .args(["wlan", "show", "interfaces"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to invoke netsh: {e}"))?;

        if !output.status.success() {
            return Ok(None);
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(parse_wifi_ssid(&stdout))
    }

    #[cfg(not(windows))]
    {
        Ok(None)
    }
}

#[derive(Debug, Deserialize)]
struct PsAppEntry {
    #[serde(rename = "name")]
    name: Option<String>,
    #[serde(rename = "exe")]
    exe: Option<String>,
    #[serde(rename = "path")]
    path: Option<String>,
    #[serde(rename = "running", default)]
    running: bool,
}

fn is_noise_exe(exe: &str, display_name: &str) -> bool {
    let exe_lc = exe.trim().to_ascii_lowercase();
    if exe_lc.is_empty() || !exe_lc.ends_with(".exe") {
        return true;
    }

    const NOISE_PREFIXES: &[&str] = &[
        "unins",
        "uninstall",
        "setup",
        "update",
        "updater",
        "crash",
        "vcredist",
        "dxsetup",
    ];
    if NOISE_PREFIXES.iter().any(|p| exe_lc.starts_with(p)) {
        return true;
    }

    const NOISE_SUBSTRINGS: &[&str] = &[
        "uninstall",
        "crashpad",
        "crashhandler",
        "crashreporter",
    ];
    if NOISE_SUBSTRINGS.iter().any(|s| exe_lc.contains(s)) {
        return true;
    }

    const NOISE_EXACT: &[&str] = &[
        "msiexec.exe",
        "werfault.exe",
        "wermgr.exe",
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        "conhost.exe",
        "svchost.exe",
        "rundll32.exe",
        "dllhost.exe",
        "csrss.exe",
        "lsass.exe",
        "smss.exe",
        "wininit.exe",
        "winlogon.exe",
        "services.exe",
        "fontdrvhost.exe",
        "dwm.exe",
        "sihost.exe",
        "taskhostw.exe",
        "ctfmon.exe",
        "wmiprvse.exe",
        "searchindexer.exe",
        "searchhost.exe",
        "searchapp.exe",
        "searchprotocolhost.exe",
        "searchfilterhost.exe",
        "audiodg.exe",
        "spoolsv.exe",
        "trustedinstaller.exe",
        "tiworker.exe",
        "smartscreen.exe",
        "securityhealthservice.exe",
        "securityhealthsystray.exe",
        "runtimebroker.exe",
        "backgroundtaskhost.exe",
        "applicationframehost.exe",
        "startmenuexperiencehost.exe",
        "shellexperiencehost.exe",
        "textinputhost.exe",
        "systemsettings.exe",
        "useroobebroker.exe",
        "lockapp.exe",
        "widgets.exe",
        "widgetservice.exe",
        "msedgewebview2.exe",
        "webviewhost.exe",
        "notification_helper.exe",
        "elevate.exe",
        "helper.exe",
        "chcp.exe",
        "findstr.exe",
        "netsh.exe",
        "reg.exe",
        "sc.exe",
        "tasklist.exe",
    ];
    if NOISE_EXACT.contains(&exe_lc.as_str()) {
        return true;
    }

    let name_lc = display_name.trim().to_lowercase();
    if name_lc.starts_with("uninstall ")
        || name_lc == "uninstall"
        || name_lc.starts_with("удалить ")
        || name_lc.starts_with("деинсталляция")
    {
        return true;
    }

    false
}

fn normalize_and_dedupe_apps(entries: Vec<PsAppEntry>) -> Vec<RunningAppDto> {
    let mut by_exe: std::collections::HashMap<String, RunningAppDto> =
        std::collections::HashMap::new();

    for entry in entries {
        let path = entry
            .path
            .map(|p| p.trim().trim_matches('"').to_string())
            .unwrap_or_default();
        if path.is_empty() {
            continue;
        }

        let path_obj = Path::new(&path);
        let exe = entry
            .exe
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
            .or_else(|| {
                path_obj
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .filter(|e| !e.is_empty())
            })
            .unwrap_or_default();
        if exe.is_empty() {
            continue;
        }

        let stem = Path::new(&exe)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let name = entry
            .name
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| stem.clone());
        if name.is_empty() || is_noise_exe(&exe, &name) {
            continue;
        }

        let key = exe.to_ascii_lowercase();
        if let Some(existing) = by_exe.get_mut(&key) {
            existing.running |= entry.running;
            if existing.path.is_empty() && !path.is_empty() {
                existing.path = path;
            }
            let existing_is_stem = existing.name.eq_ignore_ascii_case(&stem);
            let incoming_is_stem = name.eq_ignore_ascii_case(&stem);
            if existing_is_stem && !incoming_is_stem && name.len() <= 80 {
                existing.name = name;
            }
        } else {
            by_exe.insert(
                key,
                RunningAppDto {
                    name,
                    exe,
                    path,
                    running: entry.running,
                },
            );
        }
    }

    let mut apps: Vec<RunningAppDto> = by_exe.into_values().collect();
    apps.sort_by(|a, b| {
        b.running
            .cmp(&a.running)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.exe.to_ascii_lowercase().cmp(&b.exe.to_ascii_lowercase()))
    });
    apps
}

#[tauri::command]
pub fn list_running_apps() -> Result<Vec<RunningAppDto>, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$noiseRe = '^(unins|uninstall|setup|update|updater|crash|vcredist|dxsetup)|uninstall|crashpad|crashhandler|crashreporter|^(msiexec|werfault|wermgr|cmd|powershell|pwsh|conhost|svchost|rundll32|dllhost|csrss|lsass|smss|wininit|winlogon|services|fontdrvhost|dwm|sihost|taskhostw|ctfmon|wmiprvse|searchindexer|searchhost|searchapp|searchprotocolhost|searchfilterhost|audiodg|spoolsv|trustedinstaller|tiworker|smartscreen|securityhealthservice|securityhealthsystray|runtimebroker|backgroundtaskhost|applicationframehost|startmenuexperiencehost|shellexperiencehost|textinputhost|systemsettings|useroobebroker|lockapp|widgets|widgetservice|msedgewebview2|webviewhost|notification_helper|elevate|helper|chcp|findstr|netsh|reg|sc|tasklist)\.exe$'
$results = New-Object 'System.Collections.Generic.List[object]'
$seenKeys = @{}

function Add-AppItem([string]$Name, [string]$Path, [bool]$Running) {
  if (-not $Path) { return }
  $p = ($Path -replace ',\s*-?\d+$', '').Trim().Trim('"')
  $p = [Environment]::ExpandEnvironmentVariables($p)
  if (-not $p -or $p -notmatch '\.exe$') { return }
  $exe = [IO.Path]::GetFileName($p)
  if (-not $exe -or $exe -match $noiseRe) { return }
  $n = if ($Name -and $Name.Trim()) { $Name.Trim() } else { [IO.Path]::GetFileNameWithoutExtension($exe) }
  if ($n -match '^(?i)(uninstall\b|удалить\b|деинсталляция)') { return }
  $key = $exe.ToLowerInvariant()
  if ($seenKeys.ContainsKey($key)) {
    $idx = $seenKeys[$key]
    $cur = $results[$idx]
    if ($Running) { $cur.running = $true }
    if (-not $cur.path -and $p) { $cur.path = $p }
    $stem = [IO.Path]::GetFileNameWithoutExtension($exe)
    if ($cur.name -ieq $stem -and $n -ine $stem -and $n.Length -le 80) { $cur.name = $n }
  } else {
    $seenKeys[$key] = $results.Count
    $results.Add([pscustomobject]@{ name = $n; exe = $exe; path = $p; running = $Running })
  }
}

Get-Process | Where-Object { $_.Path } | ForEach-Object {
  Add-AppItem $_.ProcessName $_.Path $true
}

$regPaths = @(
  'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
Get-ItemProperty -Path $regPaths -ErrorAction SilentlyContinue | ForEach-Object {
  $dn = $_.DisplayName
  if (-not $dn -or -not $dn.Trim()) { return }
  if ($_.SystemComponent -eq 1) { return }
  $exePath = $null
  if ($_.DisplayIcon) {
    $raw = ($_.DisplayIcon -replace ',\s*-?\d+$', '').Trim().Trim('"')
    $raw = [Environment]::ExpandEnvironmentVariables($raw)
    if ($raw -match '\.exe$' -and [IO.File]::Exists($raw)) { $exePath = $raw }
  }
  if (-not $exePath -and $_.InstallLocation) {
    $dir = $_.InstallLocation.Trim().Trim('"')
    if ($dir -and (Test-Path -LiteralPath $dir -PathType Container)) {
      $cands = Get-ChildItem -LiteralPath $dir -Filter '*.exe' -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -notmatch $noiseRe }
      $dnCompact = $dn -replace '\s+', ''
      $best = $cands | Where-Object { $_.BaseName -ieq $dnCompact } | Select-Object -First 1
      if (-not $best) { $best = $cands | Sort-Object Length -Descending | Select-Object -First 1 }
      if ($best) { $exePath = $best.FullName }
    }
  }
  if ($exePath) { Add-AppItem $dn $exePath $false }
}

$shell = New-Object -ComObject WScript.Shell
$smDirs = @(
  "$env:ProgramData\Microsoft\Windows\Start Menu\Programs",
  "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
)
foreach ($d in $smDirs) {
  if (-not $d -or -not (Test-Path -LiteralPath $d)) { continue }
  Get-ChildItem -LiteralPath $d -Filter '*.lnk' -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object {
    try {
      $sc = $shell.CreateShortcut($_.FullName)
      $tp = $sc.TargetPath
      if ($tp -and $tp -match '\.exe$' -and [IO.File]::Exists($tp)) {
        Add-AppItem $_.BaseName $tp $false
      }
    } catch {}
  }
}

ConvertTo-Json -InputObject $results.ToArray() -Compress -Depth 2
"#;

        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to invoke PowerShell: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("PowerShell app listing failed: {}", stderr.trim()));
        }

        let raw = String::from_utf8_lossy(&output.stdout);
        let trimmed = raw.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let entries: Vec<PsAppEntry> = if trimmed.starts_with('[') {
            serde_json::from_str(trimmed)
                .map_err(|e| format!("Failed to parse app list JSON: {e}"))?
        } else {
            let single: PsAppEntry = serde_json::from_str(trimmed)
                .map_err(|e| format!("Failed to parse app JSON: {e}"))?;
            vec![single]
        };

        Ok(normalize_and_dedupe_apps(entries))
    }

    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

// ============================================================================
// IP Diagnostics & Quick Speedtest
// ============================================================================

#[derive(Debug, Deserialize)]
struct IpApiResponse {
    status: Option<String>,
    query: Option<String>,
    country: Option<String>,
    isp: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IpifyResponse {
    ip: Option<String>,
}

struct ProbeResult {
    ip: String,
    country: Option<String>,
    isp: Option<String>,
}

async fn probe_ip(client: &reqwest::Client) -> Result<ProbeResult, String> {
    if let Ok(resp) = client.get(IP_API_URL).send().await {
        if resp.status().is_success() {
            if let Ok(data) = resp.json::<IpApiResponse>().await {
                if data.status.as_deref() == Some("success") {
                    if let Some(ip) = data.query.filter(|s| !s.trim().is_empty()) {
                        return Ok(ProbeResult {
                            ip,
                            country: data.country.filter(|s| !s.trim().is_empty()),
                            isp: data.isp.filter(|s| !s.trim().is_empty()),
                        });
                    }
                }
            }
        }
    }

    let resp = client
        .get(IPIFY_URL)
        .send()
        .await
        .map_err(|e| format!("IP probe failed: {e}"))?;
    let data = resp
        .json::<IpifyResponse>()
        .await
        .map_err(|e| format!("Failed to parse IP response: {e}"))?;
    let ip = data
        .ip
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Empty IP returned by ipify".to_string())?;
    Ok(ProbeResult {
        ip,
        country: None,
        isp: None,
    })
}

fn is_proxy_active(tracker: &RuntimeTracker, sysproxy: &SysProxyManager) -> bool {
    if sysproxy.is_enabled() {
        return true;
    }
    tracker
        .connected_since
        .lock()
        .ok()
        .and_then(|g| *g)
        .is_some()
}

#[tauri::command]
pub async fn check_ip_diagnostics(
    tracker: State<'_, RuntimeTracker>,
    sysproxy: State<'_, SysProxyManager>,
) -> Result<IpDiagnosticsDto, String> {
    let proxy_active = is_proxy_active(&tracker, &sysproxy);
    let port = tracker.inbound_port();

    let direct_client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| format!("Failed to build direct HTTP client: {e}"))?;

    let mut errors = Vec::new();
    let (direct_ip, direct_country) = match probe_ip(&direct_client).await {
        Ok(res) => (Some(res.ip), res.country),
        Err(err) => {
            errors.push(format!("direct: {err}"));
            (None, None)
        }
    };

    let (proxy_ip, proxy_country, proxy_isp, latency_ms) = if proxy_active {
        let proxy_url = format!("http://127.0.0.1:{port}");
        match reqwest::Proxy::all(&proxy_url).and_then(|p| {
            reqwest::Client::builder()
                .proxy(p)
                .timeout(Duration::from_secs(8))
                .build()
        }) {
            Ok(proxy_client) => {
                let start = Instant::now();
                match probe_ip(&proxy_client).await {
                    Ok(res) => {
                        let elapsed = start.elapsed().as_millis() as u64;
                        (Some(res.ip), res.country, res.isp, Some(elapsed))
                    }
                    Err(err) => {
                        errors.push(format!("proxy: {err}"));
                        (None, None, None, None)
                    }
                }
            }
            Err(err) => {
                errors.push(format!("proxy client: {err}"));
                (None, None, None, None)
            }
        }
    } else {
        (None, None, None, None)
    };

    let dns_leak_warning = match (&direct_ip, &proxy_ip) {
        (Some(d), Some(p)) => d == p,
        _ => false,
    };

    let error = if errors.is_empty() {
        None
    } else {
        Some(errors.join("; "))
    };

    Ok(IpDiagnosticsDto {
        direct_ip,
        direct_country,
        proxy_ip,
        proxy_country,
        proxy_isp,
        dns_leak_warning,
        latency_ms,
        error,
    })
}

#[tauri::command]
pub async fn run_quick_speedtest(
    tracker: State<'_, RuntimeTracker>,
    sysproxy: State<'_, SysProxyManager>,
) -> Result<SpeedtestResultDto, String> {
    let proxy_active = is_proxy_active(&tracker, &sysproxy);
    let port = tracker.inbound_port();

    let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(15));
    builder = if proxy_active {
        let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{port}"))
            .map_err(|e| format!("Invalid proxy URL: {e}"))?;
        builder.proxy(proxy)
    } else {
        builder.no_proxy()
    };

    let client = builder
        .build()
        .map_err(|e| format!("Failed to build speedtest client: {e}"))?;

    let req_start = Instant::now();
    let resp = client
        .get(SPEEDTEST_URL)
        .send()
        .await
        .map_err(|e| format!("Speedtest request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Speedtest server returned HTTP {}", resp.status()));
    }

    let latency_ms = req_start.elapsed().as_millis() as u64;
    let dl_start = Instant::now();
    let mut stream = resp.bytes_stream();
    let mut bytes_downloaded: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let data = chunk.map_err(|e| format!("Speedtest stream error: {e}"))?;
        bytes_downloaded += data.len() as u64;
    }

    let elapsed = dl_start.elapsed();
    let duration_ms = elapsed.as_millis() as u64;
    let secs = elapsed.as_secs_f64().max(0.001);
    let mbps = ((bytes_downloaded as f64 * 8.0) / (secs * 1_000_000.0) * 100.0).round() / 100.0;

    Ok(SpeedtestResultDto {
        download_mbps: mbps,
        bytes_downloaded,
        duration_ms,
        latency_ms,
    })
}

// ============================================================================
// Subscription UserInfo Header
// ============================================================================

/// Parses standard `subscription-userinfo` HTTP header:
/// `upload=...; download=...; total=...; expire=...`
pub fn parse_subscription_userinfo(header: &str) -> Option<SubscriptionUserInfoDto> {
    let mut upload_bytes = 0u64;
    let mut download_bytes = 0u64;
    let mut total_bytes = 0u64;
    let mut expire_unix: Option<i64> = None;
    let mut matched_any = false;

    for part in header.split(';') {
        let trimmed = part.trim();
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let key_lc = key.trim().to_ascii_lowercase();
        let val_trimmed = val.trim();
        match key_lc.as_str() {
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

    if matched_any {
        Some(SubscriptionUserInfoDto {
            upload_bytes,
            download_bytes,
            total_bytes,
            expire_unix,
        })
    } else {
        None
    }
}

#[tauri::command]
pub async fn fetch_subscription_info(url: String) -> Result<SubscriptionUserInfoDto, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("Subscription URL is empty".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(SUBSCRIPTION_USER_AGENT)
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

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
        Some(val) => Some(val),
        None => {
            let get_resp = client
                .get(trimmed)
                .header("Range", "bytes=0-0")
                .send()
                .await
                .map_err(|e| format!("Failed to fetch subscription info: {e}"))?;
            get_resp
                .headers()
                .get("subscription-userinfo")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        }
    };

    let raw = header_value
        .ok_or_else(|| "Server did not return a subscription-userinfo header".to_string())?;
    parse_subscription_userinfo(&raw)
        .ok_or_else(|| "Unable to parse subscription-userinfo header".to_string())
}

// ============================================================================
// Windows 11 DWM System Backdrop
// ============================================================================

#[tauri::command]
pub fn set_window_backdrop(app: AppHandle, mode: String) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Err("main window not found".to_string());
    };

    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE};

        let backdrop_type: i32 = match mode.trim().to_ascii_lowercase().as_str() {
            "mica" => 2,
            "acrylic" | "transient" => 3,
            "tabbed" => 4,
            _ => 1, // DWMSBT_NONE
        };

        let hwnd = window
            .hwnd()
            .map_err(|e| format!("Failed to get window HWND: {e}"))?;

        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd.0 as _,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                &backdrop_type as *const i32 as *const std::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = (window, mode);
        Ok(())
    }
}

// ============================================================================
// Sleep / Resume Detector & Global Hotkeys
// ============================================================================

pub fn spawn_sleep_resume_detector(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_wall = SystemTime::now();
        let mut last_mono = Instant::now();
        let threshold = Duration::from_secs(20);

        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let now_wall = SystemTime::now();
            let now_mono = Instant::now();

            let wall_delta = now_wall.duration_since(last_wall).unwrap_or(Duration::ZERO);
            let mono_delta = now_mono.saturating_duration_since(last_mono);

            if wall_delta.saturating_sub(mono_delta) > threshold {
                let _ = app.emit(EVENT_SYSTEM_RESUMED, ());
            }

            last_wall = now_wall;
            last_mono = now_mono;
        }
    });
}

pub fn spawn_global_hotkeys(app: AppHandle) {
    #[cfg(windows)]
    {
        let _ = std::thread::Builder::new()
            .name("aether-hotkeys".to_string())
            .spawn(move || {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
                };
                use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

                const HK_TOGGLE: i32 = 1;
                const HK_OPTIMAL: i32 = 2;
                const HK_WINDOW: i32 = 3;

                const VK_V: u32 = 0x56;
                const VK_B: u32 = 0x42;
                const VK_A: u32 = 0x41;

                let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;

                let registered = [
                    (HK_TOGGLE, VK_V, "Ctrl+Alt+V"),
                    (HK_OPTIMAL, VK_B, "Ctrl+Alt+B"),
                    (HK_WINDOW, VK_A, "Ctrl+Alt+A"),
                ];

                let mut active_ids = Vec::new();
                for (id, vk, label) in registered {
                    let ok = unsafe { RegisterHotKey(std::ptr::null_mut(), id, mods, vk) };
                    if ok != 0 {
                        active_ids.push(id);
                    } else {
                        eprintln!("[Aether] Failed to register global hotkey {label} (id={id})");
                    }
                }

                if active_ids.is_empty() {
                    return;
                }

                let mut msg: MSG = unsafe { std::mem::zeroed() };
                loop {
                    let ret = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
                    if ret <= 0 {
                        break;
                    }
                    if msg.message == WM_HOTKEY {
                        match msg.wParam as i32 {
                            HK_TOGGLE => {
                                let _ = app.emit(EVENT_HOTKEY_TOGGLE, ());
                            }
                            HK_OPTIMAL => {
                                let _ = app.emit(EVENT_HOTKEY_OPTIMAL, ());
                            }
                            HK_WINDOW => {
                                crate::tray::toggle_main_window(&app);
                            }
                            _ => {}
                        }
                    }
                }

                for id in active_ids {
                    unsafe {
                        let _ = UnregisterHotKey(std::ptr::null_mut(), id);
                    }
                }
            });
    }

    #[cfg(not(windows))]
    {
        let _ = app;
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::{
        normalize_and_dedupe_apps, parse_subscription_userinfo, parse_wifi_ssid, PsAppEntry,
        SubscriptionUserInfoDto,
    };

    #[test]
    fn dedupes_filters_noise_and_sorts_running_first() {
        let entries = vec![
            PsAppEntry {
                name: Some("unins000".into()),
                exe: Some("unins000.exe".into()),
                path: Some("C:\\App\\unins000.exe".into()),
                running: false,
            },
            PsAppEntry {
                name: Some("svchost".into()),
                exe: Some("svchost.exe".into()),
                path: Some("C:\\Windows\\System32\\svchost.exe".into()),
                running: true,
            },
            PsAppEntry {
                name: Some("discord".into()),
                exe: Some("Discord.exe".into()),
                path: Some("C:\\Users\\a\\Discord.exe".into()),
                running: true,
            },
            PsAppEntry {
                name: Some("Discord".into()),
                exe: Some("discord.exe".into()),
                path: Some("C:\\Users\\a\\Discord.exe".into()),
                running: false,
            },
            PsAppEntry {
                name: Some("Alpha App".into()),
                exe: Some("alpha.exe".into()),
                path: Some("C:\\Program Files\\Alpha\\alpha.exe".into()),
                running: false,
            },
            PsAppEntry {
                name: Some("Zebra".into()),
                exe: Some("zebra.exe".into()),
                path: Some("C:\\Program Files\\Zebra\\zebra.exe".into()),
                running: false,
            },
        ];

        let res = normalize_and_dedupe_apps(entries);
        assert_eq!(res.len(), 3);
        assert_eq!(res[0].exe, "Discord.exe");
        assert!(res[0].running);
        assert_eq!(res[1].name, "Alpha App");
        assert!(!res[1].running);
        assert_eq!(res[2].name, "Zebra");
        assert!(!res[2].running);
    }

    #[test]
    fn parses_subscription_userinfo_standard_and_partial() {
        let full = "upload=123456; download=7890123; total=107374182400; expire=1798761600";
        assert_eq!(
            parse_subscription_userinfo(full),
            Some(SubscriptionUserInfoDto {
                upload_bytes: 123_456,
                download_bytes: 7_890_123,
                total_bytes: 107_374_182_400,
                expire_unix: Some(1_798_761_600),
            })
        );

        let zero_expire = "UPLOAD=10; DOWNLOAD=20; total=30; expire=0";
        assert_eq!(
            parse_subscription_userinfo(zero_expire),
            Some(SubscriptionUserInfoDto {
                upload_bytes: 10,
                download_bytes: 20,
                total_bytes: 30,
                expire_unix: None,
            })
        );

        assert_eq!(parse_subscription_userinfo("unrelated=value"), None);
    }

    #[test]
    fn parses_wifi_ssid_english_and_russian_skipping_bssid() {
        let en_output = "\
There is 1 interface on the system:

    Name                   : Wi-Fi
    State                  : connected
    SSID                   : Studio_5G
    BSSID                  : aa:bb:cc:dd:ee:ff
    Network type           : Infrastructure
";
        assert_eq!(parse_wifi_ssid(en_output), Some("Studio_5G".to_string()));

        let ru_output = "\
В системе имеется 1 интерфейс:

    Имя                    : Беспроводная сеть
    Состояние              : подключено
    SSID                   : Home-Office:2.4G
    BSSID                  : 11:22:33:44:55:66
";
        assert_eq!(
            parse_wifi_ssid(ru_output),
            Some("Home-Office:2.4G".to_string())
        );

        let only_bssid = "\
    State                  : disconnected
    BSSID                  : 11:22:33:44:55:66
";
        assert_eq!(parse_wifi_ssid(only_bssid), None);

        let empty_ssid = "\
    SSID                   :   
    BSSID                  : 11:22:33:44:55:66
";
        assert_eq!(parse_wifi_ssid(empty_ssid), None);
    }
}
