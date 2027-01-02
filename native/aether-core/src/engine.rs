use crate::backup::{BackupGroup, BackupRoute};
use crate::diagnostics;
use crate::elevation;
use crate::sidecar::{
    detect_legacy_data_notice, shared_app_data_dir, shared_core_data_dir, SidecarManager,
};
use crate::sysproxy::{emergency_disable_sync, install_panic_cleanup_hook, SysProxyManager};
use crate::updater;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use core_client::{
    EventStreamClient, LogLine, LogStreamClient, Profile as CoreProfile, Status as CoreStatus,
    CoreClient,
};
use tokio::sync::watch;

const DEFAULT_INBOUND_PORT: u16 = 2080;
const MAX_LOG_LINES: usize = 150;
const CORE_PREFS_FILE: &str = "core-prefs.json";
const FAILOVER_CHECK_INTERVAL: Duration = Duration::from_secs(15);
const FAILOVER_FAILURE_THRESHOLD: u32 = 2;
const APP_TRAFFIC_POLL_INTERVAL: Duration = Duration::from_secs(20);
const MAX_APP_TRAFFIC_ITEMS: usize = 30;

const RU_DIRECT_RULES: &[&str] = &[
    "suffix:ru",
    "suffix:рф",
    "suffix:xn--p1ai",
    "suffix:su",
    "ruleset:geosite-ru",
    "ruleset:geosite-category-ru",
    "ruleset:geoip-ru",
    "ruleset:geosite-ru-available-only-inside",
];

const RU_PROXY_RULES: &[&str] = &["ruleset:geosite-ru-blocked"];

#[derive(Clone, Debug, Default)]
pub struct SimpleProfile {
    pub id: i64,
    pub group_id: i64,
    pub name: String,
    pub protocol: String,
    pub address: String,
    pub port: u16,
    pub latency_ms: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct SimpleGroup {
    pub id: i64,
    pub name: String,
    pub profile_count: u64,
    pub is_subscription: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SimpleRoute {
    pub id: i64,
    pub name: String,
    pub active: bool,
    pub default_outbound: i64,
    pub direct: String,
    pub proxy: String,
    pub block: String,
}

#[derive(Clone, Debug, Default)]
pub struct SimpleConnection {
    pub label: String,
    pub rule_token: String,
    pub outbound: String,
    pub bytes: u64,
    pub down_bytes: u64,
    pub up_bytes: u64,
    pub count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct AppTrafficStat {
    pub label: String,
    pub session_bytes: u64,
    pub day_bytes: u64,
    pub week_bytes: u64,
    pub last_outbound: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct CorePrefs {
    auto_failover: bool,
}

#[derive(Default)]
struct AppTrafficState {
    labels: HashMap<String, String>,
    session_totals: HashMap<String, u64>,
    prev_active: HashMap<String, u64>,
    day_totals: HashMap<String, u64>,
    week_totals: HashMap<String, u64>,
    last_outbounds: HashMap<String, String>,
}

#[derive(Clone, Debug, Default)]
pub struct EngineSnapshot {
    pub core_state: String,
    pub core_error: Option<String>,
    pub connection_state: String,
    pub active_profile_id: Option<i64>,
    pub active_profile_name: String,
    pub active_latency_ms: Option<i64>,
    pub uptime_secs: u64,
    pub down_bps: u64,
    pub up_bps: u64,
    pub tun_enabled: bool,
    pub sysproxy_enabled: bool,
    pub allow_lan: bool,
    pub is_elevated: bool,
    pub profiles: Vec<SimpleProfile>,
    pub groups: Vec<SimpleGroup>,
    pub routes: Vec<SimpleRoute>,
    pub connections: Vec<SimpleConnection>,
    pub app_traffic: Vec<AppTrafficStat>,
    pub logs: Vec<String>,
    pub notice: Option<String>,
    pub testing_latency: bool,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub updating: bool,
    pub update_percent: u8,
    pub update_message: Option<String>,
    pub kill_switch: bool,
    pub auto_connect: bool,
    pub auto_failover: bool,
    pub warp_registered: bool,
    pub warp_enabled: bool,
    pub diag_running: bool,
    pub diag_summary: Option<String>,
    pub diag_dns_leak: bool,
    pub diag_ipv6_leak: bool,
}

struct EngineInner {
    runtime: tokio::runtime::Runtime,
    snapshot: Mutex<EngineSnapshot>,
    wake_cb: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    sidecar: SidecarManager,
    sysproxy: SysProxyManager,
    edition: String,
    connected_since: Mutex<Option<Instant>>,
    inbound_port: Mutex<u16>,
    auto_sysproxy_on_connect: AtomicBool,
    auto_failover: AtomicBool,
    app_traffic_state: Mutex<AppTrafficState>,
    stream_cancel: Mutex<Option<watch::Sender<bool>>>,
    started: AtomicBool,
}

impl Drop for EngineInner {
    fn drop(&mut self) {
        emergency_disable_sync();
    }
}

#[derive(Clone)]
pub struct AetherEngine {
    inner: Arc<EngineInner>,
}

impl Default for AetherEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AetherEngine {
    pub fn new() -> Self {
        Self::with_edition("native")
    }

    pub fn with_edition(edition: impl Into<String>) -> Self {
        install_panic_cleanup_hook();

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("aether-core")
            .enable_all()
            .build()
            .expect("failed to build Aether Tokio runtime");

        let sysproxy = SysProxyManager::new();
        let prefs = load_core_prefs();
        let initial = EngineSnapshot {
            core_state: "stopped".to_string(),
            connection_state: "disconnected".to_string(),
            sysproxy_enabled: sysproxy.is_enabled(),
            is_elevated: elevation::is_elevated(),
            auto_failover: prefs.auto_failover,
            ..EngineSnapshot::default()
        };

        Self {
            inner: Arc::new(EngineInner {
                runtime,
                snapshot: Mutex::new(initial),
                wake_cb: Mutex::new(None),
                sidecar: SidecarManager::new(),
                sysproxy,
                edition: edition.into(),
                connected_since: Mutex::new(None),
                inbound_port: Mutex::new(DEFAULT_INBOUND_PORT),
                auto_sysproxy_on_connect: AtomicBool::new(true),
                auto_failover: AtomicBool::new(prefs.auto_failover),
                app_traffic_state: Mutex::new(AppTrafficState::default()),
                stream_cancel: Mutex::new(None),
                started: AtomicBool::new(false),
            }),
        }
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        self.inner
            .snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn set_wake_callback(&self, cb: Arc<dyn Fn() + Send + Sync>) {
        if let Ok(mut g) = self.inner.wake_cb.lock() {
            *g = Some(cb);
        }
    }

    pub fn clean_notice(&self) {
        self.update_snapshot(|s| s.notice = None);
    }

    pub fn start_background(&self) {
        if self.inner.started.swap(true, Ordering::SeqCst) {
            return;
        }
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            update_snapshot(&inner, |s| {
                s.core_state = "starting".to_string();
                s.core_error = None;
            });

            if let Ok(data_dir) = shared_core_data_dir() {
                if let Some(msg) = detect_legacy_data_notice(&data_dir) {
                    push_log(&inner, msg);
                }
            }

            match inner.sidecar.start().await {
                Ok(_) => {
                    update_snapshot(&inner, |s| {
                        s.core_state = "running".to_string();
                        s.core_error = None;
                    });
                    if let Ok(client) = inner.sidecar.client() {
                        refresh_all_async(&inner, &client).await;
                    }
                    start_streams(Arc::clone(&inner));
                }
                Err(err) => {
                    update_snapshot(&inner, |s| {
                        s.core_state = "failed".to_string();
                        s.core_error = Some(err.clone());
                        s.notice = Some(err);
                    });
                }
            }
        });
    }

    pub fn restart_core(&self) {
        self.inner.started.store(true, Ordering::SeqCst);
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            cancel_streams(&inner);
            let _ = inner.sysproxy.disable();
            set_connected_since(&inner, false);

            update_snapshot(&inner, |s| {
                s.core_state = "starting".to_string();
                s.core_error = None;
                s.connection_state = "disconnected".to_string();
                s.sysproxy_enabled = inner.sysproxy.is_enabled();
                s.down_bps = 0;
                s.up_bps = 0;
                s.uptime_secs = 0;
                s.connections.clear();
            });

            if let Ok(data_dir) = shared_core_data_dir() {
                if let Some(msg) = detect_legacy_data_notice(&data_dir) {
                    push_log(&inner, msg);
                }
            }

            match inner.sidecar.restart().await {
                Ok(_) => {
                    update_snapshot(&inner, |s| {
                        s.core_state = "running".to_string();
                        s.core_error = None;
                        s.notice = Some("Aether Core restarted.".to_string());
                    });
                    if let Ok(client) = inner.sidecar.client() {
                        refresh_all_async(&inner, &client).await;
                    }
                    start_streams(Arc::clone(&inner));
                }
                Err(err) => {
                    update_snapshot(&inner, |s| {
                        s.core_state = "failed".to_string();
                        s.core_error = Some(err.clone());
                        s.notice = Some(err);
                    });
                }
            }
        });
    }

    pub fn clear_logs(&self) {
        self.update_snapshot(|s| {
            s.logs.clear();
            s.notice = Some("Logs cleared".to_string());
        });
    }

    pub fn add_group(&self, name: String, url: Option<String>) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let trimmed_name = name.trim();
            if trimmed_name.is_empty() {
                set_notice(&inner, "Group name is required.");
                return;
            }

            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let mut body = Map::new();
            body.insert("name".to_string(), Value::String(trimmed_name.to_string()));
            let mut is_sub = false;
            if let Some(ref sub_url) = url {
                let trimmed_url = sub_url.trim();
                if !trimmed_url.is_empty() {
                    body.insert("url".to_string(), Value::String(trimmed_url.to_string()));
                    body.insert("update".to_string(), Value::Bool(true));
                    is_sub = true;
                }
            }

            match client.create_group(Value::Object(body)).await {
                Ok(_) => {
                    refresh_all_async(&inner, &client).await;
                    set_notice(
                        &inner,
                        if is_sub {
                            format!("Subscription group \"{trimmed_name}\" added.")
                        } else {
                            format!("Group \"{trimmed_name}\" added.")
                        },
                    );
                }
                Err(err) => {
                    set_notice(&inner, format!("Failed to add group: {err}"));
                }
            }
        });
    }

    pub fn delete_group(&self, id: i64) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            match client.delete_group(id, true, 30).await {
                Ok(_) => {
                    refresh_all_async(&inner, &client).await;
                    set_notice(&inner, "Group deleted.");
                }
                Err(err) => {
                    set_notice(&inner, format!("Failed to delete group: {err}"));
                }
            }
        });
    }

    pub fn create_route_profile(&self, name: String) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                set_notice(&inner, "Routing profile name is required.");
                return;
            }

            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let body = json!({
                "kind": "rules",
                "name": trimmed,
                "default_outbound": -1,
            });

            match client.create_route(body).await {
                Ok(_) => {
                    refresh_routes_async(&inner, &client).await;
                    set_notice(&inner, format!("Routing profile \"{trimmed}\" created."));
                }
                Err(err) => {
                    set_notice(&inner, format!("Failed to create routing profile: {err}"));
                }
            }
        });
    }

    pub fn update_route_simple(
        &self,
        route_id: i64,
        direct: String,
        proxy: String,
        block: String,
        default_outbound: i64,
    ) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let direct = normalize_rule_lines(&direct);
            let proxy = normalize_rule_lines(&proxy);
            let block = normalize_rule_lines(&block);
            let block_for_close = block.clone();
            let mut simple_obj = Map::new();
            simple_obj.insert("direct".to_string(), Value::String(direct));
            simple_obj.insert("proxy".to_string(), Value::String(proxy));
            simple_obj.insert("block".to_string(), Value::String(block));

            let mut body = Map::new();
            body.insert("simple".to_string(), Value::Object(simple_obj));
            body.insert("default_outbound".to_string(), json!(default_outbound));

            match client.update_route(route_id, Value::Object(body)).await {
                Ok(val) => {
                    let restart_needed = val
                        .get("restart_needed")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let mut restarted = false;
                    let mut restart_err: Option<String> = None;
                    if restart_needed {
                        if let Ok(status) = client.get_status().await {
                            if status.state == "running" {
                                if let Some(running) = status.profile {
                                    match reload_running_profile(&client, running.id).await {
                                        Ok(()) => restarted = true,
                                        Err(e) => restart_err = Some(e),
                                    }
                                }
                            }
                        }
                    }
                    // Always force-close existing sockets matching blocked tokens so
                    // newly blocked processes/domains drop immediately.
                    close_matching_blocked_connections(&client, &block_for_close).await;
                    refresh_routes_async(&inner, &client).await;
                    if let Some(err) = restart_err {
                        set_notice(&inner, format!("Route saved, reload failed: {err}"));
                    } else if restarted {
                        set_notice(&inner, "Routing profile updated & reloaded.");
                    } else {
                        set_notice(&inner, "Routing profile updated.");
                    }
                }
                Err(err) => {
                    set_notice(&inner, format!("Failed to update routing profile: {err}"));
                }
            }
        });
    }

    pub fn toggle_allow_lan(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let current = inner
                .snapshot
                .lock()
                .map(|s| s.allow_lan)
                .unwrap_or(false);
            let target = !current;
            let addr = if target { "0.0.0.0" } else { "127.0.0.1" };
            let mut patch = Map::new();
            patch.insert(
                "inbound_address".to_string(),
                Value::String(addr.to_string()),
            );

            match client.put_settings(patch).await {
                Ok(resp) => {
                    let actual = resp
                        .settings
                        .get("inbound_address")
                        .and_then(Value::as_str)
                        .map(|a| a == "0.0.0.0" || a == "::")
                        .unwrap_or(target);
                    update_snapshot(&inner, |s| {
                        s.allow_lan = actual;
                        s.notice = Some(if actual {
                            "LAN sharing enabled".to_string()
                        } else {
                            "LAN sharing disabled".to_string()
                        });
                    });
                }
                Err(err) => {
                    set_notice(&inner, format!("Failed to toggle LAN sharing: {err}"));
                }
            }
        });
    }

    pub fn toggle_kill_switch(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let current = inner
                .snapshot
                .lock()
                .map(|s| s.kill_switch)
                .unwrap_or(false);
            let target = !current;
            let mut patch = Map::new();
            patch.insert("kill_switch".to_string(), Value::Bool(target));

            match client.put_settings(patch).await {
                Ok(resp) => {
                    let actual = resp
                        .settings
                        .get("kill_switch")
                        .and_then(Value::as_bool)
                        .unwrap_or(target);
                    update_snapshot(&inner, |s| {
                        s.kill_switch = actual;
                        s.notice = Some(if actual {
                            "Kill switch enabled".to_string()
                        } else {
                            "Kill switch disabled".to_string()
                        });
                    });
                }
                Err(err) => {
                    set_notice(&inner, format!("Failed to toggle kill switch: {err}"));
                }
            }
        });
    }

    pub fn toggle_auto_connect(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let current = inner
                .snapshot
                .lock()
                .map(|s| s.auto_connect)
                .unwrap_or(false);
            let target = !current;
            let mut patch = Map::new();
            patch.insert("remember_enable".to_string(), Value::Bool(target));

            match client.put_settings(patch).await {
                Ok(resp) => {
                    let actual = resp
                        .settings
                        .get("remember_enable")
                        .and_then(Value::as_bool)
                        .unwrap_or(target);
                    update_snapshot(&inner, |s| {
                        s.auto_connect = actual;
                        s.notice = Some(if actual {
                            "Auto-connect enabled".to_string()
                        } else {
                            "Auto-connect disabled".to_string()
                        });
                    });
                }
                Err(err) => {
                    set_notice(&inner, format!("Failed to toggle auto-connect: {err}"));
                }
            }
        });
    }

    pub fn toggle_auto_failover(&self) {
        let target = !self.inner.auto_failover.load(Ordering::SeqCst);
        self.inner.auto_failover.store(target, Ordering::SeqCst);
        let save_err = save_core_prefs(&CorePrefs {
            auto_failover: target,
        })
        .err();
        self.update_snapshot(|s| {
            s.auto_failover = target;
            s.notice = Some(match save_err {
                Some(err) => format!(
                    "Auto-failover {} (prefs save warning: {err})",
                    if target { "enabled" } else { "disabled" }
                ),
                None => {
                    if target {
                        "Auto-failover enabled".to_string()
                    } else {
                        "Auto-failover disabled".to_string()
                    }
                }
            });
        });
    }

    pub fn run_ip_diagnostics(&self) {
        let already_running = self
            .inner
            .snapshot
            .lock()
            .map(|s| s.diag_running)
            .unwrap_or(false);
        if already_running {
            return;
        }
        let inner = Arc::clone(&self.inner);
        update_snapshot(&inner, |s| {
            s.diag_running = true;
            s.diag_summary = Some("Running IP & leak diagnostics...".to_string());
        });
        self.inner.runtime.spawn(async move {
            let (is_connected, tun_enabled) = inner
                .snapshot
                .lock()
                .map(|s| (s.connection_state == "connected", s.tun_enabled))
                .unwrap_or((false, false));
            let port = get_inbound_port(&inner);
            let result = diagnostics::run_ip_diagnostics(port, is_connected, tun_enabled).await;
            update_snapshot(&inner, |s| {
                s.diag_running = false;
                s.diag_dns_leak = result.dns_leak_warning;
                s.diag_ipv6_leak = result.ipv6_leak_warning;
                s.diag_summary = Some(result.summary.clone());
                s.notice = Some(result.summary);
            });
        });
    }

    pub fn run_speedtest(&self) {
        let already_running = self
            .inner
            .snapshot
            .lock()
            .map(|s| s.diag_running)
            .unwrap_or(false);
        if already_running {
            return;
        }
        let inner = Arc::clone(&self.inner);
        update_snapshot(&inner, |s| {
            s.diag_running = true;
            s.diag_summary = Some("Running 5 MB speedtest...".to_string());
        });
        self.inner.runtime.spawn(async move {
            let is_connected = inner
                .snapshot
                .lock()
                .map(|s| s.connection_state == "connected")
                .unwrap_or(false);
            if !is_connected {
                let msg = "Connect to a server before running a speedtest.".to_string();
                update_snapshot(&inner, |s| {
                    s.diag_running = false;
                    s.diag_summary = Some(msg.clone());
                    s.notice = Some(msg);
                });
                return;
            }
            let port = get_inbound_port(&inner);
            match diagnostics::run_speedtest(port).await {
                Ok(mbps) => {
                    let msg = format!("Speedtest: {mbps:.1} Mbps");
                    update_snapshot(&inner, |s| {
                        s.diag_running = false;
                        s.diag_summary = Some(msg.clone());
                        s.notice = Some(msg);
                    });
                }
                Err(err) => {
                    let msg = format!("Speedtest failed: {err}");
                    update_snapshot(&inner, |s| {
                        s.diag_running = false;
                        s.diag_summary = Some(msg.clone());
                        s.notice = Some(msg);
                    });
                }
            }
        });
    }

    pub fn apply_smart_action(&self, action: &str, reason: &str) {
        let normalized = action.trim().to_ascii_lowercase();
        let notice = format_smart_notice(&normalized, reason);
        let snap = self.snapshot();

        match normalized.as_str() {
            "disconnect" => {
                if snap.connection_state == "disconnected"
                    || snap.connection_state == "disconnecting"
                {
                    return;
                }
                let inner = Arc::clone(&self.inner);
                self.inner.runtime.spawn(async move {
                    disconnect_async(&inner).await;
                    set_notice(&inner, notice);
                });
            }
            "connect" => {
                if snap.connection_state == "connected" || snap.connection_state == "connecting" {
                    return;
                }
                let target_id = snap
                    .active_profile_id
                    .or_else(|| snap.profiles.first().map(|p| p.id));
                let Some(id) = target_id else {
                    return;
                };
                let inner = Arc::clone(&self.inner);
                self.inner.runtime.spawn(async move {
                    connect_profile_async(&inner, id).await;
                    set_notice(&inner, notice);
                });
            }
            "tun" => {
                if snap.tun_enabled {
                    return;
                }
                let inner = Arc::clone(&self.inner);
                self.inner.runtime.spawn(async move {
                    set_tun_async(&inner, true, Some(notice)).await;
                });
            }
            "sysproxy" => {
                if snap.sysproxy_enabled && !snap.tun_enabled {
                    return;
                }
                let inner = Arc::clone(&self.inner);
                self.inner.runtime.spawn(async move {
                    set_sysproxy_async(&inner, true, Some(notice)).await;
                });
            }
            "auto_best" => {
                if snap.testing_latency {
                    return;
                }
                let inner = Arc::clone(&self.inner);
                self.inner.runtime.spawn(async move {
                    auto_best_async(&inner, Some(notice)).await;
                });
            }
            _ => {}
        }
    }

    pub fn apply_backup_routes_and_groups(
        &self,
        routes: Vec<BackupRoute>,
        groups: Vec<BackupGroup>,
    ) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let mut groups_applied = 0usize;
            let mut existing_groups: HashSet<String> = client
                .list_groups()
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|g| g.name.trim().to_ascii_lowercase())
                .collect();

            for group in groups {
                let name = group.name.trim();
                if name.is_empty() {
                    continue;
                }
                let key = name.to_ascii_lowercase();
                if existing_groups.contains(&key) {
                    continue;
                }
                let mut body = Map::new();
                body.insert("name".to_string(), Value::String(name.to_string()));
                if let Some(ref url) = group.url {
                    let trimmed_url = url.trim();
                    if !trimmed_url.is_empty() {
                        body.insert("url".to_string(), Value::String(trimmed_url.to_string()));
                        body.insert("update".to_string(), Value::Bool(true));
                    }
                }
                if client.create_group(Value::Object(body)).await.is_ok() {
                    existing_groups.insert(key);
                    groups_applied += 1;
                }
            }

            let mut routes_applied = 0usize;
            let mut existing_routes: HashMap<String, i64> = client
                .list_routes()
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|r| (r.name.trim().to_ascii_lowercase(), r.id))
                .collect();

            for route in routes {
                let name = route.name.trim();
                if name.is_empty() {
                    continue;
                }
                let key = name.to_ascii_lowercase();
                let route_id = if let Some(&id) = existing_routes.get(&key) {
                    Some(id)
                } else {
                    let create_body = json!({
                        "kind": "rules",
                        "name": name,
                        "default_outbound": route.default_outbound,
                    });
                    match client.create_route(create_body).await {
                        Ok(val) => {
                            let created_id = val
                                .get("id")
                                .and_then(Value::as_i64)
                                .or_else(|| val.get("route").and_then(|r| r.get("id")).and_then(Value::as_i64));
                            match created_id {
                                Some(id) => {
                                    existing_routes.insert(key.clone(), id);
                                    Some(id)
                                }
                                None => {
                                    let refreshed = client.list_routes().await.unwrap_or_default();
                                    let found = refreshed
                                        .into_iter()
                                        .find(|r| r.name.trim().eq_ignore_ascii_case(name))
                                        .map(|r| r.id);
                                    if let Some(id) = found {
                                        existing_routes.insert(key.clone(), id);
                                    }
                                    found
                                }
                            }
                        }
                        Err(_) => None,
                    }
                };

                let Some(id) = route_id else {
                    continue;
                };

                let mut simple_obj = Map::new();
                simple_obj.insert(
                    "direct".to_string(),
                    Value::String(normalize_rule_lines(&route.direct)),
                );
                simple_obj.insert(
                    "proxy".to_string(),
                    Value::String(normalize_rule_lines(&route.proxy)),
                );
                simple_obj.insert(
                    "block".to_string(),
                    Value::String(normalize_rule_lines(&route.block)),
                );
                let mut update_body = Map::new();
                update_body.insert("simple".to_string(), Value::Object(simple_obj));
                update_body.insert("default_outbound".to_string(), json!(route.default_outbound));

                if client.update_route(id, Value::Object(update_body)).await.is_ok() {
                    if route.active {
                        let _ = client.set_active_route(id, true, 30).await;
                    }
                    routes_applied += 1;
                }
            }

            refresh_all_async(&inner, &client).await;
            set_notice(
                &inner,
                format!("Backup applied: {routes_applied} route(s), {groups_applied} group(s)."),
            );
        });
    }

    pub fn register_warp(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            set_notice(&inner, "Registering WARP...");
            match client.register_warp(None, true).await {
                Ok(val) => {
                    let warp: core_client::WarpStatus =
                        serde_json::from_value(val).unwrap_or_default();
                    update_snapshot(&inner, |s| {
                        s.warp_registered = warp.configured;
                        s.warp_enabled = warp.enabled;
                        s.notice = Some(if warp.configured {
                            if warp.endpoint.is_empty() {
                                "WARP registered.".to_string()
                            } else {
                                format!("WARP registered ({}).", warp.endpoint)
                            }
                        } else {
                            "WARP registration completed without active config.".to_string()
                        });
                    });
                }
                Err(err) => {
                    set_notice(&inner, format!("WARP registration failed: {err}"));
                }
            }
        });
    }

    pub fn toggle_connection(&self) {
        let snap = self.snapshot();
        if snap.connection_state == "connected" || snap.connection_state == "connecting" {
            self.disconnect();
            return;
        }

        if let Some(id) = snap.active_profile_id {
            self.connect_profile(id);
            return;
        }

        if let Some(first) = snap.profiles.first() {
            self.connect_profile(first.id);
        } else {
            self.set_notice("No profiles available. Import a URI or subscription first.");
        }
    }

    pub fn connect_profile(&self, id: i64) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            update_snapshot(&inner, |s| s.notice = None);
            connect_profile_async(&inner, id).await;
        });
    }

    pub fn disconnect(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            disconnect_async(&inner).await;
        });
    }

    pub fn auto_best(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            auto_best_async(&inner, None).await;
        });
    }

    pub fn test_latency(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let ids: Vec<i64> = match client.list_profiles(None, None, None).await {
                Ok(list) => list.into_iter().map(|p| p.id).collect(),
                Err(e) => {
                    set_notice(&inner, format!("Failed to list profiles: {e}"));
                    return;
                }
            };

            if ids.is_empty() {
                set_notice(&inner, "No profiles available to test.");
                return;
            }

            update_snapshot(&inner, |s| {
                s.testing_latency = true;
            });

            let res = run_latency_test_async(&client, &ids).await;
            update_snapshot(&inner, |s| {
                s.testing_latency = false;
            });

            match res {
                Ok(list) => {
                    let ok_count = list.iter().filter(|p| p.latency_ms > 0).count();
                    refresh_profiles_async(&inner, &client).await;
                    set_notice(
                        &inner,
                        format!("Latency test finished: {ok_count}/{} reachable", ids.len()),
                    );
                }
                Err(err) => {
                    set_notice(&inner, format!("Latency test failed: {err}"));
                }
            }
        });
    }

    pub fn toggle_sysproxy(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let enable = !inner.sysproxy.is_enabled();
            set_sysproxy_async(&inner, enable, None).await;
        });
    }

    pub fn toggle_tun(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let current_tun = match inner.sidecar.client() {
                Ok(c) => c.get_status().await.map(|s| s.tun).unwrap_or(false),
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };
            set_tun_async(&inner, !current_tun, None).await;
        });
    }

    pub fn apply_ru_bypass(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let routes = match client.list_routes().await {
                Ok(r) => r,
                Err(e) => {
                    set_notice(&inner, format!("Failed to list routes: {e}"));
                    return;
                }
            };

            let Some(target) = routes.iter().find(|r| r.active).or_else(|| routes.first()) else {
                set_notice(&inner, "No routing profile found.");
                return;
            };

            let detail = match client.get_route_detail(target.id).await {
                Ok(d) => d,
                Err(e) => {
                    set_notice(&inner, format!("Failed to load route profile: {e}"));
                    return;
                }
            };

            let direct = merge_route_tokens(&detail.simple.direct, RU_DIRECT_RULES);
            let proxy = merge_route_tokens(&detail.simple.proxy, RU_PROXY_RULES);
            let block_for_close = detail.simple.block.clone();

            let mut simple_obj = Map::new();
            simple_obj.insert("direct".to_string(), Value::String(direct));
            simple_obj.insert("proxy".to_string(), Value::String(proxy));

            let mut body = Map::new();
            body.insert("simple".to_string(), Value::Object(simple_obj));

            match client.update_route(target.id, Value::Object(body)).await {
                Ok(val) => {
                    let restart_needed = val
                        .get("restart_needed")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if restart_needed {
                        if let Ok(status) = client.get_status().await {
                            if status.state == "running" {
                                if let Some(running) = status.profile {
                                    let _ = reload_running_profile(&client, running.id).await;
                                }
                            }
                        }
                    }
                    close_matching_blocked_connections(&client, &block_for_close).await;
                    refresh_routes_async(&inner, &client).await;
                    set_notice(
                        &inner,
                        format!("RU bypass rules applied to \"{}\"", target.name),
                    );
                }
                Err(err) => {
                    set_notice(&inner, format!("Failed to apply RU bypass: {err}"));
                }
            }
        });
    }

    pub fn import_uri(&self, uri: String) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let trimmed = uri.trim();
            if trimmed.is_empty() {
                set_notice(&inner, "Paste a server URI or subscription URL first.");
                return;
            }

            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            let is_http = trimmed.starts_with("http://") || trimmed.starts_with("https://");
            let result_msg = if is_http {
                match client.import_url(trimmed, None, true, 60).await {
                    Ok(_) => "Subscription/URL imported.".to_string(),
                    Err(err) => {
                        set_notice(&inner, format!("Import failed: {err}"));
                        return;
                    }
                }
            } else {
                match client.import_profiles(trimmed, None, true, 60).await {
                    Ok(res) if res.imported > 0 => {
                        format!("Imported {} profile(s).", res.imported)
                    }
                    Ok(_) => "No profile was imported.".to_string(),
                    Err(err) => {
                        set_notice(&inner, format!("Import failed: {err}"));
                        return;
                    }
                }
            };

            refresh_all_async(&inner, &client).await;
            set_notice(&inner, result_msg);
        });
    }

    pub fn sync_subscriptions(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let client = match inner.sidecar.client() {
                Ok(c) => c,
                Err(e) => {
                    set_notice(&inner, e);
                    return;
                }
            };

            match client.update_all_groups(true, 60).await {
                Ok(_) => {
                    refresh_all_async(&inner, &client).await;
                    set_notice(&inner, "Subscriptions synced.");
                }
                Err(err) => {
                    set_notice(&inner, format!("Subscription sync failed: {err}"));
                }
            }
        });
    }

    pub fn refresh_all(&self) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            if let Ok(client) = inner.sidecar.client() {
                refresh_all_async(&inner, &client).await;
            }
        });
    }

    pub fn check_updates(&self) {
        self.check_updates_inner(true);
    }

    pub fn check_updates_silent(&self) {
        self.check_updates_inner(false);
    }

    fn check_updates_inner(&self, announce_up_to_date: bool) {
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(async move {
            let edition = inner.edition.clone();
            match updater::fetch_latest_release(&edition).await {
                Ok(info) => {
                    update_snapshot(&inner, |s| {
                        s.latest_version = info.latest_version.clone();
                        s.update_available = info.update_available;
                        if info.update_available || announce_up_to_date {
                            s.notice = info.status_message.clone();
                        }
                    });
                }
                Err(err) => {
                    if announce_up_to_date {
                        set_notice(&inner, format!("Update check failed: {err}"));
                    }
                }
            }
        });
    }

    pub fn install_update(&self) {
        let already = self
            .inner
            .snapshot
            .lock()
            .map(|s| s.updating)
            .unwrap_or(false);
        if already {
            return;
        }
        let inner = Arc::clone(&self.inner);
        update_snapshot(&inner, |s| {
            s.updating = true;
            s.update_percent = 0;
            s.update_message = Some("Preparing update...".to_string());
        });
        self.inner.runtime.spawn(async move {
            let edition = inner.edition.clone();
            let cb_inner = Arc::clone(&inner);
            let res = updater::download_and_install_update(
                &edition,
                &inner.sidecar,
                &inner.sysproxy,
                move |p| {
                    update_snapshot(&cb_inner, |s| {
                        s.update_percent = p.percent;
                        s.update_message = Some(p.message.clone());
                    });
                },
            )
            .await;

            match res {
                Ok(()) => {
                    update_snapshot(&inner, |s| {
                        s.update_percent = 100;
                        s.update_message = Some("Restarting to apply update...".to_string());
                    });
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    std::process::exit(0);
                }
                Err(err) => {
                    update_snapshot(&inner, |s| {
                        s.updating = false;
                        s.update_percent = 0;
                        s.update_message = None;
                        s.notice = Some(format!("Update failed: {err}"));
                    });
                }
            }
        });
    }

    pub fn shutdown(&self) {
        cancel_streams(&self.inner);
        let _ = self.inner.sysproxy.disable();
        set_connected_since(&self.inner, false);

        self.inner.runtime.block_on(self.inner.sidecar.shutdown());

        update_snapshot(&self.inner, |s| {
            s.core_state = "stopped".to_string();
            s.connection_state = "disconnected".to_string();
            s.sysproxy_enabled = false;
            s.down_bps = 0;
            s.up_bps = 0;
            s.uptime_secs = 0;
        });
    }

    fn update_snapshot<F: FnOnce(&mut EngineSnapshot)>(&self, f: F) {
        update_snapshot(&self.inner, f);
    }

    fn set_notice(&self, msg: impl Into<String>) {
        set_notice(&self.inner, msg);
    }
}

fn update_snapshot<F: FnOnce(&mut EngineSnapshot)>(inner: &EngineInner, f: F) {
    if let Ok(mut guard) = inner.snapshot.lock() {
        f(&mut guard);
    }
    let cb = inner.wake_cb.lock().ok().and_then(|g| g.clone());
    if let Some(wake) = cb {
        wake();
    }
}

fn set_notice(inner: &EngineInner, msg: impl Into<String>) {
    let text = msg.into();
    update_snapshot(inner, |s| s.notice = Some(text));
}

fn push_log(inner: &EngineInner, line: String) {
    update_snapshot(inner, |s| {
        s.logs.push(line);
        if s.logs.len() > MAX_LOG_LINES {
            let excess = s.logs.len() - MAX_LOG_LINES;
            s.logs.drain(0..excess);
        }
    });
}

fn set_connected_since(inner: &EngineInner, is_connected: bool) {
    if let Ok(mut guard) = inner.connected_since.lock() {
        if is_connected {
            if guard.is_none() {
                *guard = Some(Instant::now());
            }
        } else {
            *guard = None;
        }
    }
}

fn get_uptime_secs(inner: &EngineInner) -> u64 {
    inner
        .connected_since
        .lock()
        .ok()
        .and_then(|g| g.map(|since| since.elapsed().as_secs()))
        .unwrap_or(0)
}

fn set_inbound_port(inner: &EngineInner, port: u16) {
    if port > 0 {
        if let Ok(mut guard) = inner.inbound_port.lock() {
            *guard = port;
        }
    }
}

fn get_inbound_port(inner: &EngineInner) -> u16 {
    inner
        .inbound_port
        .lock()
        .map(|g| *g)
        .unwrap_or(DEFAULT_INBOUND_PORT)
}

fn cancel_streams(inner: &EngineInner) {
    if let Ok(mut guard) = inner.stream_cancel.lock() {
        if let Some(tx) = guard.take() {
            let _ = tx.send(true);
        }
    }
}

fn start_streams(inner: Arc<EngineInner>) {
    let Some(config) = inner.sidecar.client_config() else {
        return;
    };
    let Ok(stats_client) = inner.sidecar.client() else {
        return;
    };

    cancel_streams(&inner);
    let (cancel_tx, cancel_rx) = watch::channel(false);
    if let Ok(mut guard) = inner.stream_cancel.lock() {
        *guard = Some(cancel_tx);
    }

    // 1. Events stream
    {
        let inner_ev = Arc::clone(&inner);
        let cfg = config.clone();
        let mut rx = cancel_rx.clone();
        inner.runtime.spawn(async move {
            let mut stream = EventStreamClient::new(cfg);
            loop {
                if *rx.borrow() {
                    break;
                }
                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() { break; }
                    }
                    res = stream.next_events(25) => {
                        match res {
                            Ok(ev) if !ev.changes.is_empty() => {
                                if let Ok(client) = inner_ev.sidecar.client() {
                                    refresh_all_async(&inner_ev, &client).await;
                                }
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

    // 2. Logs stream
    {
        let inner_log = Arc::clone(&inner);
        let cfg = config;
        let mut rx = cancel_rx.clone();
        inner.runtime.spawn(async move {
            let mut stream = LogStreamClient::new(cfg);
            loop {
                if *rx.borrow() {
                    break;
                }
                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() { break; }
                    }
                    res = stream.next_logs(100, 25) => {
                        match res {
                            Ok(resp) if !resp.lines.is_empty() => {
                                let lines: Vec<String> =
                                    resp.lines.iter().map(format_log_line).collect();
                                update_snapshot(&inner_log, |s| {
                                    s.logs.extend(lines);
                                    if s.logs.len() > MAX_LOG_LINES {
                                        let excess = s.logs.len() - MAX_LOG_LINES;
                                        s.logs.drain(0..excess);
                                    }
                                });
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

    // 3. Live stats, per-app traffic & uptime poller
    {
        let inner_stats = Arc::clone(&inner);
        let mut rx = cancel_rx.clone();
        inner.runtime.spawn(async move {
            let mut last_history_poll: Option<Instant> = None;
            loop {
                if *rx.borrow() {
                    break;
                }

                let is_connected = inner_stats
                    .connected_since
                    .lock()
                    .ok()
                    .map(|g| g.is_some())
                    .unwrap_or(false);
                let uptime = if is_connected {
                    get_uptime_secs(&inner_stats)
                } else {
                    0
                };

                if let Ok(live) = stats_client.get_live_stats().await {
                    update_snapshot(&inner_stats, |s| {
                        s.uptime_secs = uptime;
                        s.down_bps = live.proxy.down;
                        s.up_bps = live.proxy.up;
                    });
                } else if is_connected {
                    update_snapshot(&inner_stats, |s| {
                        s.uptime_secs = uptime;
                    });
                }

                let mut app_traffic_dirty = false;
                if is_connected {
                    if let Ok(conns) = stats_client.list_connections().await {
                        let mut grouped: std::collections::BTreeMap<String, SimpleConnection> =
                            std::collections::BTreeMap::new();
                        let mut active_bytes: HashMap<String, u64> = HashMap::new();
                        let mut active_labels: HashMap<String, String> = HashMap::new();
                        let mut active_outbounds: HashMap<String, String> = HashMap::new();
                        for c in conns.connections {
                            let is_proc = !c.process.trim().is_empty();
                            let raw = if is_proc {
                                c.process.trim().to_string()
                            } else if !c.domain.trim().is_empty() {
                                c.domain.trim().to_string()
                            } else {
                                c.destination
                                    .rsplit_once(':')
                                    .map(|(h, _)| h)
                                    .unwrap_or(&c.destination)
                                    .to_string()
                            };
                            let cleaned = clean_app_label(&raw);
                            if cleaned.is_empty() {
                                continue;
                            }
                            let rule_token = if is_proc {
                                format!("processName:{raw}")
                            } else {
                                format!("domain:{raw}")
                            };
                            let key = cleaned.to_ascii_lowercase();
                            let conn_bytes = c.upload.saturating_add(c.download);
                            *active_bytes.entry(key.clone()).or_insert(0) = active_bytes
                                .get(&key)
                                .copied()
                                .unwrap_or(0)
                                .saturating_add(conn_bytes);
                            active_labels
                                .entry(key.clone())
                                .or_insert_with(|| cleaned.clone());
                            // Keep the real outbound tag returned by the core untouched.
                            let out_tag = if !c.outbound_tag.trim().is_empty() {
                                c.outbound_tag.trim().to_string()
                            } else {
                                c.outbound.trim().to_string()
                            };
                            if !out_tag.is_empty() {
                                active_outbounds.insert(key.clone(), out_tag.clone());
                            }
                            let entry = grouped.entry(key).or_insert_with(|| SimpleConnection {
                                label: cleaned,
                                rule_token,
                                outbound: out_tag,
                                bytes: 0,
                                down_bytes: 0,
                                up_bytes: 0,
                                count: 0,
                            });
                            entry.down_bytes = entry.down_bytes.saturating_add(c.download);
                            entry.up_bytes = entry.up_bytes.saturating_add(c.upload);
                            entry.bytes = entry.bytes.saturating_add(conn_bytes);
                            entry.count += 1;
                        }
                        if let Ok(mut guard) = inner_stats.app_traffic_state.lock() {
                            let state = &mut *guard;
                            for (k, label) in active_labels {
                                state.labels.entry(k).or_insert(label);
                            }
                            for (k, tag) in active_outbounds {
                                state.last_outbounds.insert(k, tag);
                            }
                            accumulate_session_deltas(
                                &mut state.session_totals,
                                &mut state.prev_active,
                                &active_bytes,
                            );
                            app_traffic_dirty = true;
                        }
                        let mut list: Vec<SimpleConnection> = grouped.into_values().collect();
                        list.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| b.count.cmp(&a.count)));
                        list.truncate(40);
                        update_snapshot(&inner_stats, |s| {
                            s.connections = list;
                        });
                    }
                } else {
                    if let Ok(mut state) = inner_stats.app_traffic_state.lock() {
                        if !state.prev_active.is_empty() {
                            state.prev_active.clear();
                        }
                    }
                    update_snapshot(&inner_stats, |s| {
                        if !s.connections.is_empty() {
                            s.connections.clear();
                        }
                    });
                }

                let should_poll_history = last_history_poll
                    .map(|t| t.elapsed() >= APP_TRAFFIC_POLL_INTERVAL)
                    .unwrap_or(true);
                if should_poll_history {
                    last_history_poll = Some(Instant::now());
                    let now = unix_now_i64();
                    let day_res = stats_client
                        .get_traffic_stats("app", Some(now - 86_400), Some(now))
                        .await;
                    let week_res = stats_client
                        .get_traffic_stats("app", Some(now - 7 * 86_400), Some(now))
                        .await;
                    if let Ok(mut state) = inner_stats.app_traffic_state.lock() {
                        if let Ok(day_report) = day_res {
                            let mut day_map = HashMap::new();
                            for item in day_report.items {
                                let label = clean_app_label(&item.name);
                                if label.is_empty() {
                                    continue;
                                }
                                let key = label.to_ascii_lowercase();
                                state.labels.entry(key.clone()).or_insert(label);
                                let total = item.up.saturating_add(item.down);
                                let entry = day_map.entry(key).or_insert(0u64);
                                *entry = entry.saturating_add(total);
                            }
                            state.day_totals = day_map;
                            app_traffic_dirty = true;
                        }
                        if let Ok(week_report) = week_res {
                            let mut week_map = HashMap::new();
                            for item in week_report.items {
                                let label = clean_app_label(&item.name);
                                if label.is_empty() {
                                    continue;
                                }
                                let key = label.to_ascii_lowercase();
                                state.labels.entry(key.clone()).or_insert(label);
                                let total = item.up.saturating_add(item.down);
                                let entry = week_map.entry(key).or_insert(0u64);
                                *entry = entry.saturating_add(total);
                            }
                            state.week_totals = week_map;
                            app_traffic_dirty = true;
                        }
                    }
                }

                if app_traffic_dirty {
                    let merged = inner_stats
                        .app_traffic_state
                        .lock()
                        .ok()
                        .map(|state| {
                            merge_app_traffic(
                                &state.labels,
                                &state.session_totals,
                                &state.day_totals,
                                &state.week_totals,
                                &state.last_outbounds,
                            )
                        })
                        .unwrap_or_default();
                    update_snapshot(&inner_stats, |s| {
                        s.app_traffic = merged;
                    });
                }

                let delay = if is_connected {
                    Duration::from_secs(1)
                } else {
                    Duration::from_secs(3)
                };

                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() { break; }
                    }
                    _ = tokio::time::sleep(delay) => {}
                }
            }
        });
    }

    // 4. Auto-failover health monitor
    {
        let inner_fo = Arc::clone(&inner);
        let mut rx = cancel_rx;
        inner.runtime.spawn(async move {
            let mut consecutive_failures: u32 = 0;
            loop {
                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() { break; }
                    }
                    _ = tokio::time::sleep(FAILOVER_CHECK_INTERVAL) => {}
                }
                if *rx.borrow() {
                    break;
                }

                let enabled = inner_fo.auto_failover.load(Ordering::SeqCst);
                let connected = inner_fo
                    .snapshot
                    .lock()
                    .map(|s| s.connection_state == "connected")
                    .unwrap_or(false);
                if !enabled || !connected {
                    consecutive_failures = 0;
                    continue;
                }

                let port = get_inbound_port(&inner_fo);
                let ok = diagnostics::probe_proxy_reachability(port).await;
                if ok {
                    consecutive_failures = 0;
                    continue;
                }

                consecutive_failures = consecutive_failures.saturating_add(1);
                if consecutive_failures < FAILOVER_FAILURE_THRESHOLD {
                    continue;
                }
                consecutive_failures = 0;

                let still_active = inner_fo.auto_failover.load(Ordering::SeqCst)
                    && inner_fo
                        .snapshot
                        .lock()
                        .map(|s| s.connection_state == "connected")
                        .unwrap_or(false);
                if still_active {
                    perform_auto_failover(&inner_fo).await;
                }
            }
        });
    }
}

async fn disconnect_async(inner: &EngineInner) {
    let _ = inner.sysproxy.disable();
    set_connected_since(inner, false);

    update_snapshot(inner, |s| {
        s.connection_state = "disconnecting".to_string();
        s.sysproxy_enabled = inner.sysproxy.is_enabled();
    });

    match inner.sidecar.client() {
        Ok(client) => match client.disconnect(true, 30).await {
            Ok(status) => {
                apply_status(inner, &status);
                update_snapshot(inner, |s| {
                    s.down_bps = 0;
                    s.up_bps = 0;
                    s.uptime_secs = 0;
                });
            }
            Err(err) => {
                update_snapshot(inner, |s| {
                    s.connection_state = "disconnected".to_string();
                    s.down_bps = 0;
                    s.up_bps = 0;
                    s.uptime_secs = 0;
                    s.notice = Some(format!("Disconnect warning: {err}"));
                });
            }
        },
        Err(_) => {
            update_snapshot(inner, |s| {
                s.connection_state = "disconnected".to_string();
                s.down_bps = 0;
                s.up_bps = 0;
                s.uptime_secs = 0;
            });
        }
    }
}

async fn auto_best_async(inner: &EngineInner, notice_override: Option<String>) {
    let client = match inner.sidecar.client() {
        Ok(c) => c,
        Err(e) => {
            set_notice(inner, e);
            return;
        }
    };

    let profiles = match client.list_profiles(None, None, None).await {
        Ok(p) => p,
        Err(e) => {
            set_notice(inner, format!("Failed to list profiles: {e}"));
            return;
        }
    };

    let ids: Vec<i64> = profiles.iter().map(|p| p.id).collect();
    if ids.is_empty() {
        set_notice(inner, "No profiles available to test.");
        return;
    }

    update_snapshot(inner, |s| {
        s.testing_latency = true;
        if notice_override.is_none() {
            s.notice = Some("Testing servers for best latency...".to_string());
        }
    });

    let results = run_latency_test_async(&client, &ids).await;
    update_snapshot(inner, |s| {
        s.testing_latency = false;
    });

    match results {
        Ok(list) => {
            refresh_profiles_async(inner, &client).await;
            let best = list
                .into_iter()
                .filter(|p| p.latency_ms > 0)
                .min_by_key(|p| p.latency_ms);

            if let Some(best_profile) = best {
                let best_name = format_display_name(&best_profile);
                connect_profile_async(inner, best_profile.id).await;
                let msg = notice_override
                    .unwrap_or_else(|| format!("Best server: {best_name} ({} ms)", best_profile.latency_ms));
                set_notice(inner, msg);
            } else {
                set_notice(inner, "No reachable servers responded to latency test.");
            }
        }
        Err(err) => {
            set_notice(inner, format!("Latency test failed: {err}"));
        }
    }
}

async fn set_sysproxy_async(inner: &EngineInner, enable: bool, notice_override: Option<String>) {
    inner
        .auto_sysproxy_on_connect
        .store(enable, Ordering::SeqCst);

    if enable {
        let mut port = get_inbound_port(inner);
        if let Ok(client) = inner.sidecar.client() {
            if let Ok(status) = client.get_status().await {
                if status.tun {
                    let _ = client.set_modes(Some(false), None, true, 30).await;
                }
                if let Some(ib) = status.inbound {
                    if ib.port > 0 {
                        port = ib.port;
                        set_inbound_port(inner, port);
                    }
                }
            }
        }
        if let Err(err) = inner.sysproxy.enable(port) {
            set_notice(inner, format!("Failed to enable system proxy: {err}"));
            return;
        }
    } else if let Err(err) = inner.sysproxy.disable() {
        set_notice(inner, format!("Failed to disable system proxy: {err}"));
        return;
    }

    let actual = inner.sysproxy.is_enabled();
    update_snapshot(inner, |s| {
        s.sysproxy_enabled = actual;
        s.notice = Some(notice_override.unwrap_or_else(|| {
            if actual {
                "System proxy enabled".to_string()
            } else {
                "System proxy disabled".to_string()
            }
        }));
    });
}

async fn set_tun_async(inner: &EngineInner, target_tun: bool, notice_override: Option<String>) {
    let client = match inner.sidecar.client() {
        Ok(c) => c,
        Err(e) => {
            set_notice(inner, e);
            return;
        }
    };

    match client.set_modes(Some(target_tun), None, true, 30).await {
        Ok(status) => {
            if status.tun {
                let _ = inner.sysproxy.disable();
                inner
                    .auto_sysproxy_on_connect
                    .store(false, Ordering::SeqCst);
            } else {
                inner
                    .auto_sysproxy_on_connect
                    .store(true, Ordering::SeqCst);
                if status.state == "running" {
                    let port = status
                        .inbound
                        .as_ref()
                        .filter(|ib| ib.port > 0)
                        .map(|ib| ib.port)
                        .unwrap_or_else(|| get_inbound_port(inner));
                    let _ = inner.sysproxy.enable(port);
                }
            }
            apply_status(inner, &status);
            set_notice(
                inner,
                notice_override.unwrap_or_else(|| {
                    if status.tun {
                        "TUN mode enabled".to_string()
                    } else {
                        "TUN mode disabled".to_string()
                    }
                }),
            );
        }
        Err(err) => {
            set_notice(inner, format!("Failed to toggle TUN: {err}"));
        }
    }
}

async fn perform_auto_failover(inner: &EngineInner) {
    let client = match inner.sidecar.client() {
        Ok(c) => c,
        Err(_) => return,
    };

    let dead_id = inner.snapshot.lock().ok().and_then(|s| s.active_profile_id);
    let profiles = match client.list_profiles(None, None, None).await {
        Ok(p) => p,
        Err(_) => return,
    };
    let ids: Vec<i64> = profiles.iter().map(|p| p.id).collect();
    if ids.is_empty() {
        return;
    }

    update_snapshot(inner, |s| {
        s.testing_latency = true;
    });
    let res = run_latency_test_async(&client, &ids).await;
    update_snapshot(inner, |s| {
        s.testing_latency = false;
    });

    if let Ok(list) = res {
        refresh_profiles_async(inner, &client).await;
        if let Some(best) = pick_failover_profile(&list, dead_id) {
            let name = format_display_name(best);
            let ms = best.latency_ms;
            let best_id = best.id;
            connect_profile_async(inner, best_id).await;
            set_notice(inner, format!("Failover: switched to {name} ({ms} ms)"));
        }
    }
}

async fn connect_profile_async(inner: &EngineInner, id: i64) {
    let client = match inner.sidecar.client() {
        Ok(c) => c,
        Err(e) => {
            set_notice(inner, e);
            return;
        }
    };

    update_snapshot(inner, |s| {
        s.connection_state = "connecting".to_string();
    });

    match client.connect_profile(id, true, 30).await {
        Ok(status) => {
            let inbound_port = status
                .inbound
                .as_ref()
                .filter(|ib| ib.enabled && ib.port > 0)
                .map(|ib| {
                    set_inbound_port(inner, ib.port);
                    ib.port
                })
                .unwrap_or_else(|| get_inbound_port(inner));

            if status.state == "running"
                && !status.tun
                && inner.auto_sysproxy_on_connect.load(Ordering::SeqCst)
            {
                if let Err(err) = inner.sysproxy.enable(inbound_port) {
                    set_notice(
                        inner,
                        format!("Connected, but failed to enable system proxy: {err}"),
                    );
                }
            }

            apply_status(inner, &status);
            refresh_profiles_async(inner, &client).await;
        }
        Err(err) => {
            update_snapshot(inner, |s| {
                s.connection_state = "disconnected".to_string();
                s.notice = Some(format!("Connect failed: {err}"));
            });
        }
    }
}

async fn refresh_all_async(inner: &EngineInner, client: &CoreClient) {
    if let Ok(status) = client.get_status().await {
        apply_status(inner, &status);
    }
    refresh_groups_async(inner, client).await;
    refresh_profiles_async(inner, client).await;
    refresh_routes_async(inner, client).await;
    refresh_settings_and_warp_async(inner, client).await;
}

async fn refresh_settings_and_warp_async(inner: &EngineInner, client: &CoreClient) {
    let settings = client.get_settings().await.ok();
    let warp = client.get_warp().await.ok();
    if settings.is_none() && warp.is_none() {
        return;
    }
    update_snapshot(inner, |s| {
        if let Some(ref map) = settings {
            if let Some(ks) = map.get("kill_switch").and_then(Value::as_bool) {
                s.kill_switch = ks;
            }
            if let Some(auto) = map.get("remember_enable").and_then(Value::as_bool) {
                s.auto_connect = auto;
            }
            if let Some(addr) = map.get("inbound_address").and_then(Value::as_str) {
                s.allow_lan = addr == "0.0.0.0" || addr == "::";
            }
        }
        if let Some(ref w) = warp {
            s.warp_registered = w.configured;
            s.warp_enabled = w.enabled;
        }
    });
}

async fn refresh_groups_async(inner: &EngineInner, client: &CoreClient) {
    if let Ok(groups) = client.list_groups().await {
        let mapped: Vec<SimpleGroup> = groups
            .into_iter()
            .map(|g| SimpleGroup {
                id: g.id,
                name: g.name,
                profile_count: g.profile_count,
                is_subscription: g.subscription,
            })
            .collect();
        update_snapshot(inner, |s| s.groups = mapped);
    }
}

async fn refresh_profiles_async(inner: &EngineInner, client: &CoreClient) {
    if let Ok(profiles) = client.list_profiles(None, None, None).await {
        let mapped: Vec<SimpleProfile> = profiles.iter().map(map_simple_profile).collect();
        update_snapshot(inner, |s| {
            if let Some(active_id) = s.active_profile_id {
                if let Some(active) = mapped.iter().find(|p| p.id == active_id) {
                    s.active_profile_name = active.name.clone();
                    s.active_latency_ms = active.latency_ms;
                }
            }
            s.profiles = mapped;
        });
    }
}

async fn refresh_routes_async(inner: &EngineInner, client: &CoreClient) {
    if let Ok(routes) = client.list_routes().await {
        let mut out = Vec::with_capacity(routes.len());
        for r in routes {
            match client.get_route_detail(r.id).await {
                Ok(detail) => {
                    out.push(SimpleRoute {
                        id: detail.id,
                        name: detail.name,
                        active: detail.active,
                        default_outbound: detail.default_outbound,
                        direct: detail.simple.direct,
                        proxy: detail.simple.proxy,
                        block: detail.simple.block,
                    });
                }
                Err(_) => {
                    out.push(SimpleRoute {
                        id: r.id,
                        name: r.name,
                        active: r.active,
                        default_outbound: -1,
                        direct: String::new(),
                        proxy: String::new(),
                        block: String::new(),
                    });
                }
            }
        }
        update_snapshot(inner, |s| s.routes = out);
    }
}

fn apply_status(inner: &EngineInner, status: &CoreStatus) {
    let conn_state = map_connection_state(&status.state);
    let is_connected = conn_state == "connected";
    set_connected_since(inner, is_connected);

    if let Some(ref ib) = status.inbound {
        if ib.port > 0 {
            set_inbound_port(inner, ib.port);
        }
    }

    let uptime = if is_connected {
        get_uptime_secs(inner)
    } else {
        0
    };
    if status.tun && inner.sysproxy.is_enabled() {
        let _ = inner.sysproxy.disable();
        inner
            .auto_sysproxy_on_connect
            .store(false, Ordering::SeqCst);
    }
    let sysproxy_enabled = inner.sysproxy.is_enabled();

    update_snapshot(inner, |s| {
        s.connection_state = conn_state.to_string();
        s.tun_enabled = status.tun;
        s.sysproxy_enabled = sysproxy_enabled;
        s.uptime_secs = uptime;
        if let Some(ref ib) = status.inbound {
            if !ib.address.is_empty() {
                s.allow_lan = ib.address == "0.0.0.0" || ib.address == "::";
            }
        }
        if let Some(ref p) = status.profile {
            s.active_profile_id = Some(p.id);
            s.active_profile_name = format_display_name(p);
            s.active_latency_ms = map_latency(p.latency_ms);
        } else if status.last_profile_id > 0 && s.active_profile_id.is_none() {
            s.active_profile_id = Some(status.last_profile_id);
        }
    });
}

async fn run_latency_test_async(
    client: &CoreClient,
    profile_ids: &[i64],
) -> Result<Vec<CoreProfile>, String> {
    let body = json!({
        "kind": "latency",
        "profiles": profile_ids,
        "wait": false,
    });
    let mut job = client
        .start_test(body, 60)
        .await
        .map_err(|e| e.to_string())?;

    let deadline = Instant::now() + Duration::from_secs(120);
    while job.state == "running" && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(350)).await;
        job = client.get_test(job.id).await.map_err(|e| e.to_string())?;
    }

    Ok(job.results.unwrap_or_default())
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
        .trim_start_matches(|c: char| {
            c.is_whitespace() || c == '·' || c == '-' || c == '—' || c == '|'
        })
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
        if first.len() == 2
            && first.chars().all(|c| c.is_ascii_alphabetic())
            && !rest.trim().is_empty()
        {
            return (first.to_ascii_uppercase(), rest.trim().to_string());
        }
    }

    (String::new(), trimmed.to_string())
}

fn format_display_name(p: &CoreProfile) -> String {
    let (country_code, city) = parse_country_and_city(&p.name, &p.country);
    if !country_code.is_empty() && city != p.name {
        format!("{country_code} · {city}")
    } else {
        p.name.clone()
    }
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

fn map_simple_profile(p: &CoreProfile) -> SimpleProfile {
    let (address, port) = parse_host_port(&p.address);
    SimpleProfile {
        id: p.id,
        group_id: p.group,
        name: format_display_name(p),
        protocol: map_protocol(&p.profile_type),
        address,
        port,
        latency_ms: map_latency(p.latency_ms),
    }
}

fn unix_secs_to_hms(ts: i64) -> String {
    let secs = ts.max(0).rem_euclid(86_400);
    let hour = secs / 3600;
    let minute = (secs % 3600) / 60;
    let second = secs % 60;
    format!("{hour:02}:{minute:02}:{second:02}")
}

fn format_log_line(line: &LogLine) -> String {
    format!("{} {}", unix_secs_to_hms(line.time), line.text.trim())
}

async fn reload_running_profile(client: &CoreClient, profile_id: i64) -> Result<(), String> {
    if client
        .connect_profile_with_options(profile_id, true, true, 30)
        .await
        .is_ok()
    {
        return Ok(());
    }
    let _ = client.disconnect(true, 30).await;
    client
        .connect_profile(profile_id, true, 30)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

async fn close_matching_blocked_connections(client: &CoreClient, block_text: &str) {
    let blocked_tokens: Vec<String> = block_text
        .lines()
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| !l.is_empty())
        .collect();
    if blocked_tokens.is_empty() {
        return;
    }
    if let Ok(conns) = client.list_connections().await {
        let ids: Vec<String> = conns
            .connections
            .into_iter()
            .filter(|c| {
                let proc_lc = c.process.trim().to_ascii_lowercase();
                let proc_tok = format!("processname:{proc_lc}");
                let proc_alt = format!("process:{proc_lc}");
                let dom_tok = format!("domain:{}", c.domain.trim().to_ascii_lowercase());
                (!proc_lc.is_empty()
                    && (blocked_tokens.contains(&proc_tok) || blocked_tokens.contains(&proc_alt)))
                    || (!c.domain.trim().is_empty() && blocked_tokens.contains(&dom_tok))
            })
            .map(|c| c.id)
            .collect();
        if !ids.is_empty() {
            let _ = client.close_connections(Some(&ids), false).await;
        }
    }
}

fn normalize_rule_lines(input: &str) -> String {
    let mut out = Vec::new();
    for raw in input.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest) = lower
            .strip_prefix("processname:")
            .map(|_| &trimmed["processname:".len()..])
            .or_else(|| lower.strip_prefix("process_name:").map(|_| &trimmed["process_name:".len()..]))
            .or_else(|| lower.strip_prefix("process:").map(|_| &trimmed["process:".len()..]))
            .or_else(|| lower.strip_prefix("exe:").map(|_| &trimmed["exe:".len()..]))
        {
            let name = rest.trim();
            if !name.is_empty() {
                // Core simple-route schema requires exact camelCase `processName:`!
                out.push(format!("processName:{name}"));
            }
        } else if let Some(rest) = lower
            .strip_prefix("processpath:")
            .map(|_| &trimmed["processpath:".len()..])
            .or_else(|| lower.strip_prefix("process_path:").map(|_| &trimmed["process_path:".len()..]))
        {
            let path = rest.trim();
            if !path.is_empty() {
                out.push(format!("processPath:{path}"));
            }
        } else {
            out.push(trimmed.to_string());
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        format!("{}\n", out.join("\n"))
    }
}

fn merge_route_tokens(existing: &str, additions: &[&str]) -> String {
    let mut lines: Vec<String> = existing
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToOwned::to_owned)
        .collect();

    for &item in additions {
        if !lines.iter().any(|l| l.eq_ignore_ascii_case(item)) {
            lines.push(item.to_string());
        }
    }

    lines.join("\n")
}

fn core_prefs_path() -> Result<PathBuf, String> {
    Ok(shared_app_data_dir()?.join(CORE_PREFS_FILE))
}

fn load_core_prefs() -> CorePrefs {
    let Ok(path) = core_prefs_path() else {
        return CorePrefs::default();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return CorePrefs::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_core_prefs(prefs: &CorePrefs) -> Result<(), String> {
    let path = core_prefs_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(prefs).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())
}

fn unix_now_i64() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn clean_app_label(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE")
        .to_string()
}

fn accumulate_session_deltas(
    session_totals: &mut HashMap<String, u64>,
    prev_active: &mut HashMap<String, u64>,
    current_active: &HashMap<String, u64>,
) {
    for (key, &current_bytes) in current_active {
        let prev_bytes = prev_active.get(key).copied().unwrap_or(0);
        if current_bytes > prev_bytes {
            let delta = current_bytes - prev_bytes;
            *session_totals.entry(key.clone()).or_insert(0) = session_totals
                .get(key)
                .copied()
                .unwrap_or(0)
                .saturating_add(delta);
        }
    }
    prev_active.clear();
    prev_active.extend(current_active.iter().map(|(k, &v)| (k.clone(), v)));
}

fn merge_app_traffic(
    labels: &HashMap<String, String>,
    session_totals: &HashMap<String, u64>,
    day_totals: &HashMap<String, u64>,
    week_totals: &HashMap<String, u64>,
    last_outbounds: &HashMap<String, String>,
) -> Vec<AppTrafficStat> {
    let mut keys: HashSet<&String> = HashSet::new();
    keys.extend(session_totals.keys());
    keys.extend(day_totals.keys());
    keys.extend(week_totals.keys());

    let mut out: Vec<AppTrafficStat> = keys
        .into_iter()
        .map(|key| {
            let session_bytes = session_totals.get(key).copied().unwrap_or(0);
            let day_bytes = day_totals.get(key).copied().unwrap_or(0).max(session_bytes);
            let week_bytes = week_totals.get(key).copied().unwrap_or(0).max(day_bytes);
            let label = labels.get(key).cloned().unwrap_or_else(|| key.clone());
            let last_outbound = last_outbounds.get(key).cloned().unwrap_or_default();
            AppTrafficStat {
                label,
                session_bytes,
                day_bytes,
                week_bytes,
                last_outbound,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.week_bytes
            .cmp(&a.week_bytes)
            .then_with(|| b.session_bytes.cmp(&a.session_bytes))
            .then_with(|| a.label.cmp(&b.label))
    });
    out.truncate(MAX_APP_TRAFFIC_ITEMS);
    out
}

fn pick_failover_profile(profiles: &[CoreProfile], dead_id: Option<i64>) -> Option<&CoreProfile> {
    let best_other = profiles
        .iter()
        .filter(|p| p.latency_ms > 0 && Some(p.id) != dead_id)
        .min_by_key(|p| p.latency_ms);
    if best_other.is_some() {
        return best_other;
    }
    profiles
        .iter()
        .filter(|p| p.latency_ms > 0)
        .min_by_key(|p| p.latency_ms)
}

fn format_smart_notice(action: &str, reason: &str) -> String {
    let r = reason.trim();
    if r.is_empty() {
        format!("Smart profile: {action}")
    } else {
        format!("Smart profile: {r} -> {action}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accumulates_session_deltas_without_double_counting() {
        let mut session = HashMap::new();
        let mut prev = HashMap::new();

        // Tick 1: chrome has 100 bytes active
        let tick1 = HashMap::from([("chrome".to_string(), 100)]);
        accumulate_session_deltas(&mut session, &mut prev, &tick1);
        assert_eq!(session.get("chrome"), Some(&100));

        // Tick 2: same 100 bytes active -> no double count
        accumulate_session_deltas(&mut session, &mut prev, &tick1);
        assert_eq!(session.get("chrome"), Some(&100));

        // Tick 3: grew to 160 -> adds +60
        let tick3 = HashMap::from([("chrome".to_string(), 160)]);
        accumulate_session_deltas(&mut session, &mut prev, &tick3);
        assert_eq!(session.get("chrome"), Some(&160));

        // Tick 4: socket closed -> stays at 160
        let tick4 = HashMap::new();
        accumulate_session_deltas(&mut session, &mut prev, &tick4);
        assert_eq!(session.get("chrome"), Some(&160));

        // Tick 5: new socket with 40 -> adds +40
        let tick5 = HashMap::from([("chrome".to_string(), 40)]);
        accumulate_session_deltas(&mut session, &mut prev, &tick5);
        assert_eq!(session.get("chrome"), Some(&200));
    }

    #[test]
    fn merges_and_sorts_top_30_app_traffic() {
        let mut labels = HashMap::new();
        let mut session = HashMap::new();
        let mut day = HashMap::new();
        let mut week = HashMap::new();

        for i in 0..35u64 {
            let k = format!("app{i}");
            labels.insert(k.clone(), format!("App{i}"));
            session.insert(k.clone(), i);
            day.insert(k.clone(), i * 2);
            week.insert(k, i * 10);
        }

        let mut outbounds = HashMap::new();
        outbounds.insert("app34".to_string(), "direct".to_string());

        let merged = merge_app_traffic(&labels, &session, &day, &week, &outbounds);
        assert_eq!(merged.len(), 30);
        assert_eq!(merged[0].label, "App34");
        assert_eq!(merged[0].week_bytes, 340);
        assert_eq!(merged[0].last_outbound, "direct");
        assert_eq!(merged[29].label, "App5");
        assert_eq!(merged[29].last_outbound, "");
    }

    #[test]
    fn picks_best_alternate_failover_profile() {
        let p1 = CoreProfile {
            id: 1,
            latency_ms: 40,
            ..CoreProfile::default()
        };
        let p2 = CoreProfile {
            id: 2,
            latency_ms: 85,
            ..CoreProfile::default()
        };
        let p3 = CoreProfile {
            id: 3,
            latency_ms: 0,
            ..CoreProfile::default()
        };

        // Prefer p2 over dead p1 even though p1 had lower cached latency
        let all_three = [p1.clone(), p2.clone(), p3.clone()];
        let picked = pick_failover_profile(&all_three, Some(1))
            .expect("should pick alternate");
        assert_eq!(picked.id, 2);

        // Fall back to dead p1 if it is the only one alive
        let only_p1 = [p1, p3];
        let fallback = pick_failover_profile(&only_p1, Some(1))
            .expect("should fall back to only alive profile");
        assert_eq!(fallback.id, 1);

        // Return None if nothing is reachable
        assert!(pick_failover_profile(&[CoreProfile::default()], Some(1)).is_none());
    }

    #[test]
    fn formats_smart_action_notices_cleanly() {
        assert_eq!(
            format_smart_notice("disconnect", "cs2.exe"),
            "Smart profile: cs2.exe -> disconnect"
        );
        assert_eq!(format_smart_notice("tun", "  "), "Smart profile: tun");
    }
}
