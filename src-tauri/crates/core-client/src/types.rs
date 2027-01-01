use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub state: String,
    pub profile: Option<Profile>,
    pub last_profile_id: i64,
    pub tun: bool,
    pub tun_conflict: Option<String>,
    pub system_proxy: bool,
    pub route: Option<RouteSummary>,
    pub kill_switch: String,
    pub kill_switch_error: Option<String>,
    pub core: bool,
    pub inbound: Option<InboundInfo>,
    pub version: String,
    pub capabilities: Capabilities,
    pub restart_needed: bool,
    pub degraded: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Capabilities {
    pub tun: Option<bool>,
    pub kill_switch: Option<bool>,
    pub headless: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct InboundInfo {
    pub enabled: bool,
    pub address: String,
    pub port: u16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteSummary {
    pub id: i64,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: i64,
    pub group: i64,
    pub name: String,
    #[serde(rename = "type")]
    pub profile_type: String,
    pub address: String,
    pub latency_ms: i64,
    pub latency_at: i64,
    pub download_bps: i64,
    pub upload_bps: i64,
    pub country: String,
    pub ip_out: String,
    pub service_checks: Value,
    pub traffic_up: i64,
    pub traffic_down: i64,
    pub running: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileConfig {
    pub id: i64,
    #[serde(rename = "type")]
    pub profile_type: String,
    pub name: String,
    pub outbound: Value,
    pub link: String,
    pub editable: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub subscription: bool,
    pub archived: bool,
    pub profile_count: u64,
    pub updated_at: i64,
    pub route_id: i64,
    pub import_route: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupsResponse {
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfilesResponse {
    pub profiles: Vec<Profile>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateResult {
    pub ok: bool,
    pub added: u64,
    pub updated: u64,
    pub removed: u64,
    pub kept: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupUpdateItem {
    pub id: i64,
    pub ok: bool,
    pub added: u64,
    pub updated: u64,
    pub removed: u64,
    pub kept: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupUpdateResponse {
    pub group: Option<Group>,
    pub update: Option<UpdateResult>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupsUpdateAllResponse {
    pub results: Vec<GroupUpdateItem>,
    pub queued: Vec<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportIssue {
    pub severity: String,
    pub field: String,
    pub message: String,
    pub count: u64,
    pub examples: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportResult {
    pub group: i64,
    pub imported: u64,
    pub profile_ids: Vec<i64>,
    pub failed: u64,
    pub warned: u64,
    pub issues: Vec<ImportIssue>,
    pub errors: Vec<String>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Route {
    pub id: i64,
    pub name: String,
    pub active: bool,
    pub in_use: bool,
    pub source_group_id: i64,
    pub kind: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RoutesResponse {
    pub routes: Vec<Route>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteRule {
    #[serde(rename = "type")]
    pub rule_type: String,
    pub name: String,
    pub disabled: bool,
    pub attributes: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteSimple {
    pub proxy: String,
    pub direct: String,
    pub block: String,
    pub warp_bypass: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteDetail {
    pub id: i64,
    pub name: String,
    pub active: bool,
    pub in_use: bool,
    pub source_group_id: i64,
    pub kind: String,
    pub default_outbound: i64,
    pub rules: Vec<RouteRule>,
    pub simple: RouteSimple,
    pub raw_route: String,
    pub prevent_modifications: bool,
    pub remote_url: String,
    pub auto_update: bool,
    pub remote_updated_at: i64,
    pub endpoints: Vec<i64>,
    pub inner_hop_endpoints: Vec<i64>,
    pub custom_dns: bool,
    pub dns: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteSchemaAttribute {
    pub name: String,
    pub kind: String,
    #[serde(rename = "match")]
    pub is_match: bool,
    pub values: Vec<String>,
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteSchemaOutbound {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteSchema {
    pub attributes: Vec<RouteSchemaAttribute>,
    pub rule_types: Vec<String>,
    pub outbounds: Vec<RouteSchemaOutbound>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WarpStatus {
    pub enabled: bool,
    pub mode: String,
    pub configured: bool,
    pub endpoint: String,
    pub addresses: Vec<String>,
    pub terms_accepted: bool,
    pub terms_url: String,
    pub registering: bool,
    pub restart_needed: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TestJob {
    pub id: i64,
    pub kind: String,
    pub state: String,
    pub profile_ids: Vec<i64>,
    pub started_at: i64,
    pub finished_at: i64,
    pub results: Option<Vec<Profile>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TestsResponse {
    pub jobs: Vec<TestJob>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrafficRate {
    pub up: u64,
    pub down: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveStats {
    pub proxy: TrafficRate,
    pub direct: TrafficRate,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrafficItem {
    pub id: Option<i64>,
    pub name: String,
    pub up: u64,
    pub down: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrafficReport {
    pub by: String,
    pub from: i64,
    pub to: i64,
    pub items: Vec<TrafficItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ActiveConnection {
    pub id: String,
    pub created_at: i64,
    pub closed_at: i64,
    pub network: String,
    pub protocol: String,
    pub source: String,
    pub source_name: String,
    pub destination: String,
    pub domain: String,
    pub process: String,
    pub process_path: String,
    pub outbound: String,
    pub outbound_tag: String,
    pub rule: String,
    pub rule_item: String,
    pub upload: u64,
    pub download: u64,
    pub upload_speed: u64,
    pub download_speed: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionsResponse {
    pub running: bool,
    pub updated_at: i64,
    pub connections: Vec<ActiveConnection>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GeoAssetFile {
    pub name: String,
    pub url: String,
    pub present: bool,
    pub size: u64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GeoAssetsResponse {
    pub files: Vec<GeoAssetFile>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleSetFailure {
    pub tag: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleSetsUpdateResponse {
    pub updated: u64,
    pub failures: Vec<RuleSetFailure>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GeoAssetUpdateItem {
    pub name: String,
    pub ok: bool,
    pub skipped: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GeoAssetsUpdateResponse {
    pub files: Vec<GeoAssetUpdateItem>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupMeta {
    pub id: i64,
    pub size: Option<u64>,
    pub sha256: Option<String>,
    pub parts: Vec<String>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupChunk {
    pub id: i64,
    pub size: u64,
    pub sha256: String,
    pub parts: Vec<String>,
    pub offset: u64,
    pub data: String,
    pub eof: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RestoreInit {
    pub id: i64,
    pub chunk_limit: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RestoreArchiveInfo {
    pub created_at: String,
    pub platform: String,
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RestoreStatus {
    pub id: i64,
    pub size: Option<u64>,
    pub received: Option<u64>,
    pub state: Option<String>,
    pub archive: Option<RestoreArchiveInfo>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LogLine {
    pub seq: u64,
    pub time: i64,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LogsResponse {
    pub instance: String,
    pub cursor: u64,
    pub more: bool,
    pub dropped: u64,
    pub lines: Vec<LogLine>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EventsResponse {
    pub instance: String,
    pub cursor: u64,
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsResponse {
    pub settings: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PutSettingsResponse {
    pub settings: Map<String, Value>,
    pub changed: Vec<String>,
    pub restart_needed: bool,
}
