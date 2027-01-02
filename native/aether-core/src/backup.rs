//! Full `.aether` backup serialization, parsing, and validation helpers.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BACKUP_FORMAT_VERSION: u32 = 1;

fn default_outbound() -> i64 {
    -1
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BackupRoute {
    pub name: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default = "default_outbound")]
    pub default_outbound: i64,
    #[serde(default)]
    pub direct: String,
    #[serde(default)]
    pub proxy: String,
    #[serde(default)]
    pub block: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BackupGroup {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub is_subscription: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AetherBackup {
    pub version: u32,
    pub created_at_unix: u64,
    #[serde(default)]
    pub theme_json: Option<Value>,
    #[serde(default)]
    pub hud_json: Option<Value>,
    #[serde(default)]
    pub smart_profiles_json: Option<Value>,
    #[serde(default)]
    pub favorites: Vec<i64>,
    #[serde(default)]
    pub routes: Vec<BackupRoute>,
    #[serde(default)]
    pub groups: Vec<BackupGroup>,
}

/// Serializes an `AetherBackup` into pretty JSON for saving as a `.aether` file.
pub fn serialize_backup(backup: &AetherBackup) -> Result<String, String> {
    if backup.version == 0 {
        return Err("Backup version must be >= 1".to_string());
    }
    serde_json::to_string_pretty(backup).map_err(|e| format!("Failed to serialize backup: {e}"))
}

/// Parses and validates a `.aether` JSON backup document.
pub fn parse_backup(raw: &str) -> Result<AetherBackup, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Backup file is empty".to_string());
    }
    let backup: AetherBackup =
        serde_json::from_str(trimmed).map_err(|e| format!("Invalid backup format: {e}"))?;
    if backup.version == 0 {
        return Err("Invalid backup version 0".to_string());
    }
    if backup.version > BACKUP_FORMAT_VERSION {
        return Err(format!(
            "Unsupported backup version {} (max supported: {BACKUP_FORMAT_VERSION})",
            backup.version
        ));
    }
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn roundtrips_full_backup() {
        let original = AetherBackup {
            version: BACKUP_FORMAT_VERSION,
            created_at_unix: 1_760_000_000,
            theme_json: Some(json!({ "accent": "#7dd3fc" })),
            hud_json: Some(json!({ "enabled": true, "opacity": 0.9 })),
            smart_profiles_json: Some(json!([{ "process": "cs2.exe", "action": "disconnect" }])),
            favorites: vec![1, 4, 9],
            routes: vec![BackupRoute {
                name: "Default".to_string(),
                active: true,
                default_outbound: -1,
                direct: "suffix:ru\n".to_string(),
                proxy: "ruleset:geosite-ru-blocked\n".to_string(),
                block: "processName:telemetry.exe\n".to_string(),
            }],
            groups: vec![
                BackupGroup {
                    name: "Main".to_string(),
                    url: Some("https://example.com/sub".to_string()),
                    is_subscription: true,
                },
                BackupGroup {
                    name: "Manual".to_string(),
                    url: None,
                    is_subscription: false,
                },
            ],
        };

        let json_text = serialize_backup(&original).expect("serialize should succeed");
        let parsed = parse_backup(&json_text).expect("parse should succeed");
        assert_eq!(parsed, original);
    }

    #[test]
    fn fills_defaults_for_minimal_backup() {
        let minimal = r#"{"version": 1, "created_at_unix": 42}"#;
        let parsed = parse_backup(minimal).expect("minimal backup should parse");
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.created_at_unix, 42);
        assert!(parsed.favorites.is_empty());
        assert!(parsed.routes.is_empty());
        assert!(parsed.groups.is_empty());
        assert!(parsed.theme_json.is_none());
    }

    #[test]
    fn route_default_outbound_defaults_to_minus_one() {
        let raw = r#"{
            "version": 1,
            "created_at_unix": 1,
            "routes": [{ "name": "Gaming" }]
        }"#;
        let parsed = parse_backup(raw).expect("should parse route with defaults");
        assert_eq!(parsed.routes.len(), 1);
        assert_eq!(parsed.routes[0].default_outbound, -1);
        assert!(!parsed.routes[0].active);
    }

    #[test]
    fn rejects_empty_invalid_and_unsupported_versions() {
        assert!(parse_backup("   ").is_err());
        assert!(parse_backup("{not json").is_err());
        assert!(parse_backup(r#"{"version": 0, "created_at_unix": 1}"#).is_err());
        assert!(parse_backup(r#"{"version": 999, "created_at_unix": 1}"#).is_err());
        assert!(serialize_backup(&AetherBackup::default()).is_err());
    }
}
