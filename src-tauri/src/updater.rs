use crate::sidecar::SidecarManager;
use crate::sysproxy::SysProxyManager;
use crate::commands::RuntimeTracker;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::AsyncWriteExt;

pub const GITHUB_REPO: &str = "xrofceo/aether";
pub const GITHUB_REPO_URL: &str = "https://github.com/xrofceo/aether";
pub const EVENT_UPDATE_AVAILABLE: &str = "aether://update-available";
pub const EVENT_UPDATE_PROGRESS: &str = "aether://update-progress";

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
    pub stage: String, // "downloading" | "verifying" | "installing" | "error"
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

fn select_installer_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n.ends_with(".exe") && n.contains("setup") && (n.contains("x64") || n.contains("amd64"))
        })
        .or_else(|| {
            assets.iter().find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.ends_with(".exe") && n.contains("setup")
            })
        })
        .or_else(|| assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".exe")))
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

pub async fn fetch_latest_release() -> Result<UpdateInfo, String> {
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
    let asset = select_installer_asset(&release.assets);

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

fn emit_progress(app: &AppHandle, progress: UpdateProgress) {
    let _ = app.emit(EVENT_UPDATE_PROGRESS, &progress);
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateInfo, String> {
    fetch_latest_release().await
}

#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    sidecar: State<'_, SidecarManager>,
    sysproxy: State<'_, SysProxyManager>,
    tracker: State<'_, RuntimeTracker>,
) -> Result<(), String> {
    let info = fetch_latest_release().await?;
    if !info.update_available {
        return Err("No newer version is available.".to_string());
    }
    let download_url = info
        .download_url
        .ok_or_else(|| "Latest release does not contain a Windows .exe installer.".to_string())?;
    let asset_name = info
        .asset_name
        .unwrap_or_else(|| "Aether-setup.exe".to_string());

    let updates_dir: PathBuf = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("Could not resolve app local data dir: {e}"))?
        .join("updates");

    tokio::fs::create_dir_all(&updates_dir)
        .await
        .map_err(|e| format!("Could not create updates directory: {e}"))?;

    // Sanitize asset filename to prevent path traversal
    let safe_name = std::path::Path::new(&asset_name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Invalid installer filename".to_string())?;
    let installer_path = updates_dir.join(safe_name);
    let partial_path = updates_dir.join(format!("{safe_name}.part"));

    emit_progress(
        &app,
        UpdateProgress {
            stage: "downloading".to_string(),
            downloaded_bytes: 0,
            total_bytes: info.asset_size_bytes.unwrap_or(0),
            percent: 0,
            message: format!("Downloading {safe_name}..."),
        },
    );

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
                emit_progress(
                    &app,
                    UpdateProgress {
                        stage: "error".to_string(),
                        downloaded_bytes: downloaded,
                        total_bytes,
                        percent: 0,
                        message: msg.clone(),
                    },
                );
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
            emit_progress(
                &app,
                UpdateProgress {
                    stage: "downloading".to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent: pct,
                    message: format!("Downloading {pct}%"),
                },
            );
            last_emit = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed flushing installer file: {e}"))?;
    drop(file);

    // Optional SHA-256 verification from GitHub release asset digest
    if let Some(expected_hex) = info.sha256 {
        emit_progress(
            &app,
            UpdateProgress {
                stage: "verifying".to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: 99,
                message: "Verifying SHA-256...".to_string(),
            },
        );

        let actual = hasher.finalize();
        let actual_hex = format!("{actual:x}");
        if actual_hex != expected_hex {
            let _ = tokio::fs::remove_file(&partial_path).await;
            let msg = "SHA-256 verification failed. Update aborted.".to_string();
            emit_progress(
                &app,
                UpdateProgress {
                    stage: "error".to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent: 0,
                    message: msg.clone(),
                },
            );
            return Err(msg);
        }
    }

    let _ = tokio::fs::remove_file(&installer_path).await;
    tokio::fs::rename(&partial_path, &installer_path)
        .await
        .map_err(|e| format!("Failed finalizing installer file: {e}"))?;

    emit_progress(
        &app,
        UpdateProgress {
            stage: "installing".to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            percent: 100,
            message: "Installing update & restarting...".to_string(),
        },
    );

    // Gracefully clean up system proxy & Headless Throne sidecar before NSIS overwrites binaries.
    tracker.cancel_streams();
    let _ = sysproxy.disable();
    sidecar.shutdown().await;

    #[cfg(windows)]
    {
        let current_exe = std::env::current_exe().ok();
        let script_path = updates_dir.join("apply-update.cmd");
        let installer_str = installer_path.to_string_lossy().replace('/', "\\");
        let relaunch_line = current_exe
            .map(|p| {
                format!(
                    "start \"\" \"{}\"\r\n",
                    p.to_string_lossy().replace('/', "\\")
                )
            })
            .unwrap_or_default();

        let script_body = format!(
            "@echo off\r\ntimeout /t 1 /nobreak >nul\r\nstart /wait \"\" \"{installer_str}\" /S\r\ntimeout /t 1 /nobreak >nul\r\n{relaunch_line}del \"%~f0\" >nul 2>&1\r\n"
        );
        let _ = tokio::fs::write(&script_path, script_body).await;

        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd.exe")
            .args(["/C", &script_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;
    }

    #[cfg(not(windows))]
    {
        let _ = installer_path;
    }

    app.exit(0);
    Ok(())
}

/// Spawns a single non-blocking background update check 6 seconds after launch.
pub fn spawn_background_check(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(6)).await;
        if let Ok(info) = fetch_latest_release().await {
            if info.update_available {
                let _ = app.emit(EVENT_UPDATE_AVAILABLE, &info);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison() {
        assert_eq!(parse_semver("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("V2.4.1-beta.1"), Some((2, 4, 1)));
        assert_eq!(parse_semver("invalid"), None);

        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("0.9.9", "1.0.0"));
        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
    }

    #[test]
    fn picks_nsis_x64_setup_asset_first() {
        let assets = vec![
            GithubAsset {
                name: "Aether_0.2.0_portable.exe".to_string(),
                browser_download_url: "https://example.com/portable.exe".to_string(),
                size: 100,
                digest: None,
            },
            GithubAsset {
                name: "Aether_0.2.0_x64-setup.exe".to_string(),
                browser_download_url: "https://example.com/setup.exe".to_string(),
                size: 200,
                digest: Some(
                    "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                        .to_string(),
                ),
            },
        ];
        let picked = select_installer_asset(&assets).unwrap();
        assert_eq!(picked.name, "Aether_0.2.0_x64-setup.exe");
        assert_eq!(
            extract_sha256_digest(&picked.digest).as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
    }
}
