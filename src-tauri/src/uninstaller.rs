use crate::models::{InstalledProgram, LeftoverItem, RestorePointInfo, UninstallOutcome};
use crate::scanner::calc_dir_size;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use walkdir::WalkDir;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn create_restore_point(description: &str) -> Result<String, String> {
    let safe_desc = description.replace('\'', "''");
    // Bypass Windows' 24-hour Checkpoint-Computer cooldown by setting SystemRestorePointCreationFrequency = 0
    let script = format!(
        "$ErrorActionPreference = 'Stop'; \
         $srKey = 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\SystemRestore'; \
         if (Test-Path $srKey) {{ Set-ItemProperty -Path $srKey -Name 'SystemRestorePointCreationFrequency' -Value 0 -Type DWord -ErrorAction SilentlyContinue }}; \
         Enable-ComputerRestore -Drive ($env:SystemDrive + '\\') -ErrorAction SilentlyContinue; \
         Checkpoint-Computer -Description '{}' -RestorePointType 'APPLICATION_UNINSTALL'",
        safe_desc
    );

    // Encode as UTF-16LE Base64 so PowerShell -EncodedCommand never breaks on quotes
    let utf16_bytes: Vec<u8> = script
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    let encoded = STANDARD.encode(&utf16_bytes);

    let output = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &encoded])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to launch PowerShell: {}", e))?;

    if output.status.success() {
        return Ok(format!(
            "System Restore Point '{}' created successfully.",
            description
        ));
    }

    // If non-elevated (Access Denied), request UAC elevation and check the elevated process ExitCode
    let elevated_wrapper = format!(
        "$p = Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile -ExecutionPolicy Bypass -EncodedCommand {}'; exit $p.ExitCode",
        encoded
    );
    let elev_out = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &elevated_wrapper])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("UAC elevation cancelled or failed: {}", e))?;

    if elev_out.status.success() {
        Ok(format!(
            "System Restore Point '{}' created (elevated).",
            description
        ))
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        let elev_err = String::from_utf8_lossy(&elev_out.stderr);
        Err(format!(
            "Could not create restore point (ensure System Protection is enabled on C: & UAC approved): {} {}",
            err.trim(),
            elev_err.trim()
        ))
    }
}

#[derive(serde::Deserialize)]
struct RawRestorePoint {
    #[serde(rename = "SequenceNumber")]
    sequence_number: Option<u32>,
    #[serde(rename = "Description")]
    description: Option<String>,
    #[serde(rename = "CreationTime")]
    creation_time: Option<String>,
    #[serde(rename = "RestorePointType")]
    restore_point_type: Option<u32>,
}

fn map_rp_type(code: u32) -> &'static str {
    match code {
        0 => "Application Install",
        1 => "Application Uninstall",
        10 => "Device Driver Install",
        12 => "Modify Settings",
        13 => "Cancelled Operation",
        _ => "Manual / System",
    }
}

fn parse_restore_points_json(raw: &str) -> Vec<RestorePointInfo> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let parsed: Vec<RawRestorePoint> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else if let Ok(single) = serde_json::from_str::<RawRestorePoint>(trimmed) {
        vec![single]
    } else {
        Vec::new()
    };

    let mut list: Vec<RestorePointInfo> = parsed
        .into_iter()
        .filter_map(|r| {
            let seq = r.sequence_number?;
            Some(RestorePointInfo {
                sequence_number: seq,
                description: r.description.unwrap_or_else(|| "Restore Point".to_string()),
                creation_time: r.creation_time.unwrap_or_default(),
                restore_point_type: map_rp_type(r.restore_point_type.unwrap_or(12)).to_string(),
            })
        })
        .collect();
    list.sort_by(|a, b| b.sequence_number.cmp(&a.sequence_number));
    list
}

pub fn list_restore_points() -> Result<Vec<RestorePointInfo>, String> {
    // Query root\default:SystemRestore via CIM (returns all Windows, driver, app & manual restore points)
    let ps = r#"$ErrorActionPreference = 'Stop'; $pts = Get-CimInstance -Namespace 'root\default' -ClassName 'SystemRestore' -ErrorAction SilentlyContinue; if (-not $pts) { $pts = Get-ComputerRestorePoint -ErrorAction Stop }; $pts | Select-Object SequenceNumber, Description, @{Name='CreationTime';Expression={ if ($_.CreationTime -is [DateTime]) { $_.CreationTime.ToString('yyyy-MM-dd HH:mm:ss') } else { try { ([Management.ManagementDateTimeConverter]::ToDateTime($_.CreationTime)).ToString('yyyy-MM-dd HH:mm:ss') } catch { [string]$_.CreationTime } } }}, RestorePointType | ConvertTo-Json -Compress"#;

    let utf16_bytes: Vec<u8> = ps.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let encoded = STANDARD.encode(&utf16_bytes);

    let out = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &encoded])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to query restore points: {}", e))?;

    if out.status.success() {
        return Ok(parse_restore_points_json(&String::from_utf8_lossy(&out.stdout)));
    }

    // Fallback: elevated query writing JSON to temp file
    let temp_file = std::env::temp_dir().join("app_manager_rp.json");
    let temp_str = temp_file.to_string_lossy().replace('\'', "''");
    let elev_ps = format!(
        "$ErrorActionPreference = 'Stop'; Get-ComputerRestorePoint | Select-Object SequenceNumber, Description, @{{Name='CreationTime';Expression={{ try {{ ([Management.ManagementDateTimeConverter]::ToDateTime($_.CreationTime)).ToString('yyyy-MM-dd HH:mm:ss') }} catch {{ $_.CreationTime }} }}}}, RestorePointType | ConvertTo-Json -Compress | Out-File -FilePath '{}' -Encoding utf8",
        temp_str
    );
    let elev_utf16: Vec<u8> = elev_ps.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let elev_encoded = STANDARD.encode(&elev_utf16);
    let wrapper = format!(
        "$p = Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile -ExecutionPolicy Bypass -EncodedCommand {}'; exit $p.ExitCode",
        elev_encoded
    );

    let elev_out = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &wrapper])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Elevation failed: {}", e))?;

    if elev_out.status.success() {
        let json = fs::read_to_string(&temp_file).unwrap_or_default();
        let _ = fs::remove_file(&temp_file);
        Ok(parse_restore_points_json(json.trim_start_matches('\u{feff}')))
    } else {
        Err(format!(
            "Could not list restore points (ensure System Protection is enabled & UAC approved): {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

pub fn trigger_system_restore(sequence_number: u32) -> Result<String, String> {
    let ps = format!(
        "$ErrorActionPreference = 'Stop'; Restore-Computer -RestorePoint {} -Confirm:$false",
        sequence_number
    );
    let utf16_bytes: Vec<u8> = ps.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let encoded = STANDARD.encode(&utf16_bytes);
    let wrapper = format!(
        "$p = Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile -ExecutionPolicy Bypass -EncodedCommand {}'; exit $p.ExitCode",
        encoded
    );

    let out = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &wrapper])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to trigger system restore: {}", e))?;

    if out.status.success() {
        Ok(format!(
            "System Restore to point #{} initiated. Windows may restart to complete the restore.",
            sequence_number
        ))
    } else {
        Err(format!(
            "System Restore failed or was cancelled: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn split_command_and_args(cmd: &str) -> (String, Vec<String>) {
    let trimmed = cmd.trim();
    if let Some(stripped) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = stripped.find('"') {
            let exe = stripped[..end_quote].to_string();
            let rest = stripped[end_quote + 1..].trim();
            let args = if rest.is_empty() {
                Vec::new()
            } else {
                rest.split_whitespace().map(|s| s.to_string()).collect()
            };
            return (exe, args);
        }
    }

    let mut parts = trimmed.split_whitespace();
    let exe = parts.next().unwrap_or("").to_string();
    let args = parts.map(|s| s.to_string()).collect();
    (exe, args)
}

pub fn run_program_uninstaller(program: &InstalledProgram) -> UninstallOutcome {
    if program.source_type == "WindowsApp" {
        let pkg_full = program.uninstall_string.trim();
        let ps = format!(
            "Remove-AppxPackage -Package '{}' -ErrorAction Stop",
            pkg_full.replace('\'', "''")
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let (success, message) = match out {
            Ok(o) if o.status.success() => (
                true,
                format!("Removed Windows App '{}'.", program.name),
            ),
            Ok(o) => (
                false,
                format!(
                    "Failed to remove Windows App '{}': {}",
                    program.name,
                    String::from_utf8_lossy(&o.stderr).trim()
                ),
            ),
            Err(e) => (false, format!("Failed to run Remove-AppxPackage: {}", e)),
        };
        let leftovers = scan_leftovers_for_program(program);
        return UninstallOutcome {
            program_id: program.id.clone(),
            program_name: program.name.clone(),
            success,
            message,
            leftovers,
        };
    }

    if program.is_orphaned {
        let leftovers = scan_leftovers_for_program(program);
        return UninstallOutcome {
            program_id: program.id.clone(),
            program_name: program.name.clone(),
            success: true,
            message: "Program files are already missing (orphaned registry entry). Review leftover Registry & AppData items below.".to_string(),
            leftovers,
        };
    }

    if program.source_type == "Portable" {
        let leftovers = scan_leftovers_for_program(program);
        return UninstallOutcome {
            program_id: program.id.clone(),
            program_name: program.name.clone(),
            success: true,
            message: "Portable app ready for removal. Review its folder and AppData leftovers below.".to_string(),
            leftovers,
        };
    }

    let raw_cmd = if !program.quiet_uninstall_string.trim().is_empty() {
        program.quiet_uninstall_string.trim()
    } else {
        program.uninstall_string.trim()
    };

    if raw_cmd.is_empty() {
        let leftovers = scan_leftovers_for_program(program);
        return UninstallOutcome {
            program_id: program.id.clone(),
            program_name: program.name.clone(),
            success: false,
            message: "No uninstall command found in registry.".to_string(),
            leftovers,
        };
    }

    let lower = raw_cmd.to_lowercase();
    let status_res = if lower.contains("msiexec") {
        // Normalize msiexec /I{GUID} -> msiexec /X{GUID} /passive
        let normalized = raw_cmd
            .replace("/I", "/X")
            .replace("/i", "/X");
        Command::new("cmd")
            .args(["/C", &normalized])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
    } else {
        let (exe, args) = split_command_and_args(raw_cmd);
        if exe.is_empty() {
            return UninstallOutcome {
                program_id: program.id.clone(),
                program_name: program.name.clone(),
                success: false,
                message: "Invalid uninstall command.".to_string(),
                leftovers: scan_leftovers_for_program(program),
            };
        }
        Command::new(&exe).args(&args).status()
    };

    let (success, message) = match status_res {
        Ok(st) if st.success() => (
            true,
            format!("Uninstaller for '{}' finished successfully.", program.name),
        ),
        Ok(st) => (
            false,
            format!(
                "Uninstaller exited with code {:?}. You can still clean leftover files and registry entries.",
                st.code()
            ),
        ),
        Err(e) => (
            false,
            format!("Failed to launch uninstaller: {}", e),
        ),
    };

    let leftovers = scan_leftovers_for_program(program);

    UninstallOutcome {
        program_id: program.id.clone(),
        program_name: program.name.clone(),
        success,
        message,
        leftovers,
    }
}

const PROTECTED_REG_KEYS: &[&str] = &[
    "hkcu\\software\\microsoft",
    "hklm\\software\\microsoft",
    "hklm\\software\\wow6432node\\microsoft",
    "hkcu\\software\\policies",
    "hklm\\software\\policies",
    "hklm\\software\\classes",
    "hkcu\\software\\classes",
    "hkcu\\software\\windows",
    "hklm\\software\\windows",
];

const GENERIC_VENDOR_TOKENS: &[&str] = &[
    "microsoft",
    "windows",
    "google",
    "adobe",
    "intel",
    "nvidia",
    "oracle",
    "steam",
    "valve",
    "ubisoft",
    "electronic",
    "software",
    "system",
    "systems",
    "desktop",
    "client",
    "office",
    "studio",
    "studios",
    "games",
    "gaming",
    "launcher",
    "updater",
    "runtime",
];

pub fn scan_leftovers_for_program(program: &InstalledProgram) -> Vec<LeftoverItem> {
    let mut items = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();
    let mut idx = 0usize;

    let mut push_item = |kind: &str, path: String, size_bytes: u64| {
        let key = path.to_lowercase();
        if PROTECTED_REG_KEYS.contains(&key.as_str()) {
            return;
        }
        if seen_paths.insert(key) {
            idx += 1;
            items.push(LeftoverItem {
                id: format!("left_{}_{}", program.id, idx),
                kind: kind.to_string(),
                path,
                size_bytes,
                program_name: program.name.clone(),
                selected: true,
            });
        }
    };

    // 1. Install location
    if !program.install_location.is_empty() {
        let p = Path::new(&program.install_location);
        if p.exists() {
            let sz = calc_dir_size(p);
            push_item(
                if p.is_dir() { "Folder" } else { "File" },
                program.install_location.clone(),
                sz,
            );
        }
    }

    // 2. Associated AppData / ProgramData / Documents folders
    for appdata in &program.appdata_folders {
        let p = Path::new(&appdata.path);
        if p.exists() {
            let sz = calc_dir_size(p);
            push_item("Folder", appdata.path.clone(), sz);
        }
    }

    // 3. Start Menu shortcuts (require full program name match, never just first word like "microsoft")
    let name_lower = program.name.trim().to_lowercase();
    let pub_lower = program.publisher.trim().to_lowercase();
    let stripped_name = if !pub_lower.is_empty() && name_lower.starts_with(&pub_lower) {
        name_lower[pub_lower.len()..].trim().to_string()
    } else {
        String::new()
    };

    let mut start_menu_roots = Vec::new();
    if let Some(roaming) = dirs::config_dir() {
        start_menu_roots.push(roaming.join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(prog_data) = std::env::var("ProgramData") {
        start_menu_roots.push(
            Path::new(&prog_data).join("Microsoft\\Windows\\Start Menu\\Programs"),
        );
    }

    if name_lower.len() >= 4 {
        for sm_root in start_menu_roots {
            if !sm_root.exists() {
                continue;
            }
            for entry in WalkDir::new(&sm_root)
                .max_depth(2)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let p = entry.path();
                if p == sm_root {
                    continue;
                }
                let fname = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase();
                let stem = p
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase();
                if fname.contains(&name_lower) || stem == name_lower {
                    let sz = calc_dir_size(p);
                    push_item(
                        if p.is_dir() { "Folder" } else { "File" },
                        p.to_string_lossy().to_string(),
                        sz,
                    );
                }
            }
        }
    }

    // 4. Registry leftovers (Uninstall key if still present + exact app key under Software)
    if !program.registry_key_path.is_empty() && registry_key_exists(&program.registry_key_path) {
        push_item("RegistryKey", program.registry_key_path.clone(), 0);
    }

    let reg_search_roots = [
        (HKEY_CURRENT_USER, "Software", "HKCU"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE", "HKLM"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node", "HKLM"),
    ];

    if name_lower.len() >= 4 {
        for (hive, sub, label) in reg_search_roots {
            let root = RegKey::predef(hive);
            if let Ok(sw) = root.open_subkey_with_flags(sub, KEY_READ) {
                for k in sw.enum_keys().filter_map(|r| r.ok()) {
                    let k_lower = k.to_lowercase();
                    if GENERIC_VENDOR_TOKENS.contains(&k_lower.as_str()) {
                        continue;
                    }
                    let exact_name_match = k_lower == name_lower;
                    let stripped_match = stripped_name.len() >= 5
                        && !GENERIC_VENDOR_TOKENS.contains(&stripped_name.as_str())
                        && k_lower == stripped_name;

                    if exact_name_match || stripped_match {
                        let full = format!("{}\\{}\\{}", label, sub, k);
                        push_item("RegistryKey", full, 0);
                    }
                }
            }
        }
    }

    items
}

fn parse_reg_path(full_path: &str) -> Option<(winreg::HKEY, &str)> {
    if let Some(rest) = full_path.strip_prefix("HKCU\\") {
        Some((HKEY_CURRENT_USER, rest))
    } else if let Some(rest) = full_path.strip_prefix("HKLM\\") {
        Some((HKEY_LOCAL_MACHINE, rest))
    } else {
        None
    }
}

fn registry_key_exists(full_path: &str) -> bool {
    let Some((hive, sub)) = parse_reg_path(full_path) else {
        return false;
    };
    RegKey::predef(hive)
        .open_subkey_with_flags(sub, KEY_READ)
        .is_ok()
}

pub fn remove_leftovers(items: Vec<LeftoverItem>) -> Result<Vec<String>, String> {
    let mut logs = Vec::new();
    let mut needs_elevation: Vec<LeftoverItem> = Vec::new();

    for item in items {
        if !item.selected {
            continue;
        }
        match item.kind.as_str() {
            "Folder" => {
                let p = Path::new(&item.path);
                if p.exists() {
                    match fs::remove_dir_all(p) {
                        Ok(_) => logs.push(format!("Removed folder: {}", item.path)),
                        Err(_) => needs_elevation.push(item),
                    }
                }
            }
            "File" => {
                let p = Path::new(&item.path);
                if p.exists() {
                    match fs::remove_file(p) {
                        Ok(_) => logs.push(format!("Removed file: {}", item.path)),
                        Err(_) => needs_elevation.push(item),
                    }
                }
            }
            "RegistryKey" => {
                if let Some((hive, sub)) = parse_reg_path(&item.path) {
                    let root = RegKey::predef(hive);
                    if root.delete_subkey_all(sub).is_ok() {
                        logs.push(format!("Removed registry key: {}", item.path));
                    } else {
                        let out = Command::new("reg")
                            .args(["delete", &item.path, "/f"])
                            .creation_flags(CREATE_NO_WINDOW)
                            .output();
                        match out {
                            Ok(o) if o.status.success() => {
                                logs.push(format!("Removed registry key: {}", item.path));
                            }
                            _ => needs_elevation.push(item),
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // Batch-remove any remaining HKLM registry keys or protected folders with a single UAC prompt
    if !needs_elevation.is_empty() {
        let mut ps_lines = Vec::new();
        for item in &needs_elevation {
            match item.kind.as_str() {
                "RegistryKey" => {
                    let escaped = item.path.replace('\'', "''");
                    ps_lines.push(format!("reg.exe delete '{}' /f | Out-Null", escaped));
                }
                "Folder" | "File" => {
                    let escaped = item.path.replace('\'', "''");
                    ps_lines.push(format!(
                        "if (Test-Path -LiteralPath '{}') {{ Remove-Item -LiteralPath '{}' -Recurse -Force -ErrorAction SilentlyContinue }}",
                        escaped, escaped
                    ));
                }
                _ => {}
            }
        }

        let script = ps_lines.join("; ");
        let utf16_bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let encoded = STANDARD.encode(&utf16_bytes);
        let wrapper = format!(
            "$p = Start-Process powershell.exe -Verb RunAs -Wait -PassThru -ArgumentList '-NoProfile -ExecutionPolicy Bypass -EncodedCommand {}'; exit $p.ExitCode",
            encoded
        );

        let elev_out = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &wrapper])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        match elev_out {
            Ok(o) if o.status.success() => {
                for item in needs_elevation {
                    logs.push(format!("Removed (elevated): {}", item.path));
                }
            }
            Ok(o) => {
                for item in needs_elevation {
                    logs.push(format!(
                        "Failed (elevation cancelled or denied) {}: {}",
                        item.path,
                        String::from_utf8_lossy(&o.stderr).trim()
                    ));
                }
            }
            Err(e) => {
                for item in needs_elevation {
                    logs.push(format!("Failed (elevation error) {}: {}", item.path, e));
                }
            }
        }
    }

    Ok(logs)
}
