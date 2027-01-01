use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_INSTALL_PROGRESS: u32 = WM_APP + 1;
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const GITHUB_RELEASE_API: &str = "https://api.github.com/repos/xrofceo/aether/releases/latest";
const THRONE_ZIP_URL: &str =
    "https://github.com/throneproj/Throne/releases/download/1.5.0/Throne-1.5.0-windows64.zip";
const UNINSTALL_REG_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Aether";
const RUN_REG_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const USER_AGENT: &str = "Aether-Installer/0.3.0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    Web,
    Native,
    Lite,
}

impl Edition {
    pub const ALL: [Edition; 3] = [Edition::Web, Edition::Native, Edition::Lite];

    pub fn id(self) -> &'static str {
        match self {
            Edition::Web => "web",
            Edition::Native => "native",
            Edition::Lite => "lite",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Edition::Web => "Aether Web",
            Edition::Native => "Aether Native",
            Edition::Lite => "Aether Lite",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Edition::Web => "Tauri v2 · WebGL2",
            Edition::Native => "Pure Rust · wgpu",
            Edition::Lite => "Pure Win32 · GDI",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Edition::Web => "Full studio shaders, Mica/Acrylic, QR, charts, themes.",
            Edition::Native => "All glass visuals in WGSL. Zero WebView2, silky 120 FPS.",
            Edition::Lite => "Instant start, 0% GPU, built for battery & low-end PCs.",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Edition::Web => "~180 MB RAM · Full UX",
            Edition::Native => "~30 MB RAM · 0 WebView",
            Edition::Lite => "~10 MB RAM · 0% GPU",
        }
    }

    pub fn exe_name(self) -> &'static str {
        match self {
            Edition::Web => "Aether.exe",
            Edition::Native => "aether-native.exe",
            Edition::Lite => "aether-lite.exe",
        }
    }

    pub fn needs_throne_binaries(self) -> bool {
        !matches!(self, Edition::Web)
    }

    pub fn from_arg(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "web" => Some(Edition::Web),
            "native" => Some(Edition::Native),
            "lite" => Some(Edition::Lite),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallScope {
    PerUser,
    Machine,
}

impl InstallScope {
    pub fn label(self) -> &'static str {
        match self {
            InstallScope::PerUser => "Per-User",
            InstallScope::Machine => "Program Files",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            InstallScope::PerUser => "user",
            InstallScope::Machine => "machine",
        }
    }

    pub fn from_arg(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "user" | "per-user" | "peruser" => Some(InstallScope::PerUser),
            "machine" | "system" | "all" | "programfiles" => Some(InstallScope::Machine),
            _ => None,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            InstallScope::PerUser => InstallScope::Machine,
            InstallScope::Machine => InstallScope::PerUser,
        }
    }
}

#[derive(Clone, Debug)]
pub struct InstallOptions {
    pub edition: Edition,
    pub install_dir: PathBuf,
    pub desktop_shortcut: bool,
    pub autostart: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallPhase {
    Idle,
    Checking,
    Downloading,
    Verifying,
    Extracting,
    InstallingRuntime,
    CreatingShortcuts,
    Registering,
    Removing,
    Done,
    Error,
}

impl InstallPhase {
    pub fn label(self) -> &'static str {
        match self {
            InstallPhase::Idle => "Ready",
            InstallPhase::Checking => "Preparing...",
            InstallPhase::Downloading => "Downloading...",
            InstallPhase::Verifying => "Verifying integrity...",
            InstallPhase::Extracting => "Extracting...",
            InstallPhase::InstallingRuntime => "Installing Throne runtime...",
            InstallPhase::CreatingShortcuts => "Creating shortcuts...",
            InstallPhase::Registering => "Finalizing...",
            InstallPhase::Removing => "Uninstalling...",
            InstallPhase::Done => "Done!",
            InstallPhase::Error => "Something went wrong",
        }
    }
}

#[derive(Clone, Debug)]
pub struct InstallProgress {
    pub phase: InstallPhase,
    pub percent: f32,
    pub status: String,
    pub detail: String,
    pub error: Option<String>,
    pub installed_exe: Option<PathBuf>,
    pub self_delete_dir: Option<PathBuf>,
    pub finished: bool,
}

impl Default for InstallProgress {
    fn default() -> Self {
        Self {
            phase: InstallPhase::Idle,
            percent: 0.0,
            status: String::new(),
            detail: String::new(),
            error: None,
            installed_exe: None,
            self_delete_dir: None,
            finished: false,
        }
    }
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn default_install_dir(scope: InstallScope) -> PathBuf {
    match scope {
        InstallScope::PerUser => {
            if let Some(base) = std::env::var_os("LOCALAPPDATA") {
                PathBuf::from(base).join("Aether")
            } else {
                PathBuf::from(r"C:\Users\Default\AppData\Local\Aether")
            }
        }
        InstallScope::Machine => {
            if let Some(pf) = std::env::var_os("ProgramFiles") {
                PathBuf::from(pf).join("Aether")
            } else {
                PathBuf::from(r"C:\Program Files\Aether")
            }
        }
    }
}

pub fn can_write_dir(dir: &Path) -> bool {
    let probe_parent = if dir.exists() {
        Some(dir.to_path_buf())
    } else {
        dir.ancestors().skip(1).find(|p| p.exists()).map(Path::to_path_buf)
    };
    let Some(parent) = probe_parent else {
        return false;
    };
    let probe = parent.join(format!(".aether_write_probe_{}", std::process::id()));
    match fs::File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

fn candidate_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(ed) = exe_dir() {
        dirs.push(ed.clone());
        dirs.push(ed.join("release"));
        if let Some(p1) = ed.parent() {
            dirs.push(p1.to_path_buf());
            dirs.push(p1.join("release"));
            if let Some(p2) = p1.parent() {
                dirs.push(p2.join("target").join("release"));
                dirs.push(p2.join("src-tauri").join("target").join("release"));
                dirs.push(
                    p2.join("src-tauri")
                        .join("target")
                        .join("release")
                        .join("bundle")
                        .join("nsis"),
                );
                if let Some(p3) = p2.parent() {
                    dirs.push(p3.join("src-tauri").join("target").join("release"));
                    dirs.push(
                        p3.join("src-tauri")
                            .join("target")
                            .join("release")
                            .join("bundle")
                            .join("nsis"),
                    );
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.clone());
        dirs.push(cwd.join("target").join("release"));
        dirs.push(cwd.join("native").join("target").join("release"));
        dirs.push(cwd.join("src-tauri").join("target").join("release"));
        dirs.push(
            cwd.join("src-tauri")
                .join("target")
                .join("release")
                .join("bundle")
                .join("nsis"),
        );
        if let Some(p) = cwd.parent() {
            dirs.push(p.join("src-tauri").join("target").join("release"));
            dirs.push(
                p.join("src-tauri")
                    .join("target")
                    .join("release")
                    .join("bundle")
                    .join("nsis"),
            );
        }
    }
    dirs
}

pub fn detect_local_edition(edition: Edition) -> Option<PathBuf> {
    let dirs = candidate_search_dirs();
    match edition {
        Edition::Native | Edition::Lite => {
            let target = edition.exe_name();
            for dir in dirs {
                let p = dir.join(target);
                if p.is_file() {
                    return Some(p);
                }
            }
            None
        }
        Edition::Web => {
            for dir in dirs {
                if let Ok(entries) = fs::read_dir(&dir) {
                    let mut best: Option<PathBuf> = None;
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if !path.is_file() {
                            continue;
                        }
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            let low = name.to_ascii_lowercase();
                            if low.starts_with("aether_")
                                && low.ends_with(".exe")
                                && low.contains("setup")
                            {
                                if low.contains("x64") {
                                    return Some(path);
                                }
                                best = Some(path);
                            }
                        }
                    }
                    if best.is_some() {
                        return best;
                    }
                }
            }
            None
        }
    }
}

pub fn detect_local_binaries_dir() -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(ed) = exe_dir() {
        dirs.push(ed.join("binaries"));
        if let Some(p1) = ed.parent() {
            dirs.push(p1.join("binaries"));
            if let Some(p2) = p1.parent() {
                dirs.push(p2.join("src-tauri").join("binaries"));
                if let Some(p3) = p2.parent() {
                    dirs.push(p3.join("src-tauri").join("binaries"));
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("binaries"));
        dirs.push(cwd.join("src-tauri").join("binaries"));
        if let Some(p) = cwd.parent() {
            dirs.push(p.join("src-tauri").join("binaries"));
        }
    }
    for dir in dirs {
        if dir.is_dir() && dir.join("ThroneCore.exe").is_file() {
            return Some(dir);
        }
    }
    None
}

pub fn detect_installed_location() -> Option<PathBuf> {
    // 1. If we're running from inside an install directory itself.
    if let Some(ed) = exe_dir() {
        if ed.join("aether-native.exe").is_file()
            || ed.join("aether-lite.exe").is_file()
            || ed.join("Aether.exe").is_file()
            || ed.join("uninstall.exe").is_file()
        {
            return Some(ed);
        }
    }
    // 2. Registry Uninstall key.
    if let Some(loc) = read_reg_sz(HKCU, UNINSTALL_REG_SUBKEY, "InstallLocation") {
        let p = PathBuf::from(loc);
        if p.exists() {
            return Some(p);
        }
    }
    // 3. Standard paths.
    let candidates = [
        default_install_dir(InstallScope::PerUser),
        std::env::var_os("LOCALAPPDATA")
            .map(|b| PathBuf::from(b).join("Programs").join("Aether"))
            .unwrap_or_default(),
        default_install_dir(InstallScope::Machine),
    ];
    for c in candidates {
        if !c.as_os_str().is_empty() && c.is_dir() {
            if c.join("aether-native.exe").is_file()
                || c.join("aether-lite.exe").is_file()
                || c.join("Aether.exe").is_file()
                || c.join("uninstall.exe").is_file()
            {
                return Some(c);
            }
        }
    }
    None
}

const HKCU: HKEY = HKEY_CURRENT_USER;

fn notify(hwnd_raw: usize) {
    if hwnd_raw != 0 {
        unsafe {
            PostMessageW(hwnd_raw as HWND, WM_INSTALL_PROGRESS, 0, 0);
        }
    }
}

fn update_progress(
    progress: &Arc<Mutex<InstallProgress>>,
    hwnd_raw: usize,
    phase: InstallPhase,
    percent: f32,
    status: impl Into<String>,
    detail: impl Into<String>,
) {
    if let Ok(mut p) = progress.lock() {
        p.phase = phase;
        p.percent = percent.clamp(0.0, 1.0);
        p.status = status.into();
        p.detail = detail.into();
    }
    notify(hwnd_raw);
}

fn fail_progress(progress: &Arc<Mutex<InstallProgress>>, hwnd_raw: usize, msg: String) {
    if let Ok(mut p) = progress.lock() {
        p.phase = InstallPhase::Error;
        p.status = "Installation failed".to_string();
        p.detail = msg.clone();
        p.error = Some(msg);
        p.finished = true;
    }
    notify(hwnd_raw);
}

pub fn spawn_install(
    opts: InstallOptions,
    progress: Arc<Mutex<InstallProgress>>,
    hwnd: HWND,
) {
    let hwnd_raw = hwnd as usize;
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                fail_progress(&progress, hwnd_raw, format!("Async runtime error: {e}"));
                return;
            }
        };
        if let Err(e) = rt.block_on(run_install(opts, Arc::clone(&progress), hwnd_raw)) {
            fail_progress(&progress, hwnd_raw, e);
        }
    });
}

pub fn spawn_uninstall(
    target_dir: PathBuf,
    progress: Arc<Mutex<InstallProgress>>,
    hwnd: HWND,
) {
    let hwnd_raw = hwnd as usize;
    std::thread::spawn(move || {
        if let Err(e) = run_uninstall(target_dir, Arc::clone(&progress), hwnd_raw) {
            if let Ok(mut p) = progress.lock() {
                p.phase = InstallPhase::Error;
                p.status = "Uninstall failed".to_string();
                p.detail = e.clone();
                p.error = Some(e);
                p.finished = true;
            }
            notify(hwnd_raw);
        }
    });
}

fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn build_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

async fn fetch_latest_release(client: &reqwest::Client) -> Result<GithubRelease, String> {
    let resp = client
        .get(GITHUB_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Could not reach GitHub Releases: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!(
            "GitHub Releases returned HTTP {status}. Place the build files next to AetherSetup.exe for offline install."
        ));
    }
    resp.json::<GithubRelease>()
        .await
        .map_err(|e| format!("Invalid GitHub release metadata: {e}"))
}

async fn download_with_progress(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_size: Option<u64>,
    expected_sha256: Option<&str>,
    progress: &Arc<Mutex<InstallProgress>>,
    hwnd_raw: usize,
    phase: InstallPhase,
    label: &str,
    pct_start: f32,
    pct_end: f32,
) -> Result<(), String> {
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!("Download failed with HTTP {status} ({url})"));
    }

    let total = resp
        .content_length()
        .or(expected_size)
        .unwrap_or(0);
    let mut part_path = dest.to_path_buf();
    let new_ext = match dest.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{ext}.part"),
        None => "part".to_string(),
    };
    part_path.set_extension(new_ext);

    let mut file =
        fs::File::create(&part_path).map_err(|e| format!("Cannot create temp file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_notify = Instant::now();

    update_progress(
        progress,
        hwnd_raw,
        phase,
        pct_start,
        label,
        if total > 0 {
            format!("0.0 MB / {}", format_mb(total))
        } else {
            "Starting download...".to_string()
        },
    );

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| {
            let _ = fs::remove_file(&part_path);
            format!("Network error while downloading: {e}")
        })?;
        file.write_all(&bytes).map_err(|e| {
            let _ = fs::remove_file(&part_path);
            format!("Disk write error: {e}")
        })?;
        hasher.update(&bytes);
        downloaded += bytes.len() as u64;

        if last_notify.elapsed() >= Duration::from_millis(60) {
            let frac = if total > 0 {
                (downloaded as f32 / total as f32).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let pct = pct_start + (pct_end - pct_start) * frac;
            let detail = if total > 0 {
                format!(
                    "{} / {}  ({:.0}%)",
                    format_mb(downloaded),
                    format_mb(total),
                    frac * 100.0
                )
            } else {
                format!("{} downloaded", format_mb(downloaded))
            };
            update_progress(progress, hwnd_raw, phase, pct, label, detail);
            last_notify = Instant::now();
        }
    }

    file.flush()
        .map_err(|e| format!("Failed flushing downloaded file: {e}"))?;
    drop(file);

    if let Some(expected) = expected_sha256 {
        let expected_hex = expected
            .strip_prefix("sha256:")
            .unwrap_or(expected)
            .trim()
            .to_ascii_lowercase();
        if !expected_hex.is_empty() {
            update_progress(
                progress,
                hwnd_raw,
                InstallPhase::Verifying,
                pct_end,
                "Verifying SHA-256...",
                dest.file_name().unwrap_or_default().to_string_lossy().to_string(),
            );
            let actual_hex = format!("{:x}", hasher.finalize());
            if actual_hex != expected_hex {
                let _ = fs::remove_file(&part_path);
                return Err("Downloaded file failed SHA-256 verification.".to_string());
            }
        }
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part_path, dest).map_err(|e| format!("Failed finalizing file: {e}"))?;
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst)
        .map_err(|e| format!("Failed creating {}: {e}", dst.display()))?;
    for entry in
        fs::read_dir(src).map_err(|e| format!("Failed reading {}: {e}", src.display()))?
    {
        let entry = entry.map_err(|e| format!("Directory entry error: {e}"))?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path).map_err(|e| {
                format!(
                    "Failed copying {} to {}: {e}",
                    src_path.display(),
                    dst_path.display()
                )
            })?;
        }
    }
    Ok(())
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn run_powershell(script: &str) -> Result<(), String> {
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed launching PowerShell: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = stderr.trim();
        return Err(if msg.is_empty() {
            format!("PowerShell exited with {}", output.status)
        } else {
            format!("PowerShell error: {msg}")
        });
    }
    Ok(())
}

async fn ensure_throne_binaries(
    client: &reqwest::Client,
    install_dir: &Path,
    progress: &Arc<Mutex<InstallProgress>>,
    hwnd_raw: usize,
) -> Result<(), String> {
    let dest_bin = install_dir.join("binaries");
    if dest_bin.join("ThroneCore.exe").is_file() && dest_bin.join("wintun.dll").is_file() {
        return Ok(());
    }

    if let Some(local_bin) = detect_local_binaries_dir() {
        update_progress(
            progress,
            hwnd_raw,
            InstallPhase::InstallingRuntime,
            0.62,
            "Copying local Throne runtime...",
            local_bin.display().to_string(),
        );
        copy_dir_recursive(&local_bin, &dest_bin)?;
        return Ok(());
    }

    // Download official Throne release zip.
    let temp_zip = std::env::temp_dir().join("Aether_Throne_1.5.0.zip");
    let temp_extract = std::env::temp_dir().join("Aether_Throne_Extract");
    let _ = fs::remove_dir_all(&temp_extract);

    download_with_progress(
        client,
        THRONE_ZIP_URL,
        &temp_zip,
        None,
        None,
        progress,
        hwnd_raw,
        InstallPhase::Downloading,
        "Downloading Throne runtime...",
        0.52,
        0.78,
    )
    .await?;

    update_progress(
        progress,
        hwnd_raw,
        InstallPhase::Extracting,
        0.80,
        "Extracting Throne runtime...",
        "Unpacking core binaries & rules...",
    );

    let script = format!(
        "Expand-Archive -LiteralPath {} -DestinationPath {} -Force",
        ps_quote(&temp_zip.to_string_lossy()),
        ps_quote(&temp_extract.to_string_lossy())
    );
    let extract_res = run_powershell(&script);
    let _ = fs::remove_file(&temp_zip);
    extract_res?;

    // Throne zips typically contain a top-level `Throne/` directory.
    let src_root = {
        let mut found = temp_extract.clone();
        if !found.join("ThroneCore.exe").is_file() {
            if let Ok(entries) = fs::read_dir(&temp_extract) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_dir() && p.join("ThroneCore.exe").is_file() {
                        found = p;
                        break;
                    }
                }
            }
        }
        found
    };

    copy_dir_recursive(&src_root, &dest_bin)?;
    let _ = fs::remove_dir_all(&temp_extract);
    Ok(())
}

async fn run_install(
    opts: InstallOptions,
    progress: Arc<Mutex<InstallProgress>>,
    hwnd_raw: usize,
) -> Result<(), String> {
    update_progress(
        &progress,
        hwnd_raw,
        InstallPhase::Checking,
        0.04,
        format!("Preparing {}...", opts.edition.name()),
        opts.install_dir.display().to_string(),
    );

    fs::create_dir_all(&opts.install_dir).map_err(|e| {
        format!(
            "Cannot create install directory {}: {e}. Try Per-User install or run as Administrator.",
            opts.install_dir.display()
        )
    })?;

    let client = build_http_client()?;

    let installed_exe = match opts.edition {
        Edition::Web => {
            let setup_path = if let Some(local) = detect_local_edition(Edition::Web) {
                update_progress(
                    &progress,
                    hwnd_raw,
                    InstallPhase::Extracting,
                    0.25,
                    "Found offline Web installer",
                    local
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                );
                local
            } else {
                update_progress(
                    &progress,
                    hwnd_raw,
                    InstallPhase::Checking,
                    0.08,
                    "Checking latest GitHub release...",
                    "xrofceo/aether",
                );
                let rel = fetch_latest_release(&client).await?;
                let asset = rel
                    .assets
                    .iter()
                    .find(|a| {
                        let low = a.name.to_ascii_lowercase();
                        low.starts_with("aether_") && low.ends_with("x64-setup.exe")
                    })
                    .or_else(|| {
                        rel.assets.iter().find(|a| {
                            let low = a.name.to_ascii_lowercase();
                            low.contains("setup") && low.ends_with(".exe")
                        })
                    })
                    .ok_or_else(|| {
                        format!(
                            "Release {} does not contain an Aether Web setup executable.",
                            rel.tag_name
                        )
                    })?;

                let dest = std::env::temp_dir().join(&asset.name);
                download_with_progress(
                    &client,
                    &asset.browser_download_url,
                    &dest,
                    (asset.size > 0).then_some(asset.size),
                    asset.digest.as_deref(),
                    &progress,
                    hwnd_raw,
                    InstallPhase::Downloading,
                    &format!("Downloading Aether Web ({})...", rel.tag_name),
                    0.10,
                    0.68,
                )
                .await?;
                dest
            };

            update_progress(
                &progress,
                hwnd_raw,
                InstallPhase::Extracting,
                0.76,
                "Running Aether Web installer...",
                "Installing silently in the background...",
            );

            // NSIS requires /D= to be the final, unquoted parameter.
            let status = Command::new(&setup_path)
                .arg("/S")
                .arg(format!("/D={}", opts.install_dir.display()))
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("Failed launching Aether Web installer: {e}"))?;

            if !status.success() {
                return Err(format!("Aether Web installer exited with status {status}"));
            }

            // Locate installed Aether.exe.
            let candidates = [
                opts.install_dir.join("Aether.exe"),
                default_install_dir(InstallScope::PerUser).join("Aether.exe"),
                std::env::var_os("LOCALAPPDATA")
                    .map(|b| PathBuf::from(b).join("Programs").join("Aether").join("Aether.exe"))
                    .unwrap_or_default(),
                default_install_dir(InstallScope::Machine).join("Aether.exe"),
            ];
            candidates
                .into_iter()
                .find(|p| !p.as_os_str().is_empty() && p.is_file())
                .unwrap_or_else(|| opts.install_dir.join("Aether.exe"))
        }
        Edition::Native | Edition::Lite => {
            let dest_exe = opts.install_dir.join(opts.edition.exe_name());
            if let Some(local) = detect_local_edition(opts.edition) {
                update_progress(
                    &progress,
                    hwnd_raw,
                    InstallPhase::Extracting,
                    0.30,
                    format!("Installing local {}...", opts.edition.name()),
                    local
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                );
                if local != dest_exe {
                    fs::copy(&local, &dest_exe)
                        .map_err(|e| format!("Failed copying {}: {e}", opts.edition.exe_name()))?;
                }
            } else {
                update_progress(
                    &progress,
                    hwnd_raw,
                    InstallPhase::Checking,
                    0.08,
                    "Checking latest GitHub release...",
                    "xrofceo/aether",
                );
                let rel = fetch_latest_release(&client).await?;
                let target_low = opts.edition.exe_name().to_ascii_lowercase();
                let asset = rel
                    .assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase() == target_low)
                    .ok_or_else(|| {
                        format!(
                            "Release {} does not contain {}. Place it next to AetherSetup.exe for offline install.",
                            rel.tag_name,
                            opts.edition.exe_name()
                        )
                    })?;

                download_with_progress(
                    &client,
                    &asset.browser_download_url,
                    &dest_exe,
                    (asset.size > 0).then_some(asset.size),
                    asset.digest.as_deref(),
                    &progress,
                    hwnd_raw,
                    InstallPhase::Downloading,
                    &format!("Downloading {} ({})...", opts.edition.name(), rel.tag_name),
                    0.10,
                    0.50,
                )
                .await?;
            }

            if opts.edition.needs_throne_binaries() {
                ensure_throne_binaries(&client, &opts.install_dir, &progress, hwnd_raw).await?;
            }
            dest_exe
        }
    };

    // Copy self as uninstaller inside install_dir.
    update_progress(
        &progress,
        hwnd_raw,
        InstallPhase::Registering,
        0.86,
        "Saving uninstaller...",
        opts.install_dir.join("AetherSetup.exe").display().to_string(),
    );
    let self_dest = opts.install_dir.join("AetherSetup.exe");
    if let Ok(current) = std::env::current_exe() {
        if current != self_dest {
            let _ = fs::copy(&current, &self_dest);
        }
    }

    // Create Start Menu shortcut (always) and Desktop shortcut (optional).
    update_progress(
        &progress,
        hwnd_raw,
        InstallPhase::CreatingShortcuts,
        0.91,
        "Creating shortcuts...",
        if opts.desktop_shortcut {
            "Start Menu & Desktop"
        } else {
            "Start Menu"
        },
    );
    create_shortcuts(&installed_exe, &opts.install_dir, opts.desktop_shortcut)?;

    // Optional autostart registry entry.
    if opts.autostart {
        let cmd = format!("\"{}\"", installed_exe.display());
        write_reg_sz(HKCU, RUN_REG_SUBKEY, "Aether", &cmd)?;
    }

    // Write Uninstall registry entry.
    update_progress(
        &progress,
        hwnd_raw,
        InstallPhase::Registering,
        0.96,
        "Registering with Windows...",
        "Adding uninstall entry",
    );
    let uninstall_cmd = format!("\"{}\" --uninstall", self_dest.display());
    let display_icon = format!("{},0", installed_exe.display());
    let _ = write_reg_sz(HKCU, UNINSTALL_REG_SUBKEY, "DisplayName", opts.edition.name());
    let _ = write_reg_sz(HKCU, UNINSTALL_REG_SUBKEY, "DisplayVersion", APP_VERSION);
    let _ = write_reg_sz(HKCU, UNINSTALL_REG_SUBKEY, "Publisher", "Aether");
    let _ = write_reg_sz(
        HKCU,
        UNINSTALL_REG_SUBKEY,
        "InstallLocation",
        &opts.install_dir.to_string_lossy(),
    );
    let _ = write_reg_sz(HKCU, UNINSTALL_REG_SUBKEY, "DisplayIcon", &display_icon);
    let _ = write_reg_sz(HKCU, UNINSTALL_REG_SUBKEY, "UninstallString", &uninstall_cmd);
    let _ = write_reg_dword(HKCU, UNINSTALL_REG_SUBKEY, "NoModify", 1);
    let _ = write_reg_dword(HKCU, UNINSTALL_REG_SUBKEY, "NoRepair", 1);

    if let Ok(mut p) = progress.lock() {
        p.phase = InstallPhase::Done;
        p.percent = 1.0;
        p.status = format!("{} is ready", opts.edition.name());
        p.detail = opts.install_dir.display().to_string();
        p.installed_exe = Some(installed_exe);
        p.finished = true;
    }
    notify(hwnd_raw);
    Ok(())
}

fn create_shortcuts(exe: &Path, work_dir: &Path, desktop: bool) -> Result<(), String> {
    let exe_q = ps_quote(&exe.to_string_lossy());
    let wd_q = ps_quote(&work_dir.to_string_lossy());
    let mut script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $sm = Join-Path ([Environment]::GetFolderPath('Programs')) 'Aether.lnk'; \
         $s = $ws.CreateShortcut($sm); \
         $s.TargetPath = {exe_q}; \
         $s.WorkingDirectory = {wd_q}; \
         $s.IconLocation = {exe_q}; \
         $s.Description = 'Aether VPN Client'; \
         $s.Save(); "
    );
    if desktop {
        script.push_str(&format!(
            "$dk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Aether.lnk'; \
             $d = $ws.CreateShortcut($dk); \
             $d.TargetPath = {exe_q}; \
             $d.WorkingDirectory = {wd_q}; \
             $d.IconLocation = {exe_q}; \
             $d.Description = 'Aether VPN Client'; \
             $d.Save();"
        ));
    }
    run_powershell(&script)
}

fn remove_shortcuts() {
    let script = "\
        $p1 = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Aether.lnk'; \
        $p2 = Join-Path ([Environment]::GetFolderPath('Programs')) 'Aether.lnk'; \
        $p3 = Join-Path ([Environment]::GetFolderPath('Programs')) 'Aether'; \
        if (Test-Path -LiteralPath $p1) { Remove-Item -LiteralPath $p1 -Force -ErrorAction SilentlyContinue }; \
        if (Test-Path -LiteralPath $p2) { Remove-Item -LiteralPath $p2 -Force -ErrorAction SilentlyContinue }; \
        if (Test-Path -LiteralPath $p3) { Remove-Item -LiteralPath $p3 -Recurse -Force -ErrorAction SilentlyContinue }";
    let _ = run_powershell(script);
}

fn run_uninstall(
    target_dir: PathBuf,
    progress: Arc<Mutex<InstallProgress>>,
    hwnd_raw: usize,
) -> Result<(), String> {
    update_progress(
        &progress,
        hwnd_raw,
        InstallPhase::Removing,
        0.15,
        "Removing shortcuts...",
        "Desktop & Start Menu",
    );
    remove_shortcuts();

    update_progress(
        &progress,
        hwnd_raw,
        InstallPhase::Removing,
        0.35,
        "Removing registry entries...",
        "Startup & Uninstall records",
    );
    delete_reg_value(HKCU, RUN_REG_SUBKEY, "Aether");
    delete_reg_tree(HKCU, UNINSTALL_REG_SUBKEY);

    // If NSIS uninstaller exists (Web edition), run it silently first.
    let nsis_uninst = target_dir.join("uninstall.exe");
    if nsis_uninst.is_file() {
        update_progress(
            &progress,
            hwnd_raw,
            InstallPhase::Removing,
            0.55,
            "Running Aether Web uninstaller...",
            target_dir.display().to_string(),
        );
        let _ = Command::new(&nsis_uninst)
            .arg("/S")
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }

    update_progress(
        &progress,
        hwnd_raw,
        InstallPhase::Removing,
        0.75,
        "Removing installed files...",
        target_dir.display().to_string(),
    );

    let self_exe = std::env::current_exe().ok();
    let mut needs_self_delete = false;

    if target_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&target_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Some(ref me) = self_exe {
                    if p.to_string_lossy().eq_ignore_ascii_case(&me.to_string_lossy()) {
                        needs_self_delete = true;
                        continue;
                    }
                }
                if p.is_dir() {
                    let _ = fs::remove_dir_all(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
        if !needs_self_delete {
            let _ = fs::remove_dir(&target_dir);
        }
    }

    if let Ok(mut p) = progress.lock() {
        p.phase = InstallPhase::Done;
        p.percent = 1.0;
        p.status = "Aether has been removed".to_string();
        p.detail = "All files, shortcuts, and registry entries cleared.".to_string();
        p.self_delete_dir = if needs_self_delete {
            Some(target_dir)
        } else {
            None
        };
        p.finished = true;
    }
    notify(hwnd_raw);
    Ok(())
}

pub fn schedule_self_delete(dir: &Path) {
    let cmd = format!(
        "ping -n 2 127.0.0.1 >nul & rmdir /s /q \"{}\"",
        dir.display()
    );
    let _ = Command::new("cmd.exe")
        .args(["/C", &cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

// ── Minimal Win32 registry helpers ───────────────────────────────────────────

fn write_reg_sz(root: HKEY, subkey: &str, name: &str, value: &str) -> Result<(), String> {
    let subkey_w = wide(subkey);
    let name_w = wide(name);
    let val_w = wide(value);
    let mut hkey: HKEY = ptr::null_mut();
    unsafe {
        let rc = RegCreateKeyExW(
            root,
            subkey_w.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            ptr::null(),
            &mut hkey,
            ptr::null_mut(),
        );
        if rc != 0 {
            return Err(format!("RegCreateKeyExW failed (code {rc})"));
        }
        let byte_len = (val_w.len() * 2) as u32;
        let rc2 = RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_SZ,
            val_w.as_ptr() as *const u8,
            byte_len,
        );
        RegCloseKey(hkey);
        if rc2 != 0 {
            return Err(format!("RegSetValueExW failed (code {rc2})"));
        }
    }
    Ok(())
}

fn write_reg_dword(root: HKEY, subkey: &str, name: &str, value: u32) -> Result<(), String> {
    let subkey_w = wide(subkey);
    let name_w = wide(name);
    let mut hkey: HKEY = ptr::null_mut();
    unsafe {
        let rc = RegCreateKeyExW(
            root,
            subkey_w.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            ptr::null(),
            &mut hkey,
            ptr::null_mut(),
        );
        if rc != 0 {
            return Err(format!("RegCreateKeyExW failed (code {rc})"));
        }
        let bytes = value.to_le_bytes();
        let rc2 = RegSetValueExW(hkey, name_w.as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4);
        RegCloseKey(hkey);
        if rc2 != 0 {
            return Err(format!("RegSetValueExW failed (code {rc2})"));
        }
    }
    Ok(())
}

fn read_reg_sz(root: HKEY, subkey: &str, name: &str) -> Option<String> {
    let subkey_w = wide(subkey);
    let name_w = wide(name);
    let mut hkey: HKEY = ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut buf = vec![0u16; 512];
        let mut size = (buf.len() * 2) as u32;
        let mut kind = 0u32;
        let rc = RegQueryValueExW(
            hkey,
            name_w.as_ptr(),
            ptr::null(),
            &mut kind,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if rc != 0 || kind != REG_SZ {
            return None;
        }
        let u16_len = (size as usize / 2).min(buf.len());
        let trimmed = buf[..u16_len]
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(u16_len);
        Some(String::from_utf16_lossy(&buf[..trimmed]))
    }
}

fn delete_reg_value(root: HKEY, subkey: &str, name: &str) {
    let subkey_w = wide(subkey);
    let name_w = wide(name);
    let mut hkey: HKEY = ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_WRITE, &mut hkey) == 0 {
            let _ = RegDeleteValueW(hkey, name_w.as_ptr());
            RegCloseKey(hkey);
        }
    }
}

fn delete_reg_tree(root: HKEY, subkey: &str) {
    let subkey_w = wide(subkey);
    unsafe {
        let _ = RegDeleteTreeW(root, subkey_w.as_ptr());
    }
}
