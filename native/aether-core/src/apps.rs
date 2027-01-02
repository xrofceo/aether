use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::HashMap;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
const LIST_APPS_PS_SCRIPT: &str = r#"[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = 'SilentlyContinue'
$items = New-Object System.Collections.Generic.List[object]

function Add-AppEntry([string]$name, [string]$path, [bool]$running) {
    if ([string]::IsNullOrWhiteSpace($path)) { return }
    $p = $path.Trim().Trim('"')
    if (-not $p.ToLowerInvariant().EndsWith('.exe')) { return }
    $exe = [System.IO.Path]::GetFileName($p)
    if ([string]::IsNullOrWhiteSpace($exe)) { return }
    $display = if ([string]::IsNullOrWhiteSpace($name)) {
        [System.IO.Path]::GetFileNameWithoutExtension($exe)
    } else {
        $name.Trim()
    }
    $items.Add([PSCustomObject]@{
        name = $display
        exe = $exe
        path = $p
        running = $running
    })
}

function Clean-IconExePath([string]$raw) {
    if ([string]::IsNullOrWhiteSpace($raw)) { return $null }
    $s = $raw.Trim().Trim('"')
    $idx = $s.LastIndexOf(',')
    if ($idx -gt 0) {
        $tail = $s.Substring($idx + 1).Trim()
        if ($tail -match '^-?\d+$') {
            $s = $s.Substring(0, $idx).Trim()
        }
    }
    $s = $s.Trim().Trim('"').Trim()
    if ($s.ToLowerInvariant().EndsWith('.exe')) { return $s }
    return $null
}

Get-Process | Where-Object { $_.Path } | ForEach-Object {
    try {
        $p = $_.Path
        if ($p) {
            $n = if ($_.Description) { $_.Description } else { $_.ProcessName }
            Add-AppEntry $n $p $true
        }
    } catch {}
}

$regPaths = @(
    'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
foreach ($rp in $regPaths) {
    Get-ItemProperty -Path $rp -ErrorAction SilentlyContinue | ForEach-Object {
        $dn = $_.DisplayName
        if ([string]::IsNullOrWhiteSpace($dn)) { return }
        $exePath = Clean-IconExePath $_.DisplayIcon
        if (-not $exePath -and -not [string]::IsNullOrWhiteSpace($_.InstallLocation)) {
            $loc = $_.InstallLocation.Trim().Trim('"')
            if (Test-Path -LiteralPath $loc -PathType Container) {
                $exes = @(Get-ChildItem -LiteralPath $loc -Filter '*.exe' -File -ErrorAction SilentlyContinue |
                    Where-Object {
                        $bn = $_.BaseName.ToLowerInvariant()
                        -not ($bn.StartsWith('unins') -or $bn.StartsWith('setup') -or $bn.StartsWith('update') -or $bn.StartsWith('crash') -or $bn.StartsWith('vcredist') -or $bn.StartsWith('dxsetup'))
                    })
                if ($exes.Count -gt 0) {
                    $dnNorm = ($dn.ToLowerInvariant() -replace '[^a-z0-9\u0400-\u04ff]+', '')
                    $match = $exes | Where-Object {
                        $bnNorm = ($_.BaseName.ToLowerInvariant() -replace '[^a-z0-9\u0400-\u04ff]+', '')
                        $bnNorm.Length -gt 0 -and ($dnNorm.Contains($bnNorm) -or $bnNorm.Contains($dnNorm))
                    } | Select-Object -First 1
                    if ($match) {
                        $exePath = $match.FullName
                    } else {
                        $exePath = $exes[0].FullName
                    }
                }
            }
        }
        if ($exePath) {
            Add-AppEntry $dn $exePath $false
        }
    }
}

$startRoots = @()
if ($env:ProgramData) { $startRoots += (Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs') }
if ($env:APPDATA) { $startRoots += (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs') }
$wsh = New-Object -ComObject WScript.Shell
try {
    foreach ($root in $startRoots) {
        if (-not (Test-Path -LiteralPath $root)) { continue }
        Get-ChildItem -LiteralPath $root -Filter '*.lnk' -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object {
            try {
                $sc = $wsh.CreateShortcut($_.FullName)
                $target = $sc.TargetPath
                if (-not [string]::IsNullOrWhiteSpace($target) -and $target.ToLowerInvariant().EndsWith('.exe')) {
                    Add-AppEntry $_.BaseName $target $false
                }
            } catch {}
        }
    }
} finally {
    if ($null -ne $wsh) {
        [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($wsh)
    }
}

if ($items.Count -eq 0) {
    '[]'
} else {
    ConvertTo-Json -InputObject @($items.ToArray()) -Compress -Depth 2
}
"#;

const JUNK_EXE_PREFIXES: &[&str] = &[
    "unins",
    "uninstall",
    "setup",
    "update",
    "updater",
    "crash",
    "vcredist",
    "dxsetup",
];

const JUNK_EXE_EXACT: &[&str] = &[
    "msiexec.exe",
    "werfault.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "explorer.exe",
    "dwm.exe",
    "rundll32.exe",
    "svchost.exe",
    "taskmgr.exe",
    "regedit.exe",
    "mmc.exe",
    "dllhost.exe",
    "sihost.exe",
    "runtimebroker.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "applicationframehost.exe",
    "windowsterminal.exe",
    "systemsettings.exe",
];

const JUNK_NAME_SUBSTRINGS: &[&str] = &["uninstall", "удалить", "deinstall", "repair"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    pub name: String,
    pub exe: String,
    pub path: String,
    pub running: bool,
}

/// Normalizes a Windows `DisplayIcon` or shortcut target string into a clean `.exe` path,
/// stripping surrounding quotes and trailing icon indexes (e.g. `,0` or `,-101`).
pub(crate) fn clean_icon_exe_path(raw: &str) -> Option<String> {
    let mut s = raw.trim().trim_matches('"').trim();
    if let Some((before, after)) = s.rsplit_once(',') {
        let tail = after.trim();
        let digits = tail.strip_prefix('-').unwrap_or(tail);
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            s = before.trim();
        }
    }
    let cleaned = s.trim_matches('"').trim();
    if cleaned.is_empty() || !cleaned.to_ascii_lowercase().ends_with(".exe") {
        return None;
    }
    let base = exe_basename(cleaned);
    if base.len() <= 4 {
        return None;
    }
    Some(cleaned.to_string())
}

fn exe_basename(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn is_junk_exe(exe_lower: &str) -> bool {
    JUNK_EXE_EXACT.contains(&exe_lower)
        || JUNK_EXE_PREFIXES.iter().any(|p| exe_lower.starts_with(p))
}

fn is_junk_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    JUNK_NAME_SUBSTRINGS.iter().any(|needle| lower.contains(needle))
}

fn app_rank(app: &InstalledApp, exe_lower: &str) -> (bool, bool, bool, bool, bool, bool, Reverse<usize>) {
    let name_lower = app.name.to_lowercase();
    let not_raw_exe = name_lower != exe_lower;
    let no_noise_suffix = !name_lower.contains(" - shortcut")
        && !name_lower.contains("(64-bit)")
        && !name_lower.contains("(32-bit)");
    let has_alpha = app.name.chars().any(|c| c.is_alphabetic());
    let has_upper = app.name.chars().any(|c| c.is_uppercase());
    (
        app.running,
        !app.path.is_empty(),
        not_raw_exe,
        no_noise_suffix,
        has_alpha,
        has_upper,
        Reverse(app.name.chars().count()),
    )
}

/// Cleans, filters, deduplicates (by lowercase executable basename), and sorts discovered apps.
pub(crate) fn clean_and_dedupe_apps(raw: Vec<InstalledApp>) -> Vec<InstalledApp> {
    let mut by_exe: HashMap<String, InstalledApp> = HashMap::new();

    for entry in raw {
        let mut name = entry.name.trim().to_string();
        let raw_exe = entry.exe.trim();
        let raw_path = entry.path.trim();

        let path = if raw_path.is_empty() {
            String::new()
        } else {
            match clean_icon_exe_path(raw_path) {
                Some(cleaned) => cleaned,
                None => continue,
            }
        };

        let exe_source = if !raw_exe.is_empty() {
            exe_basename(raw_exe.trim_matches('"').trim()).to_string()
        } else if !path.is_empty() {
            exe_basename(&path).to_string()
        } else {
            continue;
        };

        let exe = exe_source.trim().to_string();
        let exe_lower = exe.to_ascii_lowercase();
        if exe_lower.len() <= 4 || !exe_lower.ends_with(".exe") {
            continue;
        }
        if is_junk_exe(&exe_lower) {
            continue;
        }
        if is_junk_name(&name) {
            continue;
        }
        if name.is_empty() {
            name = exe[..exe.len() - 4].to_string();
        }

        let candidate = InstalledApp {
            name,
            exe,
            path,
            running: entry.running,
        };

        match by_exe.get_mut(&exe_lower) {
            Some(existing) => {
                let cand_rank = app_rank(&candidate, &exe_lower);
                let exist_rank = app_rank(existing, &exe_lower);
                if cand_rank > exist_rank {
                    let preserved_path = if candidate.path.is_empty() && !existing.path.is_empty() {
                        existing.path.clone()
                    } else {
                        candidate.path
                    };
                    *existing = InstalledApp {
                        path: preserved_path,
                        ..candidate
                    };
                } else if existing.path.is_empty() && !candidate.path.is_empty() {
                    existing.path = candidate.path;
                }
            }
            None => {
                by_exe.insert(exe_lower, candidate);
            }
        }
    }

    let mut apps: Vec<InstalledApp> = by_exe.into_values().collect();
    apps.sort_by(|a, b| {
        b.running
            .cmp(&a.running)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.exe.to_lowercase().cmp(&b.exe.to_lowercase()))
    });
    apps
}

/// Discovers running and installed desktop applications on Windows.
/// Returns an empty list on non-Windows platforms.
pub fn list_installed_apps() -> Vec<InstalledApp> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        let Ok(output) = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                LIST_APPS_PS_SCRIPT,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            return Vec::new();
        };

        let stdout = String::from_utf8_lossy(&output.stdout);
        let trimmed = stdout.trim().trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            return Vec::new();
        }

        let raw: Vec<InstalledApp> = match serde_json::from_str(trimmed) {
            Ok(list) => list,
            Err(_) => return Vec::new(),
        };

        clean_and_dedupe_apps(raw)
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, exe: &str, path: &str, running: bool) -> InstalledApp {
        InstalledApp {
            name: name.to_string(),
            exe: exe.to_string(),
            path: path.to_string(),
            running,
        }
    }

    #[test]
    fn clean_icon_exe_path_handles_quotes_and_indexes() {
        assert_eq!(
            clean_icon_exe_path(r#""C:\Program Files\Discord\Discord.exe",0"#),
            Some(r"C:\Program Files\Discord\Discord.exe".to_string())
        );
        assert_eq!(
            clean_icon_exe_path(r#""C:\Program Files\App\app.exe,-101""#),
            Some(r"C:\Program Files\App\app.exe".to_string())
        );
        assert_eq!(
            clean_icon_exe_path(r"C:\Games\Game, Deluxe\game.exe, 2"),
            Some(r"C:\Games\Game, Deluxe\game.exe".to_string())
        );
        assert_eq!(
            clean_icon_exe_path(r"C:\Tools\My, App\tool.exe"),
            Some(r"C:\Tools\My, App\tool.exe".to_string())
        );
        assert_eq!(clean_icon_exe_path(r"C:\App\icon.ico,0"), None);
        assert_eq!(clean_icon_exe_path(r"C:\App\lib.dll,1"), None);
        assert_eq!(clean_icon_exe_path("   "), None);
        assert_eq!(clean_icon_exe_path(".exe"), None);
    }

    #[test]
    fn filters_junk_exes_non_exes_and_uninstall_names() {
        let raw = vec![
            app("Google Chrome", "chrome.exe", r"C:\Chrome\chrome.exe", false),
            app("Uninstall Chrome", "helper.exe", r"C:\Chrome\helper.exe", false),
            app("Удалить игру", "game.exe", r"C:\Game\game.exe", false),
            app("Deinstall Tool", "tool.exe", r"C:\Tool\tool.exe", false),
            app("Repair App", "fix.exe", r"C:\Fix\fix.exe", false),
            app("Uninstaller", "unins000.exe", r"C:\App\unins000.exe", false),
            app("Setup", "SetupFoo.exe", r"C:\Tmp\SetupFoo.exe", false),
            app("Updater", "updater.exe", r"C:\App\updater.exe", false),
            app("Crash Handler", "CrashReport.exe", r"C:\App\CrashReport.exe", false),
            app("VC++ Redist", "vcredist_x64.exe", r"C:\Redist\vcredist_x64.exe", false),
            app("DirectX", "DXSETUP.exe", r"C:\DX\DXSETUP.exe", false),
            app("Explorer", "explorer.exe", r"C:\Windows\explorer.exe", true),
            app("PowerShell", "pwsh.exe", r"C:\PWSH\pwsh.exe", true),
            app("Terminal", "WindowsTerminal.exe", r"C:\WT\WindowsTerminal.exe", true),
            app("Settings", "SystemSettings.exe", r"C:\Sys\SystemSettings.exe", true),
            app("Readme", "readme.txt", r"C:\App\readme.txt", false),
            app("Link", "app.exe", r"C:\App\app.lnk", false),
            app("  AyuGram  ", "  AyuGram.exe  ", r#"  "D:\Portable\AyuGram.exe",0  "#, true),
        ];

        let cleaned = clean_and_dedupe_apps(raw);
        assert_eq!(
            cleaned,
            vec![
                app("AyuGram", "AyuGram.exe", r"D:\Portable\AyuGram.exe", true),
                app("Google Chrome", "chrome.exe", r"C:\Chrome\chrome.exe", false),
            ]
        );
    }

    #[test]
    fn dedupes_preferring_running_then_path_then_cleaner_shorter_name() {
        let raw = vec![
            app("Telegram Desktop", "telegram.exe", r"C:\Telegram\Telegram.exe", false),
            app("Telegram", "Telegram.exe", r"C:\Telegram\Telegram.exe", true),
            app("Discord", "discord.exe", "", false),
            app("Discord - Shortcut", "Discord.exe", r"C:\Discord\Discord.exe", false),
            app("Discord", "DISCORD.exe", r"C:\Discord\Discord.exe", false),
            app("chrome.exe", "chrome.exe", r"C:\Chrome\chrome.exe", false),
            app("Google Chrome", "Chrome.exe", r"C:\Chrome\chrome.exe", false),
            app("steam", "steam.exe", r"C:\Steam\steam.exe", false),
            app("Steam", "Steam.exe", r"C:\Steam\steam.exe", false),
            app("App Running No Path", "mygame.exe", "", true),
            app("My Game", "MyGame.exe", r"D:\Games\MyGame.exe", false),
        ];

        let cleaned = clean_and_dedupe_apps(raw);
        assert_eq!(
            cleaned,
            vec![
                app("App Running No Path", "mygame.exe", r"D:\Games\MyGame.exe", true),
                app("Telegram", "Telegram.exe", r"C:\Telegram\Telegram.exe", true),
                app("Discord", "DISCORD.exe", r"C:\Discord\Discord.exe", false),
                app("Google Chrome", "Chrome.exe", r"C:\Chrome\chrome.exe", false),
                app("Steam", "Steam.exe", r"C:\Steam\steam.exe", false),
            ]
        );
    }

    #[test]
    fn sorts_running_first_then_case_insensitive_by_name() {
        let raw = vec![
            app("zeta", "zeta.exe", r"C:\z.exe", false),
            app("Alpha", "alpha.exe", r"C:\a.exe", false),
            app("middle", "middle.exe", r"C:\m.exe", true),
            app("Bravo", "bravo.exe", r"C:\b.exe", true),
        ];

        let cleaned = clean_and_dedupe_apps(raw);
        let names: Vec<&str> = cleaned.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["Bravo", "middle", "Alpha", "zeta"]);
    }
}
