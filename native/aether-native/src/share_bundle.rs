use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SHARE_BUNDLE_PREFIX: &str = "aether-share://v1.";

const BASE64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareBundleSimple {
    pub proxy: String,
    pub direct: String,
    pub block: String,
    #[serde(rename = "warpBypass")]
    pub warp_bypass: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareBundle {
    pub v: u8,
    pub name: String,
    #[serde(rename = "nodeUri", skip_serializing_if = "Option::is_none")]
    pub node_uri: Option<String>,
    #[serde(rename = "subUrl", skip_serializing_if = "Option::is_none")]
    pub sub_url: Option<String>,
    #[serde(rename = "routeName", skip_serializing_if = "Option::is_none")]
    pub route_name: Option<String>,
    #[serde(rename = "defaultOutbound", skip_serializing_if = "Option::is_none")]
    pub default_outbound: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simple: Option<ShareBundleSimple>,
}

fn base64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64URL_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(BASE64URL_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64URL_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(BASE64URL_ALPHABET[(triple & 0x3F) as usize] as char);
        }
    }
    out
}

fn base64url_decode_char(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a' + 26) as u32),
        b'0'..=b'9' => Some((b - b'0' + 52) as u32),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.is_empty() || bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    for chunk in bytes.chunks(4) {
        let v0 = base64url_decode_char(chunk[0])?;
        let v1 = base64url_decode_char(chunk[1])?;
        let v2 = if chunk.len() > 2 { base64url_decode_char(chunk[2])? } else { 0 };
        let v3 = if chunk.len() > 3 { base64url_decode_char(chunk[3])? } else { 0 };
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((triple >> 16) & 0xFF) as u8);
        if chunk.len() > 2 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if chunk.len() > 3 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Some(out)
}

fn is_share_bundle_uri(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.len() > SHARE_BUNDLE_PREFIX.len()
        && trimmed
            .get(..SHARE_BUNDLE_PREFIX.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(SHARE_BUNDLE_PREFIX))
}

fn parse_simple(raw: Option<&Value>) -> Option<ShareBundleSimple> {
    let obj = raw?.as_object()?;
    Some(ShareBundleSimple {
        proxy: obj.get("proxy")?.as_str()?.to_string(),
        direct: obj.get("direct")?.as_str()?.to_string(),
        block: obj.get("block")?.as_str()?.to_string(),
        warp_bypass: obj.get("warpBypass")?.as_str()?.to_string(),
    })
}

/// Encodes a `ShareBundle` into an `aether-share://v1.<base64url>` URI.
pub fn encode_share_bundle(bundle: &ShareBundle) -> Result<String, String> {
    if bundle.name.trim().is_empty() {
        return Err("Share bundle name cannot be empty".to_string());
    }

    let payload = ShareBundle {
        v: 1,
        name: bundle.name.clone(),
        node_uri: bundle.node_uri.clone(),
        sub_url: bundle.sub_url.clone(),
        route_name: bundle.route_name.clone(),
        default_outbound: bundle.default_outbound,
        simple: bundle.simple.clone(),
    };

    let json = serde_json::to_vec(&payload)
        .map_err(|err| format!("Failed to serialize share bundle: {err}"))?;
    Ok(format!("{SHARE_BUNDLE_PREFIX}{}", base64url_encode(&json)))
}

/// Decodes an `aether-share://v1.<base64url>` URI into a `ShareBundle`.
pub fn decode_share_bundle(raw: &str) -> Option<ShareBundle> {
    if !is_share_bundle_uri(raw) {
        return None;
    }

    let encoded = &raw.trim()[SHARE_BUNDLE_PREFIX.len()..];
    let bytes = base64url_decode(encoded)?;
    let json = String::from_utf8(bytes).ok()?;
    let value: Value = serde_json::from_str(&json).ok()?;
    let obj = value.as_object()?;

    if obj.get("v").and_then(Value::as_u64) != Some(1) {
        return None;
    }

    let name = obj.get("name").and_then(Value::as_str)?;
    if name.trim().is_empty() {
        return None;
    }

    let default_outbound = obj.get("defaultOutbound").and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_f64().filter(|n| n.is_finite()).map(|n| n as i64))
    });

    Some(ShareBundle {
        v: 1,
        name: name.to_string(),
        node_uri: obj.get("nodeUri").and_then(Value::as_str).map(str::to_string),
        sub_url: obj.get("subUrl").and_then(Value::as_str).map(str::to_string),
        route_name: obj
            .get("routeName")
            .and_then(Value::as_str)
            .map(str::to_string),
        default_outbound,
        simple: parse_simple(obj.get("simple")),
    })
}

/// Classifies clipboard or pasted text as a supported Aether import link.
pub fn is_supported_import_link(text: &str) -> Option<&'static str> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("aether-share://") {
        return Some("bundle");
    }

    const PROFILE_PREFIXES: &[&str] = &[
        "vless://",
        "vmess://",
        "trojan://",
        "ss://",
        "hy2://",
        "hysteria2://",
        "tuic://",
        "wg://",
    ];
    if PROFILE_PREFIXES.iter().any(|p| lower.starts_with(p)) {
        return Some("profile");
    }

    if lower.starts_with("sub://") {
        return Some("subscription");
    }

    if lower.starts_with("https://") {
        const SUB_KEYWORDS: &[&str] = &["sub", "subscribe", "clash", "xray", "sing", "token"];
        if SUB_KEYWORDS.iter().any(|kw| lower.contains(kw)) {
            return Some("subscription");
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_full_bundle_with_cyrillic_rf_domains() {
        let bundle = ShareBundle {
            v: 1,
            name: "Москва • Дом".to_string(),
            node_uri: Some("vless://uuid@example.com:443?security=reality#Мск".to_string()),
            sub_url: Some("https://sub.aether.example/api/v1/subscribe?token=abc".to_string()),
            route_name: Some("Умный маршрут".to_string()),
            default_outbound: Some(2),
            simple: Some(ShareBundleSimple {
                proxy: "discord.com\nyoutube.com".to_string(),
                direct: "госуслуги.рф\nпочта.рф\nяндекс.рф".to_string(),
                block: "ads.example.рф".to_string(),
                warp_bypass: "банк.рф".to_string(),
            }),
        };

        let uri = encode_share_bundle(&bundle).expect("encoding should succeed");
        let payload = uri.strip_prefix(SHARE_BUNDLE_PREFIX).expect("prefix must exist");
        assert!(!payload.contains('='));
        assert!(!payload.contains('+'));
        assert!(!payload.contains('/'));

        let decoded = decode_share_bundle(&uri).expect("decoding should succeed");
        assert_eq!(decoded, bundle);
    }

    #[test]
    fn rejects_invalid_bundles_and_tolerates_malformed_simple() {
        assert_eq!(decode_share_bundle(""), None);
        assert_eq!(decode_share_bundle("aether-share://v1."), None);
        assert_eq!(decode_share_bundle("aether-share://v1.a"), None);
        assert_eq!(decode_share_bundle("aether-share://v1.!!!"), None);
        assert_eq!(decode_share_bundle("vless://abc"), None);

        let wrong_version = format!(
            "{SHARE_BUNDLE_PREFIX}{}",
            base64url_encode(br#"{"v":2,"name":"Test"}"#)
        );
        assert_eq!(decode_share_bundle(&wrong_version), None);

        let bad_simple = format!(
            "{SHARE_BUNDLE_PREFIX}{}",
            base64url_encode(br#"{"v":1,"name":"Fallback","simple":{"proxy":"a"}}"#)
        );
        let decoded = decode_share_bundle(&bad_simple).expect("malformed simple should be ignored");
        assert_eq!(decoded.name, "Fallback");
        assert_eq!(decoded.simple, None);
    }

    #[test]
    fn roundtrips_minimal_bundle_and_case_insensitive_prefix() {
        let minimal = ShareBundle {
            v: 1,
            name: "Minimal".to_string(),
            node_uri: None,
            sub_url: None,
            route_name: None,
            default_outbound: None,
            simple: None,
        };
        let uri = encode_share_bundle(&minimal).expect("encode minimal");
        let upper_prefix = uri.replacen(SHARE_BUNDLE_PREFIX, "AETHER-SHARE://V1.", 1);
        assert_eq!(decode_share_bundle(&upper_prefix), Some(minimal));
    }

    #[test]
    fn classifies_supported_import_links() {
        assert_eq!(is_supported_import_link("aether-share://v1.abc"), Some("bundle"));
        assert_eq!(is_supported_import_link("  AETHER-SHARE://v1.abc "), Some("bundle"));
        assert_eq!(is_supported_import_link("vless://id@host:443"), Some("profile"));
        assert_eq!(is_supported_import_link("vmess://eyJ2IjoiMiJ9"), Some("profile"));
        assert_eq!(is_supported_import_link("trojan://pw@host:443"), Some("profile"));
        assert_eq!(is_supported_import_link("ss://abc@host:8388"), Some("profile"));
        assert_eq!(is_supported_import_link("hy2://pw@host:443"), Some("profile"));
        assert_eq!(is_supported_import_link("hysteria2://pw@host:443"), Some("profile"));
        assert_eq!(is_supported_import_link("tuic://id:pw@host:443"), Some("profile"));
        assert_eq!(is_supported_import_link("wg://host:51820"), Some("profile"));
        assert_eq!(is_supported_import_link("sub://aHR0cHM6Ly9leGFtcGxlLmNvbQ"), Some("subscription"));
        assert_eq!(
            is_supported_import_link("https://example.com/api/subscribe?id=1"),
            Some("subscription")
        );
        assert_eq!(
            is_supported_import_link("https://example.com/profile?token=xyz"),
            Some("subscription")
        );
        assert_eq!(is_supported_import_link("https://example.com/clash.yaml"), Some("subscription"));
        assert_eq!(is_supported_import_link("https://example.com/"), None);
        assert_eq!(is_supported_import_link("hello world"), None);
    }
}
