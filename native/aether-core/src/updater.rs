use crate::sidecar::{shared_app_data_dir, SidecarManager};
use crate::sysproxy::SysProxyManager;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

pub const GITHUB_REPO: &str = "xrofceo/aether";
pub const GITHUB_REPO_URL: &str = "https://github.com/xrofceo/aether";

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub tag_name: Option<String>,
    pub release_url: String,
    pub release_notes: Option<String>,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub asset_size_bytes: Option<u64>,
    pub sha256: Option<String>,
    pub status_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub stage: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

/// Parses a semver-like tag (e.g. "v0.2.1", "0.2.1-beta.1") into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

fn asset_matches_edition(name_lower: &str, edition: &str) -> bool {
    match edition {
        "native" | "rust" => name_lower.contains("rust") || name_lower.contains("native"),
        "lite" => name_lower.contains("lite"),
        "web" => {
            name_lower.contains("web")
                || (!name_lower.contains("rust")
                    && !name_lower.contains("native")
                    && !name_lower.contains("lite"))
        }
        _ => true,
    }
}

fn select_installer_asset_for_edition<'a>(
    assets: &'a [GithubAsset],
    edition: &str,
) -> Option<&'a GithubAsset> {
    let ed = edition.trim().to_ascii_lowercase();
    if ed == "native" || ed == "rust" || ed == "lite" {
        if let Some(portable) = assets.iter().find(|a| {
            let n = a.name.to_ascii_lowercase();
            n.ends_with(".exe") && !n.contains("setup") && asset_matches_edition(&n, &ed)
        }) {
            return Some(portable);
        }
    }

    let pick = |filter_edition: bool| {
        assets
            .iter()
            .find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.ends_with(".exe")
                    && (!filter_edition || asset_matches_edition(&n, &ed))
                    && n.contains("setup")
                    && (n.contains("x64") || n.contains("amd64"))
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    let n = a.name.to_ascii_lowercase();
                    n.ends_with(".exe")
                        && (!filter_edition || asset_matches_edition(&n, &ed))
                        && n.contains("setup")
                })
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    let n = a.name.to_ascii_lowercase();
                    n.ends_with(".exe") && (!filter_edition || asset_matches_edition(&n, &ed))
                })
            })
    };

    pick(true).or_else(|| pick(false))
}

fn extract_sha256_digest(digest: &Option<String>) -> Option<String> {
    let raw = digest.as_deref()?.trim();
    let hex = raw
        .strip_prefix("sha256:")
        .or_else(|| raw.strip_prefix("SHA256:"))?;
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

fn build_http_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(format!("Aether-VPN/{CURRENT_VERSION} (+{GITHUB_REPO_URL})"))
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

/// Checks GitHub Releases for a newer version matching the requested edition
/// (`"web"`, `"native"`, or `"lite"`).
pub async fn fetch_latest_release(edition: &str) -> Result<UpdateInfo, String> {
    let client = build_http_client(15)?;
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");

    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Unable to reach GitHub: {e}"))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(UpdateInfo {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: None,
            update_available: false,
            tag_name: None,
            release_url: format!("{GITHUB_REPO_URL}/releases"),
            release_notes: None,
            asset_name: None,
            download_url: None,
            asset_size_bytes: None,
            sha256: None,
            status_message: Some("No releases published yet".to_string()),
        });
    }

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned HTTP {}", resp.status()));
    }

    let release: GithubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub release payload: {e}"))?;

    if release.draft || release.prerelease {
        return Ok(UpdateInfo {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: None,
            update_available: false,
            tag_name: None,
            release_url: format!("{GITHUB_REPO_URL}/releases"),
            release_notes: None,
            asset_name: None,
            download_url: None,
            asset_size_bytes: None,
            sha256: None,
            status_message: Some("Up to date".to_string()),
        });
    }

    let update_available = is_newer_version(CURRENT_VERSION, &release.tag_name);
    let latest_clean = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let asset = select_installer_asset_for_edition(&release.assets, edition);

    let status_message = if update_available {
        if asset.is_some() {
            Some(format!("Version {latest_clean} available"))
        } else {
            Some(format!(
                "Version {latest_clean} found (no Windows .exe asset)"
            ))
        }
    } else {
        Some("Up to date".to_string())
    };

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: Some(latest_clean),
        update_available,
        tag_name: Some(release.tag_name),
        release_url: release.html_url,
        release_notes: release.body.map(|b| {
            let trimmed = b.trim();
            if trimmed.len() > 600 {
                format!("{}...", &trimmed[..600])
            } else {
                trimmed.to_string()
            }
        }),
        asset_name: asset.map(|a| a.name.clone()),
        download_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size_bytes: asset.map(|a| a.size),
        sha256: asset.and_then(|a| extract_sha256_digest(&a.digest)),
        status_message,
    })
}

/// Downloads, optionally verifies SHA-256, shuts down the sidecar/proxy, and launches the installer.
pub async fn download_and_install_update<F>(
    edition: &str,
    sidecar: &SidecarManager,
    sysproxy: &SysProxyManager,
    on_progress: F,
) -> Result<(), String>
where
    F: Fn(UpdateProgress),
{
    let info = fetch_latest_release(edition).await?;
    if !info.update_available {
        return Err("No newer version is available.".to_string());
    }
    let download_url = info
        .download_url
        .ok_or_else(|| "Latest release does not contain a Windows .exe installer.".to_string())?;
    let asset_name = info
        .asset_name
        .unwrap_or_else(|| "Aether-setup.exe".to_string());

    let updates_dir = shared_app_data_dir()?.join("updates");
    tokio::fs::create_dir_all(&updates_dir)
        .await
        .map_err(|e| format!("Could not create updates directory: {e}"))?;

    let safe_name = Path::new(&asset_name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Invalid installer filename".to_string())?;
    let installer_path = updates_dir.join(safe_name);
    let partial_path = updates_dir.join(format!("{safe_name}.part"));

    on_progress(UpdateProgress {
        stage: "downloading".to_string(),
        downloaded_bytes: 0,
        total_bytes: info.asset_size_bytes.unwrap_or(0),
        percent: 0,
        message: format!("Downloading {safe_name}..."),
    });

    let client = build_http_client(300)?;
    let resp = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let total_bytes = resp
        .content_length()
        .or(info.asset_size_bytes)
        .unwrap_or(0);

    let mut file = tokio::fs::File::create(&partial_path)
        .await
        .map_err(|e| format!("Could not create temp installer file: {e}"))?;

    let mut stream = resp.bytes_stream();
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                let _ = tokio::fs::remove_file(&partial_path).await;
                let msg = format!("Download interrupted: {e}");
                on_progress(UpdateProgress {
                    stage: "error".to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent: 0,
                    message: msg.clone(),
                });
                return Err(msg);
            }
        };

        if let Err(e) = file.write_all(&chunk).await {
            let _ = tokio::fs::remove_file(&partial_path).await;
            return Err(format!("Failed writing installer: {e}"));
        }
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if last_emit.elapsed() >= Duration::from_millis(120) {
            let pct = if total_bytes > 0 {
                ((downloaded as f64 / total_bytes as f64) * 100.0).clamp(0.0, 99.0) as u8
            } else {
                0
            };
            on_progress(UpdateProgress {
                stage: "downloading".to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: pct,
                message: format!("Downloading {pct}%"),
            });
            last_emit = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed flushing installer file: {e}"))?;
    drop(file);

    if let Some(expected_hex) = info.sha256 {
        on_progress(UpdateProgress {
            stage: "verifying".to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            percent: 99,
            message: "Verifying SHA-256...".to_string(),
        });

        let actual_hex = format!("{:x}", hasher.finalize());
        if actual_hex != expected_hex {
            let _ = tokio::fs::remove_file(&partial_path).await;
            let msg = "SHA-256 verification failed. Update aborted.".to_string();
            on_progress(UpdateProgress {
                stage: "error".to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: 0,
                message: msg.clone(),
            });
            return Err(msg);
        }
    }

    let _ = tokio::fs::remove_file(&installer_path).await;
    tokio::fs::rename(&partial_path, &installer_path)
        .await
        .map_err(|e| format!("Failed finalizing installer file: {e}"))?;

    on_progress(UpdateProgress {
        stage: "installing".to_string(),
        downloaded_bytes: downloaded,
        total_bytes,
        percent: 100,
        message: "Installing update & restarting...".to_string(),
    });

    let _ = sysproxy.disable();
    sidecar.shutdown().await;

    #[cfg(windows)]
    {
        let strip_verbatim = |p: &Path| -> String {
            let s = p.to_string_lossy().replace('/', "\\");
            s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
        };
        let is_portable = !safe_name.to_ascii_lowercase().contains("setup");
        let current_exe = std::env::current_exe().ok();
        let script_path = updates_dir.join("apply-update.cmd");
        let downloaded_str = strip_verbatim(&installer_path);

        let script_body = if is_portable {
            if let Some(exe_path) = current_exe {
                let exe_str = strip_verbatim(&exe_path);
                let bak_str = format!("{exe_str}.old");
                format!(
                    "@echo off\r\nsetlocal\r\nset /a tries=0\r\n:wait\r\nset /a tries+=1\r\nif %tries% gtr 25 goto fail\r\ntimeout /t 1 /nobreak >nul\r\nmove /Y \"{exe_str}\" \"{bak_str}\" >nul 2>&1\r\nif errorlevel 1 goto wait\r\nmove /Y \"{downloaded_str}\" \"{exe_str}\" >nul 2>&1\r\nif errorlevel 1 (\r\n  move /Y \"{bak_str}\" \"{exe_str}\" >nul 2>&1\r\n  goto fail\r\n)\r\ndel /F /Q \"{bak_str}\" >nul 2>&1\r\nstart \"\" \"{exe_str}\"\r\ndel \"%~f0\" >nul 2>&1\r\nexit /b 0\r\n:fail\r\nstart \"\" \"{exe_str}\"\r\ndel \"%~f0\" >nul 2>&1\r\nexit /b 1\r\n"
                )
            } else {
                format!(
                    "@echo off\r\ntimeout /t 1 /nobreak >nul\r\nstart \"\" \"{downloaded_str}\"\r\ndel \"%~f0\" >nul 2>&1\r\n"
                )
            }
        } else {
            let relaunch_line = current_exe
                .map(|p| format!("start \"\" \"{}\"\r\n", strip_verbatim(&p)))
                .unwrap_or_default();
            format!(
                "@echo off\r\ntimeout /t 1 /nobreak >nul\r\nstart /wait \"\" \"{downloaded_str}\" /S\r\ntimeout /t 1 /nobreak >nul\r\n{relaunch_line}del \"%~f0\" >nul 2>&1\r\n"
            )
        };
        let _ = tokio::fs::write(&script_path, script_body).await;

        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd.exe")
            .args(["/C", &strip_verbatim(&script_path)])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch updater: {e}"))?;
    }

    #[cfg(not(windows))]
    {
        let _ = installer_path;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(name: &str) -> GithubAsset {
        GithubAsset {
            name: name.to_string(),
            browser_download_url: format!("https://example.com/{name}"),
            size: 100,
            digest: None,
        }
    }

    #[test]
    fn selects_right_asset_for_each_edition() {
        let assets = vec![
            mk("Aether_0.4.4_x64-setup.exe"),
            mk("aether-rust.exe"),
            mk("aether-lite.exe"),
            mk("AetherSetup.exe"),
            mk("Aether-android.apk"),
        ];
        assert_eq!(
            select_installer_asset_for_edition(&assets, "native").map(|a| a.name.as_str()),
            Some("aether-rust.exe")
        );
        assert_eq!(
            select_installer_asset_for_edition(&assets, "rust").map(|a| a.name.as_str()),
            Some("aether-rust.exe")
        );
        assert_eq!(
            select_installer_asset_for_edition(&assets, "lite").map(|a| a.name.as_str()),
            Some("aether-lite.exe")
        );
        assert_eq!(
            select_installer_asset_for_edition(&assets, "web").map(|a| a.name.as_str()),
            Some("Aether_0.4.4_x64-setup.exe")
        );
    }
}
