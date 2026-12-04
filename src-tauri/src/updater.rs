use crate::models::UpdateInfo;
use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Detects available updates using `winget upgrade` on Windows.
/// Parses the tabular output cleanly and returns matched updates.
pub fn detect_updates() -> Result<Vec<UpdateInfo>, String> {
    let output = Command::new("winget")
        .args([
            "upgrade",
            "--include-unknown",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let output = match output {
        Ok(o) => o,
        Err(e) => {
            return Err(format!(
                "winget is not available or could not be executed: {}",
                e
            ));
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut updates = Vec::new();
    let mut header_found = false;
    let mut col_id = 0usize;
    let mut col_ver = 0usize;
    let mut col_avail = 0usize;
    let mut col_source = 0usize;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Detect header line: "Name   Id   Version   Available   Source"
        if !header_found {
            if line.contains("Id") && line.contains("Version") && line.contains("Available") {
                col_id = line.find("Id").unwrap_or(0);
                col_ver = line.find("Version").unwrap_or(0);
                col_avail = line.find("Available").unwrap_or(0);
                col_source = line.find("Source").unwrap_or(line.len());
                header_found = true;
            }
            continue;
        }
        // Skip separator line "----..."
        if trimmed.starts_with("---") || trimmed.contains("upgrades available") {
            continue;
        }
        if line.len() <= col_avail {
            continue;
        }

        let safe_slice = |s: &str, start: usize, end: usize| -> String {
            let chars: Vec<char> = s.chars().collect();
            if start >= chars.len() {
                return String::new();
            }
            let e = end.min(chars.len());
            chars[start..e].iter().collect::<String>().trim().to_string()
        };

        let name = safe_slice(line, 0, col_id);
        let winget_id = safe_slice(line, col_id, col_ver);
        let installed_version = safe_slice(line, col_ver, col_avail);
        let available_version = safe_slice(line, col_avail, col_source);
        let source = if col_source < line.chars().count() {
            safe_slice(line, col_source, line.chars().count())
        } else {
            "winget".to_string()
        };

        if !winget_id.is_empty() && !available_version.is_empty() {
            updates.push(UpdateInfo {
                name,
                winget_id,
                installed_version,
                available_version,
                source,
            });
        }
    }

    Ok(updates)
}

pub fn run_winget_upgrade(winget_id: &str) -> Result<String, String> {
    let output = Command::new("winget")
        .args([
            "upgrade",
            "--id",
            winget_id,
            "-e",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to run winget upgrade: {}", e))?;

    if output.status.success() {
        Ok(format!("Successfully updated '{}'.", winget_id))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!(
            "Update failed for '{}': {} {}",
            winget_id,
            stdout.trim(),
            stderr.trim()
        ))
    }
}
