use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tokio::sync::Mutex;

use crate::crypto::{load_key_file, DEFAULT_PORT, KEY_LEN};
use crate::error::CoreError;
use crate::transport::{RpcRequest, RpcResponse, CoreConnection};
use crate::types::{
    BackupChunk, BackupMeta, ConnectionsResponse, GeoAssetFile, GeoAssetsResponse,
    Group, GroupsResponse, ImportResult, LiveStats, Profile, ProfileConfig, ProfilesResponse,
    PutSettingsResponse, RestoreInit, RestoreStatus, Route, RouteDetail, RouteSchema,
    RoutesResponse, SettingsResponse, Status, TestJob, TestsResponse, TrafficReport, WarpStatus,
};

const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(30);
const READ_TIMEOUT_MARGIN_SECS: u64 = 15;
const WARP_REGISTER_READ_TIMEOUT: Duration = Duration::from_secs(110);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    pub host: String,
    pub port: u16,
    pub key: [u8; KEY_LEN],
}

impl ClientConfig {
    pub fn localhost(port: u16, key: [u8; KEY_LEN]) -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port,
            key,
        }
    }

    pub fn from_key_file(
        host: impl Into<String>,
        port: u16,
        path: &Path,
    ) -> Result<Self, CoreError> {
        let key = load_key_file(path)?;
        Ok(Self {
            host: host.into(),
            port,
            key,
        })
    }

    pub fn addr(&self) -> String {
        if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self::localhost(DEFAULT_PORT, [0u8; KEY_LEN])
    }
}

fn wait_read_timeout(wait: bool, timeout_secs: u64) -> Duration {
    if wait {
        Duration::from_secs(timeout_secs.saturating_add(READ_TIMEOUT_MARGIN_SECS))
    } else {
        DEFAULT_READ_TIMEOUT
    }
}

fn body_wait_timeout(body: &Value, default_timeout_secs: u64) -> Duration {
    let wait = body.get("wait").and_then(Value::as_bool).unwrap_or(true);
    let timeout = body
        .get("timeout")
        .and_then(Value::as_u64)
        .unwrap_or(default_timeout_secs);
    wait_read_timeout(wait, timeout)
}

fn decode_value<T: DeserializeOwned>(value: Value) -> Result<T, CoreError> {
    serde_json::from_value(value).map_err(|e| CoreError::Json(e.to_string()))
}

fn response_to_value(resp: RpcResponse) -> Result<Value, CoreError> {
    if (200..300).contains(&resp.status) {
        Ok(resp.body)
    } else if let Some(err) = resp.error {
        Err(CoreError::Api {
            status: resp.status,
            code: err.code,
            message: err.message,
        })
    } else {
        Err(CoreError::Api {
            status: resp.status,
            code: "unknown".to_string(),
            message: format!("HTTP {} with no error payload", resp.status),
        })
    }
}

/// Cloneable encrypted RPC client for Aether Core API v1.
///
/// Uses a single mutex-guarded RPC socket and automatically reconnects once on
/// stale idle connections or broken transport errors. Event and log long-polls
/// must use `EventStreamClient` and `LogStreamClient` on dedicated sockets.
#[derive(Clone)]
pub struct CoreClient {
    config: ClientConfig,
    conn: Arc<Mutex<Option<CoreConnection>>>,
}

impl CoreClient {
    pub fn new(config: ClientConfig) -> Self {
        Self {
            config,
            conn: Arc::new(Mutex::new(None)),
        }
    }

    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Sends a raw RPC request, reconnecting once if the cached socket is stale or broken.
    pub async fn request_raw(
        &self,
        req: &RpcRequest,
        read_timeout: Duration,
    ) -> Result<RpcResponse, CoreError> {
        let mut guard = self.conn.lock().await;
        for attempt in 0..2 {
            let needs_connect = match guard.as_ref() {
                None => true,
                Some(c) => c.is_idle_stale(),
            };
            if needs_connect {
                *guard = None;
                let conn = CoreConnection::connect(&self.config.addr(), self.config.key).await?;
                *guard = Some(conn);
            }

            let conn = guard.as_mut().expect("connection initialized above");
            match conn.request(req, read_timeout).await {
                Ok(resp) => return Ok(resp),
                Err(err) => {
                    *guard = None;
                    if attempt == 0 && matches!(err, CoreError::Transport(_)) {
                        continue;
                    }
                    return Err(err);
                }
            }
        }
        unreachable!("loop returns on attempt 0 or 1")
    }

    /// Sends a request and returns the response `body` on 2xx or `CoreError::Api` otherwise.
    pub async fn request_json(
        &self,
        method: &str,
        path: &str,
        query: Option<BTreeMap<String, String>>,
        body: Option<Value>,
        read_timeout: Duration,
    ) -> Result<Value, CoreError> {
        let req = RpcRequest::new(method, path, query, body);
        let resp = self.request_raw(&req, read_timeout).await?;
        response_to_value(resp)
    }

    async fn get_typed<T: DeserializeOwned>(
        &self,
        path: &str,
        query: Option<BTreeMap<String, String>>,
    ) -> Result<T, CoreError> {
        let val = self
            .request_json("GET", path, query, None, DEFAULT_READ_TIMEOUT)
            .await?;
        decode_value(val)
    }

    // --- Status ---

    pub async fn get_status(&self) -> Result<Status, CoreError> {
        self.get_typed("/v1/status", None).await
    }

    // --- Groups ---

    pub async fn list_groups(&self) -> Result<Vec<Group>, CoreError> {
        let resp: GroupsResponse = self.get_typed("/v1/groups", None).await?;
        Ok(resp.groups)
    }

    pub async fn create_group(&self, body: Value) -> Result<Value, CoreError> {
        let timeout = body_wait_timeout(&body, 60);
        self.request_json("POST", "/v1/groups", None, Some(body), timeout)
            .await
    }

    pub async fn update_group(
        &self,
        id: i64,
        wait: bool,
        timeout: u64,
    ) -> Result<Value, CoreError> {
        let body = json!({ "wait": wait, "timeout": timeout });
        self.request_json(
            "POST",
            &format!("/v1/groups/{id}/update"),
            None,
            Some(body),
            wait_read_timeout(wait, timeout),
        )
        .await
    }

    pub async fn update_all_groups(&self, wait: bool, timeout: u64) -> Result<Value, CoreError> {
        let body = json!({ "wait": wait, "timeout": timeout });
        self.request_json(
            "POST",
            "/v1/groups/update",
            None,
            Some(body),
            wait_read_timeout(wait, timeout),
        )
        .await
    }

    pub async fn delete_group(
        &self,
        id: i64,
        wait: bool,
        timeout: u64,
    ) -> Result<Value, CoreError> {
        let body = json!({ "wait": wait, "timeout": timeout });
        self.request_json(
            "DELETE",
            &format!("/v1/groups/{id}"),
            None,
            Some(body),
            wait_read_timeout(wait, timeout),
        )
        .await
    }

    // --- Profiles & Import ---

    pub async fn list_profiles(
        &self,
        group: Option<i64>,
        name: Option<&str>,
        ids: Option<&[i64]>,
    ) -> Result<Vec<Profile>, CoreError> {
        let mut query = BTreeMap::new();
        if let Some(g) = group {
            query.insert("group".to_string(), g.to_string());
        }
        if let Some(n) = name {
            query.insert("name".to_string(), n.to_string());
        }
        if let Some(list) = ids {
            let joined = list
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            query.insert("ids".to_string(), joined);
        }
        let query = if query.is_empty() { None } else { Some(query) };
        let resp: ProfilesResponse = self.get_typed("/v1/profiles", query).await?;
        Ok(resp.profiles)
    }

    pub async fn get_profile(&self, id: i64) -> Result<Profile, CoreError> {
        self.get_typed(&format!("/v1/profiles/{id}"), None).await
    }

    pub async fn get_profile_config(&self, id: i64) -> Result<ProfileConfig, CoreError> {
        self.get_typed(&format!("/v1/profiles/{id}/config"), None)
            .await
    }

    pub async fn put_profile_config(&self, id: i64, body: Value) -> Result<Value, CoreError> {
        self.request_json(
            "PUT",
            &format!("/v1/profiles/{id}/config"),
            None,
            Some(body),
            DEFAULT_READ_TIMEOUT,
        )
        .await
    }

    pub async fn import_profiles(
        &self,
        text: &str,
        group: Option<i64>,
        wait: bool,
        timeout: u64,
    ) -> Result<ImportResult, CoreError> {
        let mut obj = Map::new();
        obj.insert("as".to_string(), json!("profiles"));
        obj.insert("text".to_string(), json!(text));
        if let Some(g) = group {
            obj.insert("group".to_string(), json!(g));
        }
        obj.insert("wait".to_string(), json!(wait));
        obj.insert("timeout".to_string(), json!(timeout));
        let val = self
            .request_json(
                "POST",
                "/v1/import",
                None,
                Some(Value::Object(obj)),
                wait_read_timeout(wait, timeout),
            )
            .await?;
        decode_value(val)
    }

    pub async fn import_url(
        &self,
        url: &str,
        group: Option<i64>,
        wait: bool,
        timeout: u64,
    ) -> Result<Value, CoreError> {
        let mut obj = Map::new();
        obj.insert("as".to_string(), json!("url"));
        obj.insert("url".to_string(), json!(url));
        if let Some(g) = group {
            obj.insert("group".to_string(), json!(g));
        }
        obj.insert("wait".to_string(), json!(wait));
        obj.insert("timeout".to_string(), json!(timeout));
        self.request_json(
            "POST",
            "/v1/import",
            None,
            Some(Value::Object(obj)),
            wait_read_timeout(wait, timeout),
        )
        .await
    }

    pub async fn delete_profiles(
        &self,
        ids: &[i64],
        wait: bool,
        timeout: u64,
    ) -> Result<Value, CoreError> {
        let body = json!({ "profiles": ids, "wait": wait, "timeout": timeout });
        self.request_json(
            "DELETE",
            "/v1/profiles",
            None,
            Some(body),
            wait_read_timeout(wait, timeout),
        )
        .await
    }

    // --- Connection & Modes ---

    pub async fn connect_profile(
        &self,
        profile_id: i64,
        wait: bool,
        timeout: u64,
    ) -> Result<Status, CoreError> {
        self.connect_profile_with_options(profile_id, false, wait, timeout)
            .await
    }

    pub async fn connect_profile_with_options(
        &self,
        profile_id: i64,
        restart: bool,
        wait: bool,
        timeout: u64,
    ) -> Result<Status, CoreError> {
        let mut body = json!({ "profile": profile_id, "wait": wait, "timeout": timeout });
        if restart {
            body["restart"] = json!(true);
        }
        let val = self
            .request_json(
                "PUT",
                "/v1/connection",
                None,
                Some(body),
                wait_read_timeout(wait, timeout),
            )
            .await?;
        decode_value(val)
    }

    pub async fn disconnect(&self, wait: bool, timeout: u64) -> Result<Status, CoreError> {
        let body = json!({ "wait": wait, "timeout": timeout });
        let val = self
            .request_json(
                "DELETE",
                "/v1/connection",
                None,
                Some(body),
                wait_read_timeout(wait, timeout),
            )
            .await?;
        decode_value(val)
    }

    pub async fn set_modes(
        &self,
        tun: Option<bool>,
        system_proxy: Option<bool>,
        wait: bool,
        timeout: u64,
    ) -> Result<Status, CoreError> {
        let mut obj = Map::new();
        if let Some(v) = tun {
            obj.insert("tun".to_string(), json!(v));
        }
        if let Some(v) = system_proxy {
            obj.insert("system_proxy".to_string(), json!(v));
        }
        obj.insert("wait".to_string(), json!(wait));
        obj.insert("timeout".to_string(), json!(timeout));
        let val = self
            .request_json(
                "PUT",
                "/v1/modes",
                None,
                Some(Value::Object(obj)),
                wait_read_timeout(wait, timeout),
            )
            .await?;
        decode_value(val)
    }

    // --- Routes ---

    pub async fn list_routes(&self) -> Result<Vec<Route>, CoreError> {
        let resp: RoutesResponse = self.get_typed("/v1/routes", None).await?;
        Ok(resp.routes)
    }

    pub async fn set_active_route(
        &self,
        id: i64,
        wait: bool,
        timeout: u64,
    ) -> Result<Status, CoreError> {
        let body = json!({ "id": id, "wait": wait, "timeout": timeout });
        let val = self
            .request_json(
                "PUT",
                "/v1/routes/active",
                None,
                Some(body),
                wait_read_timeout(wait, timeout),
            )
            .await?;
        decode_value(val)
    }

    pub async fn get_route_schema(&self) -> Result<RouteSchema, CoreError> {
        self.get_typed("/v1/routes/schema", None).await
    }

    pub async fn get_route_detail(&self, id: i64) -> Result<RouteDetail, CoreError> {
        self.get_typed(&format!("/v1/routes/{id}"), None).await
    }

    pub async fn create_route(&self, body: Value) -> Result<Value, CoreError> {
        self.request_json("POST", "/v1/routes", None, Some(body), DEFAULT_READ_TIMEOUT)
            .await
    }

    pub async fn update_route(&self, id: i64, body: Value) -> Result<Value, CoreError> {
        self.request_json(
            "PUT",
            &format!("/v1/routes/{id}"),
            None,
            Some(body),
            DEFAULT_READ_TIMEOUT,
        )
        .await
    }

    pub async fn delete_route(&self, id: i64) -> Result<Value, CoreError> {
        self.request_json(
            "DELETE",
            &format!("/v1/routes/{id}"),
            None,
            None,
            DEFAULT_READ_TIMEOUT,
        )
        .await
    }

    // --- WARP ---

    pub async fn get_warp(&self) -> Result<WarpStatus, CoreError> {
        self.get_typed("/v1/warp", None).await
    }

    pub async fn put_warp(
        &self,
        enabled: Option<bool>,
        mode: Option<&str>,
    ) -> Result<Value, CoreError> {
        let mut obj = Map::new();
        if let Some(v) = enabled {
            obj.insert("enabled".to_string(), json!(v));
        }
        if let Some(m) = mode {
            obj.insert("mode".to_string(), json!(m));
        }
        self.request_json(
            "PUT",
            "/v1/warp",
            None,
            Some(Value::Object(obj)),
            DEFAULT_READ_TIMEOUT,
        )
        .await
    }

    pub async fn register_warp(
        &self,
        mode: Option<&str>,
        accept_terms: bool,
    ) -> Result<Value, CoreError> {
        let mut obj = Map::new();
        if let Some(m) = mode {
            obj.insert("mode".to_string(), json!(m));
        }
        obj.insert("accept_terms".to_string(), json!(accept_terms));
        self.request_json(
            "POST",
            "/v1/warp/register",
            None,
            Some(Value::Object(obj)),
            WARP_REGISTER_READ_TIMEOUT,
        )
        .await
    }

    // --- Tests ---

    pub async fn start_test(
        &self,
        body: Value,
        timeout_secs: u64,
    ) -> Result<TestJob, CoreError> {
        let read_timeout = Duration::from_secs(timeout_secs.saturating_add(READ_TIMEOUT_MARGIN_SECS));
        let val = self
            .request_json("POST", "/v1/tests", None, Some(body), read_timeout)
            .await?;
        decode_value(val)
    }

    pub async fn list_tests(&self) -> Result<Vec<TestJob>, CoreError> {
        let resp: TestsResponse = self.get_typed("/v1/tests", None).await?;
        Ok(resp.jobs)
    }

    pub async fn get_test(&self, id: i64) -> Result<TestJob, CoreError> {
        self.get_typed(&format!("/v1/tests/{id}"), None).await
    }

    pub async fn cancel_test(&self, id: i64) -> Result<TestJob, CoreError> {
        let val = self
            .request_json(
                "DELETE",
                &format!("/v1/tests/{id}"),
                None,
                None,
                DEFAULT_READ_TIMEOUT,
            )
            .await?;
        decode_value(val)
    }

    pub async fn clear_test_results(&self, ids: &[i64]) -> Result<Value, CoreError> {
        self.request_json(
            "DELETE",
            "/v1/results",
            None,
            Some(json!({ "profiles": ids })),
            DEFAULT_READ_TIMEOUT,
        )
        .await
    }

    // --- Stats & Connections ---

    pub async fn get_live_stats(&self) -> Result<LiveStats, CoreError> {
        self.get_typed("/v1/stats/live", None).await
    }

    pub async fn get_traffic_stats(
        &self,
        by: &str,
        from: Option<i64>,
        to: Option<i64>,
    ) -> Result<TrafficReport, CoreError> {
        let mut query = BTreeMap::new();
        query.insert("by".to_string(), by.to_string());
        if let Some(f) = from {
            query.insert("from".to_string(), f.to_string());
        }
        if let Some(t) = to {
            query.insert("to".to_string(), t.to_string());
        }
        self.get_typed("/v1/stats/traffic", Some(query)).await
    }

    pub async fn list_connections(&self) -> Result<ConnectionsResponse, CoreError> {
        self.get_typed("/v1/connections", None).await
    }

    pub async fn close_connections(
        &self,
        ids: Option<&[String]>,
        all: bool,
    ) -> Result<Value, CoreError> {
        let body = if all {
            json!({ "all": true })
        } else {
            json!({ "ids": ids.unwrap_or(&[]) })
        };
        self.request_json(
            "DELETE",
            "/v1/connections",
            None,
            Some(body),
            DEFAULT_READ_TIMEOUT,
        )
        .await
    }

    // --- Settings ---

    pub async fn get_settings(&self) -> Result<Map<String, Value>, CoreError> {
        let resp: SettingsResponse = self.get_typed("/v1/settings", None).await?;
        Ok(resp.settings)
    }

    pub async fn put_settings(
        &self,
        patch: Map<String, Value>,
    ) -> Result<PutSettingsResponse, CoreError> {
        let val = self
            .request_json(
                "PUT",
                "/v1/settings",
                None,
                Some(json!({ "settings": patch })),
                DEFAULT_READ_TIMEOUT,
            )
            .await?;
        decode_value(val)
    }

    // --- Rule-sets & Geo Assets ---

    pub async fn update_rule_sets(&self, wait: bool, timeout: u64) -> Result<Value, CoreError> {
        let body = json!({ "wait": wait, "timeout": timeout });
        self.request_json(
            "POST",
            "/v1/rule-sets/update",
            None,
            Some(body),
            wait_read_timeout(wait, timeout),
        )
        .await
    }

    pub async fn get_geo_assets(&self) -> Result<Vec<GeoAssetFile>, CoreError> {
        let resp: GeoAssetsResponse = self.get_typed("/v1/geo-assets", None).await?;
        Ok(resp.files)
    }

    pub async fn update_geo_assets(
        &self,
        files: Option<&[String]>,
        only_missing: bool,
        wait: bool,
        timeout: u64,
    ) -> Result<Value, CoreError> {
        let mut obj = Map::new();
        if let Some(list) = files {
            obj.insert("files".to_string(), json!(list));
        }
        obj.insert("only_missing".to_string(), json!(only_missing));
        obj.insert("wait".to_string(), json!(wait));
        obj.insert("timeout".to_string(), json!(timeout));
        self.request_json(
            "POST",
            "/v1/geo-assets/update",
            None,
            Some(Value::Object(obj)),
            wait_read_timeout(wait, timeout),
        )
        .await
    }

    // --- Backups & Restores ---

    pub async fn create_backup(
        &self,
        parts: Option<&[String]>,
        wait: bool,
        timeout: u64,
    ) -> Result<BackupMeta, CoreError> {
        let mut obj = Map::new();
        if let Some(p) = parts {
            obj.insert("parts".to_string(), json!(p));
        }
        obj.insert("wait".to_string(), json!(wait));
        obj.insert("timeout".to_string(), json!(timeout));
        let val = self
            .request_json(
                "POST",
                "/v1/backups",
                None,
                Some(Value::Object(obj)),
                wait_read_timeout(wait, timeout),
            )
            .await?;
        decode_value(val)
    }

    pub async fn get_backup_chunk(
        &self,
        id: &str,
        offset: u64,
        length: u64,
    ) -> Result<BackupChunk, CoreError> {
        let mut query = BTreeMap::new();
        query.insert("offset".to_string(), offset.to_string());
        query.insert("length".to_string(), length.to_string());
        self.get_typed(&format!("/v1/backups/{id}"), Some(query))
            .await
    }

    pub async fn delete_backup(&self, id: &str) -> Result<Value, CoreError> {
        self.request_json(
            "DELETE",
            &format!("/v1/backups/{id}"),
            None,
            None,
            DEFAULT_READ_TIMEOUT,
        )
        .await
    }

    pub async fn init_restore(&self, size: u64, sha256: &str) -> Result<RestoreInit, CoreError> {
        let val = self
            .request_json(
                "POST",
                "/v1/restores",
                None,
                Some(json!({ "size": size, "sha256": sha256 })),
                DEFAULT_READ_TIMEOUT,
            )
            .await?;
        decode_value(val)
    }

    pub async fn upload_restore_chunk(
        &self,
        id: &str,
        offset: u64,
        data_b64: &str,
        wait: bool,
        timeout: u64,
    ) -> Result<RestoreStatus, CoreError> {
        let body = json!({
            "offset": offset,
            "data": data_b64,
            "wait": wait,
            "timeout": timeout,
        });
        let val = self
            .request_json(
                "PUT",
                &format!("/v1/restores/{id}"),
                None,
                Some(body),
                wait_read_timeout(wait, timeout),
            )
            .await?;
        decode_value(val)
    }

    pub async fn get_restore_status(&self, id: &str) -> Result<RestoreStatus, CoreError> {
        self.get_typed(&format!("/v1/restores/{id}"), None).await
    }

    pub async fn apply_restore(
        &self,
        id: &str,
        parts: Option<&[String]>,
        wait: bool,
        timeout: u64,
    ) -> Result<Value, CoreError> {
        let mut obj = Map::new();
        if let Some(p) = parts {
            obj.insert("parts".to_string(), json!(p));
        }
        obj.insert("wait".to_string(), json!(wait));
        obj.insert("timeout".to_string(), json!(timeout));
        self.request_json(
            "POST",
            &format!("/v1/restores/{id}/apply"),
            None,
            Some(Value::Object(obj)),
            wait_read_timeout(wait, timeout),
        )
        .await
    }

    pub async fn delete_restore(&self, id: &str) -> Result<Value, CoreError> {
        self.request_json(
            "DELETE",
            &format!("/v1/restores/{id}"),
            None,
            None,
            DEFAULT_READ_TIMEOUT,
        )
        .await
    }

    // --- Lifecycle ---

    pub async fn restart(&self) -> Result<Value, CoreError> {
        self.request_json("POST", "/v1/restart", None, None, DEFAULT_READ_TIMEOUT)
            .await
    }

    pub async fn shutdown(&self) -> Result<Value, CoreError> {
        self.request_json("POST", "/v1/shutdown", None, None, DEFAULT_READ_TIMEOUT)
            .await
    }
}
