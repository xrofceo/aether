use crate::elevation;
use crate::sidecar::{SidecarManager, SidecarStatus};
use crate::sysproxy::SysProxyManager;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, Position, Size, State};
use core_client::{
    EventStreamClient, LogLine, LogStreamClient, LogsResponse, Profile as CoreProfile,
    RouteDetail, RouteRule as CoreRouteRule, Status as CoreCoreStatus, CoreClient,
};
use tokio::sync::watch;

pub const MINI_WIDTH: f64 = 280.0;
pub const MINI_HEIGHT: f64 = 44.0;
pub const COMPACT_WIDTH: f64 = 380.0;
pub const PRO_WIDTH: f64 = 980.0;
pub const WINDOW_HEIGHT: f64 = 580.0;
const DEFAULT_INBOUND_PORT: u16 = 2080;

pub const EVENT_CORE_STATUS: &str = "aether://core-status";
pub const EVENT_EVENTS: &str = "aether://events";
pub const EVENT_LOGS: &str = "aether://logs";
pub const EVENT_STATS: &str = "aether://stats";
pub const EVENT_URL_TEST: &str = "aether://url-test";

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    Mini,
    Compact,
    Pro,
}

pub struct RuntimeTracker {
    pub connected_since: Mutex<Option<Instant>>,
    pub inbound_port: Mutex<u16>,
    pub allow_lan: Mutex<bool>,
    pub active_url_test_job: Mutex<Option<i64>>,
    pub stream_cancel: Mutex<Option<watch::Sender<bool>>>,
    pub last_sysproxy_enabled: Mutex<bool>,
    /// When TUN is off, automatically route Windows traffic via native System Proxy on connect.
    /// Defaults to `true` so clicking Connect immediately routes browser/system traffic through VPN.
    pub auto_sysproxy_on_connect: Mutex<bool>,
}

impl Default for RuntimeTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeTracker {
    pub fn new() -> Self {
        Self {
            connected_since: Mutex::new(None),
            inbound_port: Mutex::new(DEFAULT_INBOUND_PORT),
            allow_lan: Mutex::new(false),
            active_url_test_job: Mutex::new(None),
            stream_cancel: Mutex::new(None),
            last_sysproxy_enabled: Mutex::new(false),
            auto_sysproxy_on_connect: Mutex::new(true),
        }
    }

    pub fn cancel_streams(&self) {
        if let Ok(mut guard) = self.stream_cancel.lock() {
            if let Some(tx) = guard.take() {
                let _ = tx.send(true);
            }
        }
    }

    pub fn set_connected(&self, is_connected: bool) {
        if let Ok(mut guard) = self.connected_since.lock() {
            if is_connected {
                if guard.is_none() {
                    *guard = Some(Instant::now());
                }
            } else {
                *guard = None;
            }
        }
    }

    pub fn uptime_seconds(&self) -> u64 {
        self.connected_since
            .lock()
            .ok()
            .and_then(|g| g.map(|since| since.elapsed().as_secs()))
            .unwrap_or(0)
    }

    pub fn set_inbound_port(&self, port: u16) {
        if port > 0 {
            if let Ok(mut guard) = self.inbound_port.lock() {
                *guard = port;
            }
        }
    }

    pub fn inbound_port(&self) -> u16 {
        self.inbound_port
            .lock()
            .map(|g| *g)
            .unwrap_or(DEFAULT_INBOUND_PORT)
    }

    pub fn set_allow_lan(&self, allow: bool) {
        if let Ok(mut guard) = self.allow_lan.lock() {
            *guard = allow;
        }
    }

    pub fn allow_lan(&self) -> bool {
        self.allow_lan.lock().map(|g| *g).unwrap_or(false)
    }

    pub fn set_last_sysproxy_enabled(&self, enabled: bool) {
        if let Ok(mut guard) = self.last_sysproxy_enabled.lock() {
            *guard = enabled;
        }
    }

    pub fn set_auto_sysproxy_on_connect(&self, enabled: bool) {
        if let Ok(mut guard) = self.auto_sysproxy_on_connect.lock() {
            *guard = enabled;
        }
    }

    pub fn auto_sysproxy_on_connect(&self) -> bool {
        self.auto_sysproxy_on_connect
            .lock()
            .map(|g| *g)
            .unwrap_or(true)
    }
}

// ============================================================================
// Frontend DTOs (exact camelCase contract matching src/api/coreAdapter.ts)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDto {
    pub id: i64,
    pub group_id: i64,
    pub name: String,
    pub country_code: String,
    pub city: String,
    pub protocol: String,
    pub address: String,
    pub port: u16,
    pub latency_ms: Option<i64>,
    pub upload_bytes: i64,
    pub download_bytes: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share_link: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileGroupDto {
    pub id: i64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_updated_at: Option<String>,
    pub profile_count: u64,
    pub is_subscription: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteRuleDto {
    pub id: String,
    pub name: String,
    pub match_type: String,
    pub pattern: String,
    pub action: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteSimpleDto {
    pub proxy: String,
    pub direct: String,
    pub block: String,
    pub warp_bypass: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteSimplePatch {
    pub proxy: Option<String>,
    pub direct: Option<String>,
    pub block: Option<String>,
    pub warp_bypass: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteProfileDto {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub is_active: bool,
    pub rules: Vec<RouteRuleDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simple: Option<RouteSimpleDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_outbound: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficStatsDto {
    pub upload_speed_bps: u64,
    pub download_speed_bps: u64,
    pub total_upload_bytes: u64,
    pub total_download_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStatsDto {
    pub uptime_seconds: u64,
    pub traffic: TrafficStatsDto,
    pub active_connections_count: u64,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveConnectionDto {
    pub id: String,
    pub destination: String,
    pub network: String,
    pub protocol: String,
    pub outbound: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_name: Option<String>,
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub started_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlTestResultDto {
    pub profile_id: i64,
    pub latency_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlTestJobDto {
    pub job_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<i64>,
    pub status: String,
    pub completed_count: usize,
    pub total_count: usize,
    pub results: Vec<UrlTestResultDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntryDto {
    pub id: u64,
    pub timestamp: String,
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreModesDto {
    pub tun_enabled: bool,
    pub system_proxy_enabled: bool,
    pub allow_lan: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreModesPatch {
    pub tun_enabled: Option<bool>,
    pub system_proxy_enabled: Option<bool>,
    pub allow_lan: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsDto {
    pub inbound_mixed_port: u16,
    pub remote_dns: String,
    pub direct_dns: String,
    pub mtu: u32,
    pub strict_route: bool,
    pub log_level: String,
    pub auto_connect: bool,
    pub start_minimized: bool,
    pub test_url: String,
    pub kill_switch: bool,
    pub warp_enabled: bool,
    pub warp_registered: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warp_endpoint: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsPatch {
    pub inbound_mixed_port: Option<u16>,
    pub remote_dns: Option<String>,
    pub direct_dns: Option<String>,
    pub mtu: Option<u32>,
    pub strict_route: Option<bool>,
    pub log_level: Option<String>,
    pub auto_connect: Option<bool>,
    pub start_minimized: Option<bool>,
    pub test_url: Option<String>,
    pub kill_switch: Option<bool>,
    pub warp_enabled: Option<bool>,
    pub warp_registered: Option<bool>,
    pub warp_endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreStatusDto {
    pub connection_state: String,
    pub active_profile_id: Option<i64>,
    pub active_route_profile_id: Option<i64>,
    pub core_version: String,
    pub modes: CoreModesDto,
    pub live_stats: LiveStatsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WarpRegisterResultDto {
    pub registered: bool,
    pub endpoint: String,
}

// ============================================================================
// Pure Mapping Helpers
// ============================================================================

fn map_connection_state(state: &str) -> &'static str {
    match state {
        "idle" => "disconnected",
        "connecting" => "connecting",
        "running" => "connected",
        "stopping" => "disconnecting",
        _ => "disconnected",
    }
}

fn map_protocol(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "vless" => "VLESS".to_string(),
        "vmess" => "VMESS".to_string(),
        "trojan" => "TROJAN".to_string(),
        "hysteria2" | "hy2" | "hysteria" => "HYSTERIA2".to_string(),
        "tuic" => "TUIC".to_string(),
        "wireguard" | "wg" => "WIREGUARD".to_string(),
        "shadowsocks" | "ss" => "SHADOWSOCKS".to_string(),
        "naive" => "NAIVE".to_string(),
        "socks" | "socks5" => "SOCKS".to_string(),
        "http" => "HTTP".to_string(),
        "ssh" => "SSH".to_string(),
        "anytls" => "ANYTLS".to_string(),
        "mieru" => "MIERU".to_string(),
        "openvpn" => "OPENVPN".to_string(),
        "openconnect" => "OPENCONNECT".to_string(),
        "ikev2" => "IKEV2".to_string(),
        "sstp" => "SSTP".to_string(),
        "tailscale" => "TAILSCALE".to_string(),
        "netbird" => "NETBIRD".to_string(),
        "masque" => "MASQUE".to_string(),
        "chain" => "CHAIN".to_string(),
        "autoselector" | "auto" => "AUTO".to_string(),
        "custom" => "CUSTOM".to_string(),
        other if other.contains("xray") => "XRAY".to_string(),
        other if other.contains("sing") => "SING-BOX".to_string(),
        "" => "OTHER".to_string(),
        other => other.to_ascii_uppercase().chars().take(12).collect(),
    }
}

fn map_latency(ms: i64) -> Option<i64> {
    if ms > 0 {
        Some(ms)
    } else {
        None
    }
}

/// Decodes a leading pair of Unicode Regional Indicator Symbols (e.g. `🇩🇪`)
/// into a 2-letter uppercase ISO code (e.g. `"DE"`) and returns the remaining slice.
fn extract_flag_emoji_prefix(input: &str) -> Option<(String, &str)> {
    let mut chars = input.char_indices();
    let (_, c1) = chars.next()?;
    let (_, c2) = chars.next()?;
    let is_ri = |c: char| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c);
    if !is_ri(c1) || !is_ri(c2) {
        return None;
    }
    let b1 = (c1 as u32 - 0x1F1E6) as u8 + b'A';
    let b2 = (c2 as u32 - 0x1F1E6) as u8 + b'A';
    let code = format!("{}{}", b1 as char, b2 as char);
    let rest_offset = c1.len_utf8() + c2.len_utf8();
    let rest = input[rest_offset..]
        .trim_start_matches(|c: char| c.is_whitespace() || c == '·' || c == '-' || c == '—' || c == '|')
        .trim();
    Some((code, rest))
}

fn parse_country_and_city(name: &str, country_hint: &str) -> (String, String) {
    let trimmed = name.trim();

    if let Some((cc, rest)) = extract_flag_emoji_prefix(trimmed) {
        let city = if rest.is_empty() {
            cc.clone()
        } else {
            rest.to_string()
        };
        return (cc, city);
    }

    for sep in [" · ", "·", " - ", " — ", ": "] {
        if let Some((left, right)) = trimmed.split_once(sep) {
            let cc = left.trim();
            let city = right.trim();
            if cc.len() == 2 && cc.chars().all(|c| c.is_ascii_alphabetic()) && !city.is_empty() {
                return (cc.to_ascii_uppercase(), city.to_string());
            }
        }
    }

    if !country_hint.trim().is_empty() {
        let cc = country_hint.trim().to_ascii_uppercase();
        return (cc, trimmed.to_string());
    }

    if let Some((first, rest)) = trimmed.split_once(' ') {
        if first.len() == 2 && first.chars().all(|c| c.is_ascii_alphabetic()) && !rest.trim().is_empty()
        {
            return (first.to_ascii_uppercase(), rest.trim().to_string());
        }
    }

    (String::new(), trimmed.to_string())
}

fn parse_host_port(addr: &str) -> (String, u16) {
    let trimmed = addr.trim();
    if let Some(stripped) = trimmed.strip_prefix('[') {
        if let Some((host, rest)) = stripped.split_once("]:") {
            let port = rest.parse::<u16>().unwrap_or(0);
            return (host.to_string(), port);
        }
    }
    if let Some((host, port_str)) = trimmed.rsplit_once(':') {
        if let Ok(port) = port_str.parse::<u16>() {
            return (host.to_string(), port);
        }
    }
    (trimmed.to_string(), 0)
}

fn map_profile(p: &CoreProfile) -> ProfileDto {
    let (country_code, city) = parse_country_and_city(&p.name, &p.country);
    let display_name = if !country_code.is_empty() && city != p.name {
        format!("{country_code} · {city}")
    } else {
        p.name.clone()
    };
    let (address, port) = parse_host_port(&p.address);
    ProfileDto {
        id: p.id,
        group_id: p.group,
        name: display_name,
        country_code,
        city,
        protocol: map_protocol(&p.profile_type),
        address,
        port,
        latency_ms: map_latency(p.latency_ms),
        upload_bytes: p.traffic_up.max(0),
        download_bytes: p.traffic_down.max(0),
        share_link: None,
    }
}

fn unix_secs_to_iso(ts: i64) -> Option<String> {
    if ts <= 0 {
        return None;
    }
    let days = ts.div_euclid(86_400);
    let secs_of_day = ts.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil_from_days algorithm (UTC).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    Some(format!(
        "{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

fn unix_secs_to_hms(ts: i64) -> String {
    let secs = ts.max(0).rem_euclid(86_400);
    let hour = secs / 3600;
    let minute = (secs % 3600) / 60;
    let second = secs % 60;
    format!("{hour:02}:{minute:02}:{second:02}")
}

fn map_log_line(line: &LogLine) -> LogEntryDto {
    let text = line.text.trim();
    let lower = text.to_ascii_lowercase();
    let level = if lower.contains("error") || lower.contains("fatal") || lower.contains("fail") {
        "error"
    } else if lower.contains("warn") {
        "warn"
    } else if lower.contains("debug") || lower.contains("trace") {
        "debug"
    } else {
        "info"
    };

    let source = if lower.contains("tun") || lower.contains("wintun") {
        "tun"
    } else if lower.contains("dns") {
        "dns"
    } else if lower.contains("kill switch") || lower.contains("kill_switch") {
        "kill-switch"
    } else if lower.contains("api") || lower.contains("rpc") {
        "rpc"
    } else {
        "core"
    };

    LogEntryDto {
        id: line.seq,
        timestamp: unix_secs_to_hms(line.time),
        level: level.to_string(),
        source: source.to_string(),
        message: text.to_string(),
    }
}

fn outbound_to_action(outbound: i64) -> &'static str {
    match outbound {
        -2 => "direct",
        -3 => "block",
        _ => "proxy",
    }
}

fn action_to_outbound(action: &str) -> i64 {
    match action {
        "direct" => -2,
        "block" => -3,
        _ => -1,
    }
}

fn join_attr_list(attrs: &Map<String, Value>, key: &str) -> Option<String> {
    let arr = attrs.get(key)?.as_array()?;
    let items: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
    if items.is_empty() {
        None
    } else {
        Some(items.join(", "))
    }
}

fn map_route_rule(idx: usize, rule: &CoreRouteRule) -> RouteRuleDto {
    let attrs = &rule.attributes;
    let (match_type, pattern) = if let Some(v) = join_attr_list(attrs, "domain_suffix") {
        ("domain", v)
    } else if let Some(v) = join_attr_list(attrs, "domain") {
        ("domain", v)
    } else if let Some(v) = join_attr_list(attrs, "domain_keyword") {
        ("domain", v)
    } else if let Some(v) = join_attr_list(attrs, "rule_set") {
        let mt = if v.contains("geoip") { "geoip" } else { "geosite" };
        (mt, v)
    } else if let Some(v) = join_attr_list(attrs, "ip_cidr") {
        ("ip", v)
    } else if let Some(v) = join_attr_list(attrs, "process_name") {
        ("process", v)
    } else if let Some(v) = attrs.get("protocol").and_then(Value::as_str) {
        ("domain", v.to_string())
    } else {
        ("domain", String::new())
    };

    let action = if let Some(act_str) = attrs.get("action").and_then(Value::as_str) {
        match act_str {
            "reject" => "block",
            "bypass" => "direct",
            _ => attrs
                .get("outbound")
                .and_then(Value::as_i64)
                .map(outbound_to_action)
                .unwrap_or("proxy"),
        }
    } else {
        attrs
            .get("outbound")
            .and_then(Value::as_i64)
            .map(outbound_to_action)
            .unwrap_or("proxy")
    };

    let id = if rule.name.trim().is_empty() {
        format!("rule-{idx}")
    } else {
        rule.name.clone()
    };

    RouteRuleDto {
        id,
        name: if rule.name.trim().is_empty() {
            format!("Rule {}", idx + 1)
        } else {
            rule.name.clone()
        },
        match_type: match_type.to_string(),
        pattern,
        action: action.to_string(),
        enabled: !rule.disabled,
    }
}

fn map_route_detail(detail: &RouteDetail) -> RouteProfileDto {
    let description = match detail.kind.as_str() {
        "raw" => "Custom raw routing configuration".to_string(),
        "remote" => "Remote managed routing rules".to_string(),
        _ => format!("{} rule(s)", detail.rules.len()),
    };

    RouteProfileDto {
        id: detail.id,
        name: detail.name.clone(),
        description,
        is_active: detail.active,
        rules: detail
            .rules
            .iter()
            .enumerate()
            .map(|(idx, r)| map_route_rule(idx, r))
            .collect(),
        simple: Some(RouteSimpleDto {
            proxy: detail.simple.proxy.clone(),
            direct: detail.simple.direct.clone(),
            block: detail.simple.block.clone(),
            warp_bypass: detail.simple.warp_bypass.clone(),
        }),
        default_outbound: Some(detail.default_outbound),
        kind: Some(detail.kind.clone()),
    }
}

fn build_core_rule_from_dto(dto: &RouteRuleDto) -> CoreRouteRule {
    let mut attrs = Map::new();
    let patterns: Vec<Value> = dto
        .pattern
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| Value::String(s.to_string()))
        .collect();

    if !patterns.is_empty() {
        match dto.match_type.as_str() {
            "ip" => {
                attrs.insert("ip_cidr".to_string(), Value::Array(patterns));
            }
            "process" => {
                attrs.insert("process_name".to_string(), Value::Array(patterns));
            }
            "geosite" | "geoip" => {
                attrs.insert("rule_set".to_string(), Value::Array(patterns));
            }
            _ => {
                attrs.insert("domain_suffix".to_string(), Value::Array(patterns));
            }
        }
    }

    if dto.action == "block" {
        attrs.insert("action".to_string(), Value::String("reject".to_string()));
    } else {
        attrs.insert("action".to_string(), Value::String("route".to_string()));
        attrs.insert(
            "outbound".to_string(),
            json!(action_to_outbound(&dto.action)),
        );
    }

    CoreRouteRule {
        rule_type: "custom".to_string(),
        name: dto.name.clone(),
        disabled: !dto.enabled,
        attributes: attrs,
    }
}

fn map_status(
    core: &CoreCoreStatus,
    tracker: &RuntimeTracker,
    sysproxy: &SysProxyManager,
    live: Option<&core_client::LiveStats>,
) -> CoreStatusDto {
    let connection_state = map_connection_state(&core.state);
    let is_connected = connection_state == "connected";
    tracker.set_connected(is_connected);

    if let Some(ref inbound) = core.inbound {
        tracker.set_inbound_port(inbound.port);
        let is_lan = inbound.address == "0.0.0.0" || inbound.address == "::";
        tracker.set_allow_lan(is_lan);
    }

    let (up_bps, down_bps) = live
        .map(|s| (s.proxy.up, s.proxy.down))
        .unwrap_or((0, 0));

    let (total_up, total_down) = core
        .profile
        .as_ref()
        .map(|p| (p.traffic_up.max(0) as u64, p.traffic_down.max(0) as u64))
        .unwrap_or((0, 0));

    // Keep TUN and System Proxy strictly mutually exclusive to prevent double-proxying
    // and divergent routing decisions between mixed-in and tun-in.
    if core.tun && sysproxy.is_enabled() {
        let _ = sysproxy.disable();
        tracker.set_last_sysproxy_enabled(false);
        tracker.set_auto_sysproxy_on_connect(false);
    }

    CoreStatusDto {
        connection_state: connection_state.to_string(),
        active_profile_id: core
            .profile
            .as_ref()
            .map(|p| p.id)
            .or_else(|| (core.last_profile_id >= 0).then_some(core.last_profile_id)),
        active_route_profile_id: core.route.as_ref().map(|r| r.id),
        core_version: if core.version.trim().is_empty() {
            "Aether Core".to_string()
        } else {
            format!("Aether Core {}", core.version)
        },
        modes: CoreModesDto {
            tun_enabled: core.tun,
            system_proxy_enabled: sysproxy.is_enabled(),
            allow_lan: tracker.allow_lan(),
        },
        live_stats: LiveStatsDto {
            uptime_seconds: if is_connected {
                tracker.uptime_seconds()
            } else {
                0
            },
            traffic: TrafficStatsDto {
                upload_speed_bps: up_bps,
                download_speed_bps: down_bps,
                total_upload_bytes: total_up,
                total_download_bytes: total_down,
            },
            active_connections_count: 0,
            memory_bytes: 0,
        },
    }
}

fn map_settings(
    map: &Map<String, Value>,
    warp: Option<&core_client::WarpStatus>,
) -> AppSettingsDto {
    let get_str = |k: &str, def: &str| {
        map.get(k)
            .and_then(Value::as_str)
            .unwrap_or(def)
            .to_string()
    };
    let get_u64 = |k: &str, def: u64| map.get(k).and_then(Value::as_u64).unwrap_or(def);
    let get_bool = |k: &str, def: bool| map.get(k).and_then(Value::as_bool).unwrap_or(def);

    let log_level = match get_str("log_level", "info").to_ascii_lowercase().as_str() {
        "trace" | "debug" => "debug",
        "warn" | "warning" => "warn",
        "error" | "fatal" | "panic" => "error",
        _ => "info",
    };

    AppSettingsDto {
        inbound_mixed_port: get_u64("inbound_port", DEFAULT_INBOUND_PORT as u64) as u16,
        remote_dns: get_str("remote_dns", "https://dns.google/dns-query"),
        direct_dns: get_str("direct_dns", "localhost"),
        mtu: get_u64("tun_mtu", 1500) as u32,
        strict_route: get_bool("tun_strict_route", true),
        log_level: log_level.to_string(),
        auto_connect: get_bool("remember_enable", false),
        start_minimized: false,
        test_url: get_str("test_url", "https://www.gstatic.com/generate_204"),
        kill_switch: get_bool("kill_switch", false),
        warp_enabled: warp.map(|w| w.enabled).unwrap_or(false),
        warp_registered: warp.map(|w| w.configured).unwrap_or(false),
        warp_endpoint: warp
            .filter(|w| !w.endpoint.is_empty())
            .map(|w| w.endpoint.clone()),
    }
}

fn map_url_test_job(job: &core_client::TestJob) -> UrlTestJobDto {
    let status = match job.state.as_str() {
        "done" => "completed",
        "cancelled" => "cancelled",
        _ => "running",
    };

    let results: Vec<UrlTestResultDto> = job
        .results
        .as_ref()
        .map(|profiles| {
            profiles
                .iter()
                .map(|p| {
                    let latency_ms = map_latency(p.latency_ms);
                    let error = if latency_ms.is_none() && p.latency_ms < 0 {
                        Some("Timeout or unreachable".to_string())
                    } else {
                        None
                    };
                    UrlTestResultDto {
                        profile_id: p.id,
                        latency_ms,
                        error,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let total_count = job.profile_ids.len();
    let completed_count = if status == "completed" {
        total_count
    } else {
        results.len().min(total_count)
    };

    UrlTestJobDto {
        job_id: job.id.to_string(),
        group_id: None,
        status: status.to_string(),
        completed_count,
        total_count,
        results,
    }
}

fn require_client(sidecar: &SidecarManager) -> Result<CoreClient, String> {
    sidecar.client()
}

// ============================================================================
// Cancellable Background Stream Tasks
// ============================================================================

pub fn spawn_streams(app: AppHandle, sidecar: SidecarManager, tracker: &RuntimeTracker) {
    let Some(config) = sidecar.client_config() else {
        return;
    };
    let Ok(stats_client) = sidecar.client() else {
        return;
    };

    tracker.cancel_streams();
    let (cancel_tx, cancel_rx) = watch::channel(false);
    if let Ok(mut guard) = tracker.stream_cancel.lock() {
        *guard = Some(cancel_tx);
    }

    // 1. Events stream task (dedicated TCP socket)
    {
        let app_ev = app.clone();
        let cfg = config.clone();
        let mut rx = cancel_rx.clone();
        tauri::async_runtime::spawn(async move {
            let mut stream = EventStreamClient::new(cfg);
            loop {
                if *rx.borrow() {
                    break;
                }
                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() {
                            break;
                        }
                    }
                    res = stream.next_events(25) => {
                        match res {
                            Ok(ev) if !ev.changes.is_empty() => {
                                let _ = app_ev.emit(EVENT_EVENTS, &ev.changes);
                            }
                            Ok(_) => {}
                            Err(_) => {
                                tokio::select! {
                                    _ = rx.changed() => {
                                        if *rx.borrow() { break; }
                                    }
                                    _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    // 2. Logs stream task (dedicated TCP socket)
    {
        let app_log = app.clone();
        let cfg = config.clone();
        let mut rx = cancel_rx.clone();
        tauri::async_runtime::spawn(async move {
            let mut stream = LogStreamClient::new(cfg);
            loop {
                if *rx.borrow() {
                    break;
                }
                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() {
                            break;
                        }
                    }
                    res = stream.next_logs(100, 25) => {
                        match res {
                            Ok(resp) if !resp.lines.is_empty() => {
                                let mapped: Vec<LogEntryDto> =
                                    resp.lines.iter().map(map_log_line).collect();
                                let _ = app_log.emit(EVENT_LOGS, &mapped);
                            }
                            Ok(_) => {}
                            Err(_) => {
                                tokio::select! {
                                    _ = rx.changed() => {
                                        if *rx.borrow() { break; }
                                    }
                                    _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    // 3. Live stats polling task (500ms connected, 2000ms idle)
    {
        let app_stats = app;
        let mut rx = cancel_rx;
        tauri::async_runtime::spawn(async move {
            loop {
                if *rx.borrow() {
                    break;
                }

                let (is_connected, uptime_seconds) = app_stats
                    .try_state::<RuntimeTracker>()
                    .map(|t| {
                        let up = t.uptime_seconds();
                        let connected = t
                            .connected_since
                            .lock()
                            .ok()
                            .map(|g| g.is_some())
                            .unwrap_or(false);
                        (connected, up)
                    })
                    .unwrap_or((false, 0));

                if let Ok(live) = stats_client.get_live_stats().await {
                    let payload = LiveStatsDto {
                        uptime_seconds: if is_connected { uptime_seconds } else { 0 },
                        traffic: TrafficStatsDto {
                            upload_speed_bps: live.proxy.up,
                            download_speed_bps: live.proxy.down,
                            total_upload_bytes: 0,
                            total_download_bytes: 0,
                        },
                        active_connections_count: 0,
                        memory_bytes: 0,
                    };
                    let _ = app_stats.emit(EVENT_STATS, &payload);
                }

                let delay = if is_connected {
                    Duration::from_millis(1000)
                } else {
                    Duration::from_millis(3000)
                };

                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() {
                            break;
                        }
                    }
                    _ = tokio::time::sleep(delay) => {}
                }
            }
        });
    }
}

// ============================================================================
// Window, Elevation & Sidecar Commands
// ============================================================================

#[tauri::command]
pub fn set_window_mode(app: AppHandle, mode: WindowMode) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;

    let prev_pos = window.outer_position().ok();
    let (width, height, is_mini) = match mode {
        WindowMode::Mini => (MINI_WIDTH, MINI_HEIGHT, true),
        WindowMode::Compact => (COMPACT_WIDTH, WINDOW_HEIGHT, false),
        WindowMode::Pro => (PRO_WIDTH, WINDOW_HEIGHT, false),
    };

    let _ = window.set_always_on_top(is_mini);
    let _ = window.set_skip_taskbar(is_mini);

    window
        .set_size(Size::Logical(LogicalSize::new(width, height)))
        .map_err(|err| err.to_string())?;

    if let Some(pos) = prev_pos {
        let _ = window.set_position(Position::Physical(pos));
    }

    Ok(())
}

#[tauri::command]
pub fn hide_to_tray(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        crate::tray::handle_window_close(&window);
    }
    Ok(())
}

#[tauri::command]
pub fn get_sidecar_status(state: State<'_, SidecarManager>) -> Result<SidecarStatus, String> {
    Ok(state.status())
}

#[tauri::command]
pub fn is_elevated() -> bool {
    elevation::is_elevated()
}

#[tauri::command]
pub async fn relaunch_as_admin(
    app: AppHandle,
    sidecar: State<'_, SidecarManager>,
    sysproxy: State<'_, SysProxyManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<(), String> {
    // Launch the elevated copy FIRST (if user cancels UAC, current app stays alive cleanly!).
    elevation::relaunch_as_admin()?;
    tracker.cancel_streams();
    let _ = sysproxy.disable();
    sidecar.shutdown().await;
    app.exit(0);
    Ok(())
}

// ============================================================================
// Connection & Mode Commands
// ============================================================================

#[tauri::command]
pub async fn core_get_status(
    sidecar: State<'_, SidecarManager>,
    sysproxy: State<'_, SysProxyManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<CoreStatusDto, String> {
    let client = require_client(&sidecar)?;
    let status = client.get_status().await.map_err(|e| e.to_string())?;
    let live = client.get_live_stats().await.ok();
    Ok(map_status(&status, &tracker, &sysproxy, live.as_ref()))
}

#[tauri::command]
pub async fn core_connect(
    profile_id: i64,
    sidecar: State<'_, SidecarManager>,
    sysproxy: State<'_, SysProxyManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<CoreStatusDto, String> {
    let client = require_client(&sidecar)?;
    let status = client
        .connect_profile(profile_id, true, 30)
        .await
        .map_err(|e| e.to_string())?;

    // Track Core's actual mixed inbound port.
    let inbound_port = status
        .inbound
        .as_ref()
        .filter(|ib| ib.enabled && ib.port > 0)
        .map(|ib| {
            tracker.set_inbound_port(ib.port);
            ib.port
        })
        .unwrap_or_else(|| tracker.inbound_port());

    // When connected without TUN, automatically activate native Windows System Proxy
    // so browser & OS traffic immediately routes through the VPN tunnel instead of staying DIRECT.
    // When TUN IS enabled, ensure any stale Windows System Proxy is cleared so traffic
    // is never double-routed through both mixed-in and tun-in.
    if status.tun {
        if sysproxy.is_enabled() {
            let _ = sysproxy.disable();
        }
        tracker.set_last_sysproxy_enabled(false);
        tracker.set_auto_sysproxy_on_connect(false);
    } else if status.state == "running" && tracker.auto_sysproxy_on_connect() {
        if let Err(err) = sysproxy.enable(inbound_port) {
            eprintln!("[Aether] Failed to auto-enable Windows system proxy on port {inbound_port}: {err}");
        } else {
            tracker.set_last_sysproxy_enabled(true);
        }
    }

    let live = client.get_live_stats().await.ok();
    Ok(map_status(&status, &tracker, &sysproxy, live.as_ref()))
}

#[tauri::command]
pub async fn core_disconnect(
    sidecar: State<'_, SidecarManager>,
    sysproxy: State<'_, SysProxyManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<CoreStatusDto, String> {
    // Always clean up Windows system proxy on disconnect so browsing never breaks,
    // while keeping `auto_sysproxy_on_connect` intact for the next reconnect.
    let _ = sysproxy.disable();
    tracker.set_last_sysproxy_enabled(false);
    tracker.set_connected(false);

    let client = require_client(&sidecar)?;
    let status = client
        .disconnect(true, 30)
        .await
        .map_err(|e| e.to_string())?;
    Ok(map_status(&status, &tracker, &sysproxy, None))
}

#[tauri::command]
pub async fn core_set_modes(
    modes: CoreModesPatch,
    sidecar: State<'_, SidecarManager>,
    sysproxy: State<'_, SysProxyManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<CoreModesDto, String> {
    let client = require_client(&sidecar)?;

    let mut tun_override: Option<bool> = None;

    // Intercept systemProxyEnabled locally — NEVER send system_proxy: true to headless Core!
    if let Some(enable_proxy) = modes.system_proxy_enabled {
        tracker.set_auto_sysproxy_on_connect(enable_proxy);
        if enable_proxy {
            // If user explicitly switches to System Proxy while TUN is active, turn TUN off
            // so traffic never hits both tun-in and mixed-in simultaneously.
            if modes.tun_enabled.is_none() {
                if let Ok(status) = client.get_status().await {
                    if status.tun {
                        tun_override = Some(false);
                    }
                }
            }
            let mut port = tracker.inbound_port();
            if let Ok(status) = client.get_status().await {
                if let Some(inbound) = status.inbound {
                    if inbound.port > 0 {
                        port = inbound.port;
                        tracker.set_inbound_port(port);
                    }
                }
            }
            sysproxy.enable(port)?;
            tracker.set_last_sysproxy_enabled(true);
        } else {
            sysproxy.disable()?;
            tracker.set_last_sysproxy_enabled(false);
        }
    }

    if let Some(allow_lan) = modes.allow_lan {
        let addr = if allow_lan { "0.0.0.0" } else { "127.0.0.1" };
        let mut patch = Map::new();
        patch.insert("inbound_address".to_string(), Value::String(addr.to_string()));
        client
            .put_settings(patch)
            .await
            .map_err(|e| e.to_string())?;
        tracker.set_allow_lan(allow_lan);
    }

    let tun_enabled = if let Some(tun) = modes.tun_enabled.or(tun_override) {
        let status = client
            .set_modes(Some(tun), None, true, 30)
            .await
            .map_err(|e| e.to_string())?;
        if status.tun {
            // TUN handles all L3 routing cleanly; disable redundant system proxy.
            let _ = sysproxy.disable();
            tracker.set_last_sysproxy_enabled(false);
            tracker.set_auto_sysproxy_on_connect(false);
        } else {
            // Turning TUN off restores automatic System Proxy routing.
            tracker.set_auto_sysproxy_on_connect(true);
            if status.state == "running" {
                let port = status
                    .inbound
                    .as_ref()
                    .filter(|ib| ib.port > 0)
                    .map(|ib| ib.port)
                    .unwrap_or_else(|| tracker.inbound_port());
                let _ = sysproxy.enable(port);
                tracker.set_last_sysproxy_enabled(true);
            }
        }
        status.tun
    } else {
        client
            .get_status()
            .await
            .map(|s| s.tun)
            .unwrap_or(false)
    };

    Ok(CoreModesDto {
        tun_enabled,
        system_proxy_enabled: sysproxy.is_enabled(),
        allow_lan: tracker.allow_lan(),
    })
}

// ============================================================================
// Groups & Profiles Commands
// ============================================================================

#[tauri::command]
pub async fn core_list_groups(
    sidecar: State<'_, SidecarManager>,
) -> Result<Vec<ProfileGroupDto>, String> {
    let client = require_client(&sidecar)?;
    let groups = client.list_groups().await.map_err(|e| e.to_string())?;
    Ok(groups
        .into_iter()
        .map(|g| ProfileGroupDto {
            id: g.id,
            name: g.name,
            url: None,
            last_updated_at: unix_secs_to_iso(g.updated_at),
            profile_count: g.profile_count,
            is_subscription: g.subscription,
        })
        .collect())
}

#[tauri::command]
pub async fn core_list_profiles(
    group_id: Option<i64>,
    sidecar: State<'_, SidecarManager>,
) -> Result<Vec<ProfileDto>, String> {
    let client = require_client(&sidecar)?;
    let profiles = client
        .list_profiles(group_id, None, None)
        .await
        .map_err(|e| e.to_string())?;
    Ok(profiles.iter().map(map_profile).collect())
}

#[tauri::command]
pub async fn core_import_profile(
    uri: String,
    group_id: Option<i64>,
    sidecar: State<'_, SidecarManager>,
) -> Result<ProfileDto, String> {
    let client = require_client(&sidecar)?;
    let trimmed = uri.trim();
    if trimmed.is_empty() {
        return Err("URI is empty".to_string());
    }

    let result = client
        .import_profiles(trimmed, group_id, true, 60)
        .await
        .map_err(|e| e.to_string())?;

    let imported_id = result
        .profile_ids
        .first()
        .copied()
        .ok_or_else(|| "No profile was imported".to_string())?;

    let profile = client
        .get_profile(imported_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(map_profile(&profile))
}

#[tauri::command]
pub async fn core_delete_profile(
    profile_id: i64,
    sidecar: State<'_, SidecarManager>,
) -> Result<(), String> {
    let client = require_client(&sidecar)?;
    client
        .delete_profiles(&[profile_id], true, 30)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn core_update_subscription(
    group_id: i64,
    sidecar: State<'_, SidecarManager>,
) -> Result<ProfileGroupDto, String> {
    let client = require_client(&sidecar)?;
    let val = client
        .update_group(group_id, true, 60)
        .await
        .map_err(|e| e.to_string())?;

    let resp: core_client::GroupUpdateResponse =
        serde_json::from_value(val).map_err(|e| e.to_string())?;
    if let Some(g) = resp.group {
        return Ok(ProfileGroupDto {
            id: g.id,
            name: g.name,
            url: None,
            last_updated_at: unix_secs_to_iso(g.updated_at),
            profile_count: g.profile_count,
            is_subscription: g.subscription,
        });
    }

    let groups = client.list_groups().await.map_err(|e| e.to_string())?;
    let g = groups
        .into_iter()
        .find(|item| item.id == group_id)
        .ok_or_else(|| "Group not found".to_string())?;
    Ok(ProfileGroupDto {
        id: g.id,
        name: g.name,
        url: None,
        last_updated_at: unix_secs_to_iso(g.updated_at),
        profile_count: g.profile_count,
        is_subscription: g.subscription,
    })
}

#[tauri::command]
pub async fn core_add_group(
    name: String,
    url: Option<String>,
    sidecar: State<'_, SidecarManager>,
) -> Result<ProfileGroupDto, String> {
    let client = require_client(&sidecar)?;
    let mut body = Map::new();
    body.insert("name".to_string(), Value::String(name.trim().to_string()));
    if let Some(ref sub_url) = url {
        let trimmed = sub_url.trim();
        if !trimmed.is_empty() {
            body.insert("url".to_string(), Value::String(trimmed.to_string()));
            body.insert("update".to_string(), Value::Bool(true));
        }
    }

    let val = client
        .create_group(Value::Object(body))
        .await
        .map_err(|e| e.to_string())?;
    let resp: core_client::GroupUpdateResponse =
        serde_json::from_value(val).map_err(|e| e.to_string())?;
    let g = resp
        .group
        .ok_or_else(|| "Group creation returned no group object".to_string())?;

    Ok(ProfileGroupDto {
        id: g.id,
        name: g.name,
        url,
        last_updated_at: unix_secs_to_iso(g.updated_at),
        profile_count: g.profile_count,
        is_subscription: g.subscription,
    })
}

#[tauri::command]
pub async fn core_delete_group(
    group_id: i64,
    sidecar: State<'_, SidecarManager>,
) -> Result<(), String> {
    let client = require_client(&sidecar)?;
    client
        .delete_group(group_id, true, 30)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

// ============================================================================
// Routing Commands
// ============================================================================

#[tauri::command]
pub async fn core_list_route_profiles(
    sidecar: State<'_, SidecarManager>,
) -> Result<Vec<RouteProfileDto>, String> {
    let client = require_client(&sidecar)?;
    let routes = client.list_routes().await.map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(routes.len());
    for r in routes {
        match client.get_route_detail(r.id).await {
            Ok(detail) => out.push(map_route_detail(&detail)),
            Err(_) => out.push(RouteProfileDto {
                id: r.id,
                name: r.name,
                description: r.kind.clone(),
                is_active: r.active,
                rules: Vec::new(),
                simple: None,
                default_outbound: None,
                kind: Some(r.kind),
            }),
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn core_set_active_route_profile(
    route_profile_id: i64,
    sidecar: State<'_, SidecarManager>,
) -> Result<RouteProfileDto, String> {
    let client = require_client(&sidecar)?;
    client
        .set_active_route(route_profile_id, true, 30)
        .await
        .map_err(|e| e.to_string())?;
    let detail = client
        .get_route_detail(route_profile_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(map_route_detail(&detail))
}

#[tauri::command]
pub async fn core_create_route_profile(
    name: String,
    default_outbound: Option<i64>,
    sidecar: State<'_, SidecarManager>,
) -> Result<RouteProfileDto, String> {
    let client = require_client(&sidecar)?;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Profile name is required".to_string());
    }
    let body = json!({
        "kind": "rules",
        "name": trimmed,
        "default_outbound": default_outbound.unwrap_or(-1),
    });
    let val = client.create_route(body).await.map_err(|e| e.to_string())?;
    let detail: RouteDetail = if let Some(route_val) = val.get("route") {
        serde_json::from_value(route_val.clone()).map_err(|e| e.to_string())?
    } else {
        serde_json::from_value(val).map_err(|e| e.to_string())?
    };
    Ok(map_route_detail(&detail))
}

#[tauri::command]
pub async fn core_update_route_simple(
    route_profile_id: i64,
    simple: RouteSimplePatch,
    default_outbound: Option<i64>,
    sidecar: State<'_, SidecarManager>,
) -> Result<RouteProfileDto, String> {
    let client = require_client(&sidecar)?;
    let mut simple_obj = Map::new();
    if let Some(v) = simple.proxy {
        simple_obj.insert("proxy".to_string(), Value::String(v));
    }
    if let Some(v) = simple.direct {
        simple_obj.insert("direct".to_string(), Value::String(v));
    }
    if let Some(v) = simple.block {
        simple_obj.insert("block".to_string(), Value::String(v));
    }
    if let Some(v) = simple.warp_bypass {
        simple_obj.insert("warp_bypass".to_string(), Value::String(v));
    }

    let mut body = Map::new();
    if !simple_obj.is_empty() {
        body.insert("simple".to_string(), Value::Object(simple_obj));
    }
    if let Some(out) = default_outbound {
        body.insert("default_outbound".to_string(), json!(out));
    }

    let val = client
        .update_route(route_profile_id, Value::Object(body))
        .await
        .map_err(|e| e.to_string())?;

    let restart_needed = val
        .get("restart_needed")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    // If the active running tunnel uses this routing profile, restart the profile seamlessly
    // so newly added rules (e.g. "RU без VPN") take effect right away.
    if restart_needed {
        if let Ok(status) = client.get_status().await {
            if status.state == "running" {
                if let Some(running) = status.profile {
                    if client
                        .connect_profile_with_options(running.id, true, true, 30)
                        .await
                        .is_err()
                    {
                        let _ = client.disconnect(true, 30).await;
                        let _ = client.connect_profile(running.id, true, 30).await;
                    }
                }
            }
        }
    }

    let updated = client
        .get_route_detail(route_profile_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(map_route_detail(&updated))
}

#[tauri::command]
pub async fn core_delete_route_profile(
    route_profile_id: i64,
    sidecar: State<'_, SidecarManager>,
) -> Result<(), String> {
    let client = require_client(&sidecar)?;
    client
        .delete_route(route_profile_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn core_save_route_rule(
    route_profile_id: i64,
    rule: RouteRuleDto,
    sidecar: State<'_, SidecarManager>,
) -> Result<RouteProfileDto, String> {
    let client = require_client(&sidecar)?;
    let mut detail = client
        .get_route_detail(route_profile_id)
        .await
        .map_err(|e| e.to_string())?;

    let mut replaced = false;
    for (idx, existing) in detail.rules.iter_mut().enumerate() {
        let existing_id = if existing.name.trim().is_empty() {
            format!("rule-{idx}")
        } else {
            existing.name.clone()
        };
        if existing_id == rule.id || existing.name == rule.name {
            existing.disabled = !rule.enabled;
            if existing.rule_type == "custom" {
                let updated = build_core_rule_from_dto(&rule);
                existing.name = updated.name;
                existing.attributes = updated.attributes;
            }
            replaced = true;
            break;
        }
    }

    if !replaced {
        detail.rules.push(build_core_rule_from_dto(&rule));
    }

    let body = json!({
        "rules": detail.rules,
    });
    client
        .update_route(route_profile_id, body)
        .await
        .map_err(|e| e.to_string())?;

    let updated = client
        .get_route_detail(route_profile_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(map_route_detail(&updated))
}

#[tauri::command]
pub async fn core_update_rule_sets(sidecar: State<'_, SidecarManager>) -> Result<String, String> {
    let client = require_client(&sidecar)?;
    let val = client
        .update_rule_sets(true, 90)
        .await
        .map_err(|e| e.to_string())?;
    let resp: core_client::RuleSetsUpdateResponse =
        serde_json::from_value(val).map_err(|e| e.to_string())?;
    Ok(format!("Updated {} rule-set(s)", resp.updated))
}

#[tauri::command]
pub async fn core_update_geo_assets(sidecar: State<'_, SidecarManager>) -> Result<String, String> {
    let client = require_client(&sidecar)?;
    let val = client
        .update_geo_assets(None, false, true, 300)
        .await
        .map_err(|e| e.to_string())?;
    let resp: core_client::GeoAssetsUpdateResponse =
        serde_json::from_value(val).map_err(|e| e.to_string())?;
    let ok_count = resp.files.iter().filter(|f| f.ok).count();
    Ok(format!("Updated {ok_count}/{} geo asset(s)", resp.files.len()))
}

// ============================================================================
// URL Latency Tests
// ============================================================================

#[tauri::command]
pub async fn core_start_url_test(
    profile_ids: Option<Vec<i64>>,
    app: AppHandle,
    sidecar: State<'_, SidecarManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<UrlTestJobDto, String> {
    let client = require_client(&sidecar)?;

    let target_ids = match profile_ids {
        Some(ids) if !ids.is_empty() => ids,
        _ => {
            let profiles = client
                .list_profiles(None, None, None)
                .await
                .map_err(|e| e.to_string())?;
            profiles.into_iter().map(|p| p.id).collect()
        }
    };

    if target_ids.is_empty() {
        return Ok(UrlTestJobDto {
            job_id: "0".to_string(),
            group_id: None,
            status: "completed".to_string(),
            completed_count: 0,
            total_count: 0,
            results: Vec::new(),
        });
    }

    let body = json!({
        "kind": "latency",
        "profiles": target_ids,
        "wait": false,
    });
    let mut job = client
        .start_test(body, 60)
        .await
        .map_err(|e| e.to_string())?;

    if let Ok(mut guard) = tracker.active_url_test_job.lock() {
        *guard = Some(job.id);
    }

    let mut dto = map_url_test_job(&job);
    let _ = app.emit(EVENT_URL_TEST, &dto);

    let deadline = Instant::now() + Duration::from_secs(120);
    while job.state == "running" && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(350)).await;
        match client.get_test(job.id).await {
            Ok(next) => {
                job = next;
                dto = map_url_test_job(&job);
                let _ = app.emit(EVENT_URL_TEST, &dto);
            }
            Err(err) => {
                if let Ok(mut guard) = tracker.active_url_test_job.lock() {
                    *guard = None;
                }
                return Err(err.to_string());
            }
        }
    }

    if let Ok(mut guard) = tracker.active_url_test_job.lock() {
        if *guard == Some(job.id) {
            *guard = None;
        }
    }

    Ok(dto)
}

#[tauri::command]
pub async fn core_cancel_url_test(
    job_id: String,
    sidecar: State<'_, SidecarManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<(), String> {
    let client = require_client(&sidecar)?;
    let numeric_id = job_id
        .parse::<i64>()
        .or_else(|_| {
            tracker
                .active_url_test_job
                .lock()
                .ok()
                .and_then(|g| *g)
                .ok_or(())
        })
        .map_err(|_| "Invalid test job ID".to_string())?;

    let _ = client
        .cancel_test(numeric_id)
        .await
        .map_err(|e| e.to_string())?;
    if let Ok(mut guard) = tracker.active_url_test_job.lock() {
        if *guard == Some(numeric_id) {
            *guard = None;
        }
    }
    Ok(())
}

// ============================================================================
// Stats, Connections & Logs
// ============================================================================

#[tauri::command]
pub async fn core_get_live_stats(
    sidecar: State<'_, SidecarManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<LiveStatsDto, String> {
    let client = require_client(&sidecar)?;
    let live = client.get_live_stats().await.map_err(|e| e.to_string())?;
    Ok(LiveStatsDto {
        uptime_seconds: tracker.uptime_seconds(),
        traffic: TrafficStatsDto {
            upload_speed_bps: live.proxy.up,
            download_speed_bps: live.proxy.down,
            total_upload_bytes: 0,
            total_download_bytes: 0,
        },
        active_connections_count: 0,
        memory_bytes: 0,
    })
}

#[tauri::command]
pub async fn core_list_connections(
    sidecar: State<'_, SidecarManager>,
) -> Result<Vec<ActiveConnectionDto>, String> {
    let client = require_client(&sidecar)?;
    let resp = client.list_connections().await.map_err(|e| e.to_string())?;
    Ok(resp
        .connections
        .into_iter()
        .map(|c| ActiveConnectionDto {
            id: c.id,
            destination: if !c.domain.is_empty() {
                c.domain
            } else {
                c.destination
            },
            network: if c.network.eq_ignore_ascii_case("udp") {
                "udp".to_string()
            } else {
                "tcp".to_string()
            },
            protocol: c.protocol,
            outbound: c.outbound,
            process_name: if c.process.is_empty() {
                None
            } else {
                Some(c.process)
            },
            upload_bytes: c.upload,
            download_bytes: c.download,
            started_at: unix_secs_to_hms(c.created_at / 1000),
        })
        .collect())
}

#[tauri::command]
pub async fn core_close_connection(
    connection_id: String,
    sidecar: State<'_, SidecarManager>,
) -> Result<(), String> {
    let client = require_client(&sidecar)?;
    client
        .close_connections(Some(&[connection_id]), false)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn core_get_logs(
    limit: Option<u32>,
    sidecar: State<'_, SidecarManager>,
) -> Result<Vec<LogEntryDto>, String> {
    let client = require_client(&sidecar)?;
    let mut query = BTreeMap::new();
    query.insert(
        "limit".to_string(),
        limit.unwrap_or(150).clamp(1, 1000).to_string(),
    );
    let val = client
        .request_json("GET", "/v1/logs", Some(query), None, Duration::from_secs(10))
        .await
        .map_err(|e| e.to_string())?;
    let resp: LogsResponse = serde_json::from_value(val).map_err(|e| e.to_string())?;
    Ok(resp.lines.iter().map(map_log_line).collect())
}

#[tauri::command]
pub async fn core_clear_logs() -> Result<(), String> {
    // Aether Core retains logs internally without a DELETE endpoint;
    // clearing is handled in the frontend view buffer.
    Ok(())
}

// ============================================================================
// Settings, WARP, Restart & Backups
// ============================================================================

#[tauri::command]
pub async fn core_get_settings(
    sidecar: State<'_, SidecarManager>,
) -> Result<AppSettingsDto, String> {
    let client = require_client(&sidecar)?;
    let settings = client.get_settings().await.map_err(|e| e.to_string())?;
    let warp = client.get_warp().await.ok();
    Ok(map_settings(&settings, warp.as_ref()))
}

#[tauri::command]
pub async fn core_update_settings(
    patch: AppSettingsPatch,
    sidecar: State<'_, SidecarManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<AppSettingsDto, String> {
    let client = require_client(&sidecar)?;
    let mut map = Map::new();

    if let Some(port) = patch.inbound_mixed_port {
        map.insert("inbound_port".to_string(), json!(port));
        tracker.set_inbound_port(port);
    }
    if let Some(ref dns) = patch.remote_dns {
        map.insert("remote_dns".to_string(), Value::String(dns.clone()));
    }
    if let Some(ref dns) = patch.direct_dns {
        map.insert("direct_dns".to_string(), Value::String(dns.clone()));
    }
    if let Some(mtu) = patch.mtu {
        map.insert("tun_mtu".to_string(), json!(mtu));
    }
    if let Some(strict) = patch.strict_route {
        map.insert("tun_strict_route".to_string(), Value::Bool(strict));
    }
    if let Some(ref level) = patch.log_level {
        map.insert("log_level".to_string(), Value::String(level.clone()));
    }
    if let Some(auto) = patch.auto_connect {
        map.insert("remember_enable".to_string(), Value::Bool(auto));
    }
    if let Some(ref url) = patch.test_url {
        map.insert("test_url".to_string(), Value::String(url.clone()));
    }
    if let Some(ks) = patch.kill_switch {
        map.insert("kill_switch".to_string(), Value::Bool(ks));
    }

    if let Some(warp_enabled) = patch.warp_enabled {
        let _ = client
            .put_warp(Some(warp_enabled), None)
            .await
            .map_err(|e| e.to_string())?;
    }

    let settings = if !map.is_empty() {
        client
            .put_settings(map)
            .await
            .map_err(|e| e.to_string())?
            .settings
    } else {
        client.get_settings().await.map_err(|e| e.to_string())?
    };

    let warp = client.get_warp().await.ok();
    Ok(map_settings(&settings, warp.as_ref()))
}

#[tauri::command]
pub async fn core_register_warp(
    sidecar: State<'_, SidecarManager>,
) -> Result<WarpRegisterResultDto, String> {
    let client = require_client(&sidecar)?;
    let val = client
        .register_warp(None, true)
        .await
        .map_err(|e| e.to_string())?;
    let warp: core_client::WarpStatus =
        serde_json::from_value(val).map_err(|e| e.to_string())?;
    Ok(WarpRegisterResultDto {
        registered: warp.configured,
        endpoint: warp.endpoint,
    })
}

#[tauri::command]
pub async fn core_restart_core(
    app: AppHandle,
    sidecar: State<'_, SidecarManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<(), String> {
    tracker.cancel_streams();
    tracker.set_connected(false);

    let status = sidecar.restart(&app).await?;
    let _ = app.emit(EVENT_CORE_STATUS, &status);
    spawn_streams(app.clone(), sidecar.inner().clone(), &tracker);
    Ok(())
}

#[tauri::command]
pub async fn core_export_backup(sidecar: State<'_, SidecarManager>) -> Result<String, String> {
    let client = require_client(&sidecar)?;
    let settings = client.get_settings().await.unwrap_or_default();
    let groups = client.list_groups().await.unwrap_or_default();
    let routes = client.list_routes().await.unwrap_or_default();
    let warp = client.get_warp().await.ok();

    let snapshot = json!({
        "format": "aether-snapshot-v1",
        "settings": settings,
        "warp": warp,
        "groups": groups,
        "routes": routes,
    });

    serde_json::to_string_pretty(&snapshot).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn core_restore_backup(
    json: String,
    sidecar: State<'_, SidecarManager>,
) -> Result<(), String> {
    let client = require_client(&sidecar)?;
    let parsed: Value = serde_json::from_str(&json).map_err(|e| format!("Invalid JSON: {e}"))?;

    if let Some(settings_obj) = parsed.get("settings").and_then(Value::as_object) {
        client
            .put_settings(settings_obj.clone())
            .await
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{map_protocol, parse_country_and_city, RuntimeTracker};

    #[test]
    fn runtime_tracker_enables_auto_sysproxy_by_default() {
        let tracker = RuntimeTracker::new();
        assert!(tracker.auto_sysproxy_on_connect());
        tracker.set_auto_sysproxy_on_connect(false);
        assert!(!tracker.auto_sysproxy_on_connect());
    }

    #[test]
    fn decodes_regional_indicator_flags_cleanly() {
        let (cc, city) = parse_country_and_city("🇩🇪⚡ Игровой - Германия 2", "");
        assert_eq!(cc, "DE");
        assert_eq!(city, "⚡ Игровой - Германия 2");

        let (cc2, city2) = parse_country_and_city("🇪🇺 Автовыбор - Универсальный", "");
        assert_eq!(cc2, "EU");
        assert_eq!(city2, "Автовыбор - Универсальный");

        let (cc3, city3) = parse_country_and_city("Использовано 0ГиБ из 5000ГиБ", "");
        assert_eq!(cc3, "");
        assert_eq!(city3, "Использовано 0ГиБ из 5000ГиБ");
    }

    #[test]
    fn maps_xray_and_custom_protocols() {
        assert_eq!(map_protocol("xray"), "XRAY");
        assert_eq!(map_protocol("Custom Xray Config"), "XRAY");
        assert_eq!(map_protocol("custom"), "CUSTOM");
        assert_eq!(map_protocol("vless"), "VLESS");
        assert_eq!(map_protocol("autoselector"), "AUTO");
    }
}
