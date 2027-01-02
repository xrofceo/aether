//! Real network diagnostics: direct vs tunnel IP, country, DNS/IPv6 leak checks, and speedtest.

use crate::smart::{calculate_mbps, probe_proxy_throughput};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const IP_LOOKUP_TIMEOUT_SECS: u64 = 7;
const IPV6_CHECK_TIMEOUT_SECS: u64 = 4;
const REACHABILITY_TIMEOUT_SECS: u64 = 5;
const FALLBACK_SPEEDTEST_TIMEOUT_SECS: u64 = 12;
const SPEEDTEST_TARGET_BYTES: u64 = 5_000_000;

const IPWHO_URL: &str = "https://ipwho.is/";
const IPIFY_V4_URL: &str = "https://api.ipify.org?format=json";
const IPIFY_V6_URL: &str = "https://api6.ipify.org?format=json";
const GENERATE_204_URL: &str = "http://cp.cloudflare.com/generate_204";
const FALLBACK_SPEEDTEST_URL: &str = "http://cachefly.cachefly.net/5mb.test";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsResult {
    pub direct_ip: Option<String>,
    pub direct_country: Option<String>,
    pub tunnel_ip: Option<String>,
    pub tunnel_country: Option<String>,
    pub dns_leak_warning: bool,
    pub ipv6_leak_warning: bool,
    pub speed_mbps: Option<f64>,
    pub summary: String,
    pub checked_at_unix: u64,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn build_direct_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| e.to_string())
}

fn build_proxy_client(port: u16, timeout_secs: u64) -> Result<reqwest::Client, String> {
    if port == 0 {
        return Err("Invalid proxy port 0".to_string());
    }
    let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{port}"))
        .map_err(|e| e.to_string())?;
    reqwest::Client::builder()
        .proxy(proxy)
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| e.to_string())
}

/// Parses an `ipwho.is` JSON payload into `(ip, country)`.
pub fn parse_ipwho_json(value: &Value) -> Option<(String, Option<String>)> {
    if let Some(false) = value.get("success").and_then(Value::as_bool) {
        return None;
    }
    let ip = value
        .get("ip")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let country = value
        .get("country_code")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            value
                .get("country")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .map(str::to_string);
    Some((ip, country))
}

/// Parses an `ipify` JSON payload (`{"ip":"..."}`).
pub fn parse_ipify_json(value: &Value) -> Option<String> {
    value
        .get("ip")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

async fn lookup_ip_and_country(client: &reqwest::Client) -> (Option<String>, Option<String>) {
    if let Ok(resp) = client.get(IPWHO_URL).send().await {
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<Value>().await {
                if let Some((ip, country)) = parse_ipwho_json(&val) {
                    return (Some(ip), country);
                }
            }
        }
    }

    if let Ok(resp) = client.get(IPIFY_V4_URL).send().await {
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<Value>().await {
                if let Some(ip) = parse_ipify_json(&val) {
                    return (Some(ip), None);
                }
            }
        }
    }

    (None, None)
}

async fn lookup_ipv6(client: &reqwest::Client) -> Option<String> {
    let resp = client.get(IPIFY_V6_URL).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val = resp.json::<Value>().await.ok()?;
    let ip = parse_ipify_json(&val)?;
    ip.contains(':').then_some(ip)
}

/// Evaluates heuristic DNS/exit and IPv6 leak warnings from direct vs tunnel lookups.
pub fn evaluate_leak_warnings(
    direct_ip: Option<&str>,
    tunnel_ip: Option<&str>,
    direct_v6: Option<&str>,
    tunnel_v6: Option<&str>,
    is_connected: bool,
    tun_enabled: bool,
) -> (bool, bool) {
    if !is_connected {
        return (false, false);
    }

    let dns_leak = matches!(
        (direct_ip, tunnel_ip),
        (Some(d), Some(t)) if !d.is_empty() && d.eq_ignore_ascii_case(t)
    );

    let ipv6_leak = match direct_v6 {
        Some(dv6) if dv6.contains(':') => match tunnel_v6 {
            Some(tv6) => dv6.eq_ignore_ascii_case(tv6),
            None => tun_enabled,
        },
        _ => false,
    };

    (dns_leak, ipv6_leak)
}

/// Formats a compact human-readable summary line for diagnostics results.
pub fn format_diagnostics_summary(result: &DiagnosticsResult, is_connected: bool) -> String {
    let fmt_endpoint = |ip: &Option<String>, cc: &Option<String>| match (ip, cc) {
        (Some(addr), Some(country)) => format!("{addr} ({country})"),
        (Some(addr), None) => addr.clone(),
        _ => "unavailable".to_string(),
    };

    let mut parts = vec![format!(
        "Direct: {}",
        fmt_endpoint(&result.direct_ip, &result.direct_country)
    )];

    if is_connected || result.tunnel_ip.is_some() {
        parts.push(format!(
            "Tunnel: {}",
            fmt_endpoint(&result.tunnel_ip, &result.tunnel_country)
        ));
    }

    if let Some(mbps) = result.speed_mbps {
        parts.push(format!("Speed: {mbps:.1} Mbps"));
    }

    if result.dns_leak_warning {
        parts.push("DNS/IP leak warning".to_string());
    }
    if result.ipv6_leak_warning {
        parts.push("IPv6 leak warning".to_string());
    }
    if is_connected && !result.dns_leak_warning && !result.ipv6_leak_warning && result.tunnel_ip.is_some() {
        parts.push("No leaks detected".to_string());
    }

    parts.join(" · ")
}

/// Lightweight reachability check through the local HTTP proxy (`cp.cloudflare.com/generate_204`).
pub async fn probe_proxy_reachability(port: u16) -> bool {
    let Ok(client) = build_proxy_client(port, REACHABILITY_TIMEOUT_SECS) else {
        return false;
    };
    match client.get(GENERATE_204_URL).send().await {
        Ok(resp) => resp.status().is_success(),
        Err(_) => false,
    }
}

/// Runs direct vs tunnel IP lookup and IPv6 leak check.
pub async fn run_ip_diagnostics(
    port: u16,
    is_connected: bool,
    tun_enabled: bool,
) -> DiagnosticsResult {
    let checked_at_unix = unix_now();
    let direct_ip_client = build_direct_client(IP_LOOKUP_TIMEOUT_SECS).ok();
    let direct_v6_client = build_direct_client(IPV6_CHECK_TIMEOUT_SECS).ok();

    let (direct_ip, direct_country) = match direct_ip_client.as_ref() {
        Some(c) => lookup_ip_and_country(c).await,
        None => (None, None),
    };

    let (tunnel_ip, tunnel_country, tunnel_v6) = if is_connected && port > 0 {
        let proxy_ip_client = build_proxy_client(port, IP_LOOKUP_TIMEOUT_SECS).ok();
        let proxy_v6_client = build_proxy_client(port, IPV6_CHECK_TIMEOUT_SECS).ok();
        let (tip, tcc) = match proxy_ip_client.as_ref() {
            Some(c) => lookup_ip_and_country(c).await,
            None => (None, None),
        };
        let tv6 = match proxy_v6_client.as_ref() {
            Some(c) => lookup_ipv6(c).await,
            None => None,
        };
        (tip, tcc, tv6)
    } else {
        (None, None, None)
    };

    let direct_v6 = if is_connected {
        match direct_v6_client.as_ref() {
            Some(c) => lookup_ipv6(c).await,
            None => None,
        }
    } else {
        None
    };

    let (dns_leak_warning, ipv6_leak_warning) = evaluate_leak_warnings(
        direct_ip.as_deref(),
        tunnel_ip.as_deref(),
        direct_v6.as_deref(),
        tunnel_v6.as_deref(),
        is_connected,
        tun_enabled,
    );

    let mut result = DiagnosticsResult {
        direct_ip,
        direct_country,
        tunnel_ip,
        tunnel_country,
        dns_leak_warning,
        ipv6_leak_warning,
        speed_mbps: None,
        summary: String::new(),
        checked_at_unix,
    };
    result.summary = format_diagnostics_summary(&result, is_connected);
    result
}

/// Runs a lightweight ~5 MB download speedtest through the active proxy port.
/// Reuses `smart::probe_proxy_throughput` and falls back to CacheFly 5 MB test if needed.
pub async fn run_speedtest(port: u16) -> Result<f64, String> {
    if port == 0 {
        return Err("Proxy port is unavailable".to_string());
    }

    let primary = probe_proxy_throughput(port, SPEEDTEST_TARGET_BYTES).await;
    if primary.error.is_none() && primary.bytes_downloaded > 0 {
        return Ok(primary.download_mbps);
    }

    let client = build_proxy_client(port, FALLBACK_SPEEDTEST_TIMEOUT_SECS)?;
    let started = Instant::now();
    let resp = client
        .get(FALLBACK_SPEEDTEST_URL)
        .send()
        .await
        .map_err(|e| format!("Speedtest failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Speedtest HTTP {}", resp.status().as_u16()));
    }

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut first_byte_at: Option<Instant> = None;

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| format!("Speedtest stream error: {e}"))?;
        if !chunk.is_empty() {
            if first_byte_at.is_none() {
                first_byte_at = Some(Instant::now());
            }
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded >= SPEEDTEST_TARGET_BYTES {
                break;
            }
        }
    }

    if downloaded == 0 {
        return Err(primary
            .error
            .unwrap_or_else(|| "Speedtest received 0 bytes".to_string()));
    }

    let elapsed = first_byte_at.unwrap_or(started).elapsed();
    Ok(calculate_mbps(downloaded.min(SPEEDTEST_TARGET_BYTES), elapsed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_ipwho_payload_variants() {
        let ok = json!({
            "success": true,
            "ip": "198.51.100.42",
            "country_code": "DE",
            "country": "Germany"
        });
        assert_eq!(
            parse_ipwho_json(&ok),
            Some(("198.51.100.42".to_string(), Some("DE".to_string())))
        );

        let fallback_country = json!({
            "ip": "203.0.113.5",
            "country": "Netherlands"
        });
        assert_eq!(
            parse_ipwho_json(&fallback_country),
            Some(("203.0.113.5".to_string(), Some("Netherlands".to_string())))
        );

        let failed = json!({ "success": false, "message": "rate limit" });
        assert_eq!(parse_ipwho_json(&failed), None);
    }

    #[test]
    fn parses_ipify_payload() {
        assert_eq!(
            parse_ipify_json(&json!({ "ip": "2001:db8::1" })),
            Some("2001:db8::1".to_string())
        );
        assert_eq!(parse_ipify_json(&json!({ "ip": "   " })), None);
    }

    #[test]
    fn evaluates_leak_warnings_honestly() {
        // Disconnected: never warn
        assert_eq!(
            evaluate_leak_warnings(Some("1.1.1.1"), Some("1.1.1.1"), Some("2001:db8::1"), None, false, true),
            (false, false)
        );
        // Same IPv4 while connected: dns/ip leak warning
        assert_eq!(
            evaluate_leak_warnings(Some("1.2.3.4"), Some("1.2.3.4"), None, None, true, false),
            (true, false)
        );
        // Different IPv4, direct IPv6 exposed under TUN with no tunnel IPv6
        assert_eq!(
            evaluate_leak_warnings(
                Some("1.2.3.4"),
                Some("5.6.7.8"),
                Some("2001:db8::9"),
                None,
                true,
                true
            ),
            (false, true)
        );
        // Same IPv6 direct and tunnel while connected
        assert_eq!(
            evaluate_leak_warnings(
                Some("1.2.3.4"),
                Some("5.6.7.8"),
                Some("2001:db8::9"),
                Some("2001:db8::9"),
                true,
                false
            ),
            (false, true)
        );
        // Clean tunnel
        assert_eq!(
            evaluate_leak_warnings(
                Some("1.2.3.4"),
                Some("5.6.7.8"),
                Some("2001:db8::9"),
                Some("2001:db8::aa"),
                true,
                true
            ),
            (false, false)
        );
    }

    #[test]
    fn formats_summary_without_mentions_of_legacy_brands() {
        let res = DiagnosticsResult {
            direct_ip: Some("1.2.3.4".to_string()),
            direct_country: Some("RU".to_string()),
            tunnel_ip: Some("5.6.7.8".to_string()),
            tunnel_country: Some("DE".to_string()),
            dns_leak_warning: false,
            ipv6_leak_warning: false,
            speed_mbps: Some(42.5),
            summary: String::new(),
            checked_at_unix: 100,
        };
        let summary = format_diagnostics_summary(&res, true);
        assert!(summary.contains("Direct: 1.2.3.4 (RU)"));
        assert!(summary.contains("Tunnel: 5.6.7.8 (DE)"));
        assert!(summary.contains("42.5 Mbps"));
        assert!(summary.contains("No leaks detected"));
    }
}
