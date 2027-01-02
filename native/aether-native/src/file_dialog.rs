//! Native Windows Save/Open file dialogs for `.aether` backups.
//!
//! Invokes PowerShell `System.Windows.Forms` dialogs in STA mode with
//! `CREATE_NO_WINDOW` and UTF-8 console output so Cyrillic paths round-trip
//! without introducing additional Cargo dependencies.

use std::path::PathBuf;

#[cfg_attr(not(windows), allow(dead_code))]
const DIALOG_FILTER: &str = "Aether Backup (*.aether)|*.aether|JSON (*.json)|*.json|All files (*.*)|*.*";

#[cfg_attr(not(windows), allow(dead_code))]
fn ps_escape_single_quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c == '\r' || c == '\n' {
            continue;
        }
        if c == '\'' {
            out.push_str("''");
        } else {
            out.push(c);
        }
    }
    out
}

/// Opens a native Save File dialog filtered for `.aether` backups.
///
/// Returns `None` if cancelled, on error, or on non-Windows platforms.
#[cfg(windows)]
pub fn pick_save_aether_file(default_name: &str) -> Option<PathBuf> {
    let safe_name = ps_escape_single_quoted(default_name.trim());
    let safe_filter = ps_escape_single_quoted(DIALOG_FILTER);
    let script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         Add-Type -AssemblyName System.Windows.Forms; \
         $owner = New-Object System.Windows.Forms.Form -Property @{{ TopMost = $true }}; \
         $dlg = New-Object System.Windows.Forms.SaveFileDialog; \
         $dlg.Filter = '{safe_filter}'; \
         $dlg.DefaultExt = 'aether'; \
         $dlg.AddExtension = $true; \
         $dlg.OverwritePrompt = $true; \
         $dlg.FileName = '{safe_name}'; \
         try {{ \
             if ($dlg.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) {{ \
                 [Console]::Write($dlg.FileName); \
             }} \
         }} finally {{ \
             $dlg.Dispose(); \
             $owner.Dispose(); \
         }}"
    );
    run_powershell_dialog(&script)
}

#[cfg(not(windows))]
pub fn pick_save_aether_file(_default_name: &str) -> Option<PathBuf> {
    None
}

/// Opens a native Open File dialog filtered for `.aether` backups.
///
/// Returns `None` if cancelled, on error, or on non-Windows platforms.
#[cfg(windows)]
pub fn pick_open_aether_file() -> Option<PathBuf> {
    let safe_filter = ps_escape_single_quoted(DIALOG_FILTER);
    let script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         Add-Type -AssemblyName System.Windows.Forms; \
         $owner = New-Object System.Windows.Forms.Form -Property @{{ TopMost = $true }}; \
         $dlg = New-Object System.Windows.Forms.OpenFileDialog; \
         $dlg.Filter = '{safe_filter}'; \
         $dlg.CheckFileExists = $true; \
         $dlg.Multiselect = $false; \
         try {{ \
             if ($dlg.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) {{ \
                 [Console]::Write($dlg.FileName); \
             }} \
         }} finally {{ \
             $dlg.Dispose(); \
             $owner.Dispose(); \
         }}"
    );
    run_powershell_dialog(&script)
}

#[cfg(not(windows))]
pub fn pick_open_aether_file() -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn run_powershell_dialog(script: &str) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let text = String::from_utf8(output.stdout)
        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    let path = text.trim_matches(|c| c == '\r' || c == '\n').trim();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

#[cfg(test)]
mod tests {
    use super::ps_escape_single_quoted;

    #[test]
    fn escapes_single_quotes_and_strips_newlines() {
        assert_eq!(
            ps_escape_single_quoted("aether's\r\nрезерв.aether"),
            "aether''sрезерв.aether"
        );
    }
}
