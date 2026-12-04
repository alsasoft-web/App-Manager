use crate::models::{AppDataFolder, InstalledProgram, ScanResult};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use walkdir::WalkDir;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

#[derive(Clone)]
struct IndexedAppDataDir {
    name_lower: String,
    path: String,
    scope: String,
    size_bytes: u64,
}

const IGNORED_TOKENS: &[&str] = &[
    "inc",
    "corp",
    "corporation",
    "llc",
    "ltd",
    "limited",
    "gmbh",
    "co",
    "company",
    "software",
    "technologies",
    "technology",
    "systems",
    "system",
    "studios",
    "studio",
    "labs",
    "lab",
    "group",
    "foundation",
    "project",
    "the",
    "and",
    "for",
    "app",
    "apps",
    "application",
    "windows",
    "microsoft",
    "client",
    "desktop",
    "edition",
    "pro",
    "free",
    "x64",
    "x86",
    "64-bit",
    "32-bit",
    "setup",
    "installer",
    "portable",
];

const IGNORED_PORTABLE_EXES: &[&str] = &[
    "unins000.exe",
    "uninst.exe",
    "uninstall.exe",
    "setup.exe",
    "install.exe",
    "installer.exe",
    "update.exe",
    "updater.exe",
    "crashpad_handler.exe",
    "crashreporter.exe",
    "elevate.exe",
    "createdump.exe",
    "squirrel.exe",
    "vc_redist.x64.exe",
    "vc_redist.x86.exe",
];

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(serde::Deserialize)]
struct AppxRaw {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "DisplayName")]
    display_name: Option<String>,
    #[serde(rename = "Publisher")]
    publisher: Option<String>,
    #[serde(rename = "Version")]
    version: Option<String>,
    #[serde(rename = "InstallLocation")]
    install_location: Option<String>,
    #[serde(rename = "PackageFullName")]
    package_full_name: Option<String>,
    #[serde(rename = "PackageFamilyName")]
    package_family_name: Option<String>,
}

fn read_windows_store_apps() -> Vec<InstalledProgram> {
    let ps = r#"$startApps = @{}; Get-StartApps | ForEach-Object { if ($_.AppID -match '^([^!]+)!') { $startApps[$Matches[1]] = $_.Name } }; Get-AppxPackage | Where-Object { -not $_.IsFramework -and -not $_.IsResourcePackage -and $_.SignatureKind -ne 'System' -and $_.InstallLocation -and $_.Name -notmatch 'VCLibs|NET\.Native|UI\.Xaml|WindowsAppRuntime|WinAppRuntime|Services\.Store|Advertising' } | ForEach-Object { $dn = $startApps[$_.PackageFamilyName]; if (-not $dn) { try { $m = Get-AppxPackageManifest $_; $dn = $m.Package.Properties.DisplayName } catch {} }; [PSCustomObject]@{ Name = $_.Name; DisplayName = $dn; Publisher = $_.Publisher; Version = $_.Version; InstallLocation = $_.InstallLocation; PackageFullName = $_.PackageFullName; PackageFamilyName = $_.PackageFamilyName } } | ConvertTo-Json -Compress"#;
    let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let parsed: Vec<AppxRaw> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else if let Ok(single) = serde_json::from_str::<AppxRaw>(trimmed) {
        vec![single]
    } else {
        Vec::new()
    };

    let local_packages = dirs::data_local_dir().map(|d| d.join("Packages"));

    parsed
        .into_iter()
        .filter_map(|a| {
            let pkg_name = a.name?.trim().to_string();
            let full_name = a.package_full_name?.trim().to_string();
            if pkg_name.is_empty() || full_name.is_empty() {
                return None;
            }
            let install_location = a.install_location.unwrap_or_default().trim().to_string();
            let publisher_raw = a.publisher.unwrap_or_default();
            let publisher = publisher_raw
                .split(',')
                .find_map(|part| part.trim().strip_prefix("CN="))
                .unwrap_or(&publisher_raw)
                .trim()
                .to_string();

            // Prefer StartApps / Manifest DisplayName unless it's an unresolved ms-resource URI
            let raw_dn = a.display_name.unwrap_or_default().trim().to_string();
            let display_name = if !raw_dn.is_empty() && !raw_dn.starts_with("ms-resource:") {
                raw_dn
            } else {
                pkg_name
                    .trim_start_matches("Microsoft.")
                    .replace('.', " ")
            };

            let mut appdata_folders = Vec::new();
            let mut appdata_size_bytes = 0u64;
            if let (Some(ref pkg_dir), Some(ref fam)) = (&local_packages, &a.package_family_name) {
                let p = pkg_dir.join(fam);
                if p.exists() {
                    let sz = calc_dir_size(&p);
                    appdata_size_bytes = sz;
                    appdata_folders.push(AppDataFolder {
                        path: p.to_string_lossy().to_string(),
                        scope: "Local\\Packages".to_string(),
                        size_bytes: sz,
                    });
                }
            }

            Some(InstalledProgram {
                id: format!("appx_{}", full_name.to_lowercase()),
                name: display_name,
                publisher,
                version: a.version.unwrap_or_default(),
                install_date: String::new(),
                install_location,
                executable_path: String::new(),
                display_icon: String::new(),
                icon_data_url: None,
                uninstall_string: full_name,
                quiet_uninstall_string: String::new(),
                registry_key_path: String::new(),
                source_type: "WindowsApp".to_string(),
                is_orphaned: false,
                install_size_bytes: 0,
                appdata_size_bytes,
                total_size_bytes: appdata_size_bytes,
                appdata_folders,
                available_update_version: None,
                winget_id: None,
            })
        })
        .collect()
}

pub fn calc_dir_size(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    if path.is_file() {
        return fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    }
    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

fn normalize_tokens(input: &str) -> Vec<String> {
    input
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 3 && !IGNORED_TOKENS.contains(t))
        .map(|t| t.to_string())
        .collect()
}

fn clean_exe_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(stripped) = trimmed.strip_prefix('"') {
        if let Some(end) = stripped.find('"') {
            return stripped[..end].to_string();
        }
    }
    if let Some(idx) = trimmed.to_lowercase().find(".exe") {
        return trimmed[..idx + 4].trim().to_string();
    }
    trimmed.to_string()
}

fn is_safe_install_dir(dir: &Path) -> bool {
    let s = dir.to_string_lossy().to_lowercase();
    let bad_exact = [
        "c:\\",
        "c:\\windows",
        "c:\\windows\\system32",
        "c:\\windows\\syswow64",
        "c:\\program files",
        "c:\\program files (x86)",
        "c:\\programdata",
    ];
    if bad_exact.contains(&s.trim_end_matches('\\')) {
        return false;
    }
    if s.contains("\\windows\\system32") || s.contains("\\windows\\syswow64") {
        return false;
    }
    dir.exists() && dir.is_dir()
}

fn infer_install_location(
    explicit_loc: &str,
    display_icon: &str,
    uninstall_str: &str,
) -> (String, String) {
    let mut exe_path = clean_exe_path(display_icon);
    if exe_path.is_empty() || exe_path.to_lowercase().contains("msiexec") {
        let u_exe = clean_exe_path(uninstall_str);
        if !u_exe.to_lowercase().contains("msiexec") {
            exe_path = u_exe;
        }
    }

    let loc_trimmed = explicit_loc.trim().trim_matches('"').to_string();
    if !loc_trimmed.is_empty() && is_safe_install_dir(Path::new(&loc_trimmed)) {
        return (loc_trimmed, exe_path);
    }

    if !exe_path.is_empty() {
        if let Some(parent) = Path::new(&exe_path).parent() {
            if is_safe_install_dir(parent) {
                return (parent.to_string_lossy().to_string(), exe_path);
            }
        }
    }

    (String::new(), exe_path)
}

fn read_reg_programs_from_hive(
    hive: winreg::HKEY,
    subkey_path: &str,
    hive_label: &str,
) -> Vec<InstalledProgram> {
    let mut list = Vec::new();
    let root = RegKey::predef(hive);
    let Ok(uninstall_key) = root.open_subkey_with_flags(subkey_path, KEY_READ) else {
        return list;
    };

    for key_name in uninstall_key.enum_keys().filter_map(|k| k.ok()) {
        let Ok(sub) = uninstall_key.open_subkey_with_flags(&key_name, KEY_READ) else {
            continue;
        };

        let sys_comp: u32 = sub.get_value("SystemComponent").unwrap_or(0);
        if sys_comp == 1 {
            continue;
        }

        let parent_key: String = sub.get_value("ParentKeyName").unwrap_or_default();
        if !parent_key.is_empty() {
            continue;
        }

        let name: String = sub.get_value("DisplayName").unwrap_or_default();
        let name = name.trim().to_string();
        if name.is_empty() {
            continue;
        }

        let release_type: String = sub.get_value("ReleaseType").unwrap_or_default();
        if release_type.eq_ignore_ascii_case("Update")
            || release_type.eq_ignore_ascii_case("Hotfix")
            || release_type.eq_ignore_ascii_case("Security Update")
        {
            continue;
        }

        let publisher: String = sub.get_value("Publisher").unwrap_or_default();
        let version: String = sub.get_value("DisplayVersion").unwrap_or_default();
        let install_date: String = sub.get_value("InstallDate").unwrap_or_default();
        let raw_loc: String = sub.get_value("InstallLocation").unwrap_or_default();
        let display_icon: String = sub.get_value("DisplayIcon").unwrap_or_default();
        let uninstall_string: String = sub.get_value("UninstallString").unwrap_or_default();
        let quiet_uninstall_string: String =
            sub.get_value("QuietUninstallString").unwrap_or_default();
        let estimated_kb: u32 = sub.get_value("EstimatedSize").unwrap_or(0);

        if uninstall_string.is_empty() && quiet_uninstall_string.is_empty() {
            continue;
        }

        let (install_location, executable_path) =
            infer_install_location(&raw_loc, &display_icon, &uninstall_string);

        let full_reg_path = format!("{}\\{}\\{}", hive_label, subkey_path, key_name);
        let id = format!(
            "reg_{}_{}",
            hive_label.to_lowercase(),
            key_name.to_lowercase()
        );

        list.push(InstalledProgram {
            id,
            name,
            publisher: publisher.trim().to_string(),
            version: version.trim().to_string(),
            install_date: install_date.trim().to_string(),
            install_location,
            executable_path,
            display_icon,
            icon_data_url: None,
            uninstall_string,
            quiet_uninstall_string,
            registry_key_path: full_reg_path,
            source_type: "Installed".to_string(),
            is_orphaned: false,
            install_size_bytes: (estimated_kb as u64) * 1024,
            appdata_size_bytes: 0,
            total_size_bytes: (estimated_kb as u64) * 1024,
            appdata_folders: Vec::new(),
            available_update_version: None,
            winget_id: None,
        });
    }

    list
}

fn index_appdata_directories() -> Vec<IndexedAppDataDir> {
    let mut roots: Vec<(PathBuf, &str)> = Vec::new();
    if let Some(roaming) = dirs::config_dir() {
        roots.push((roaming, "Roaming"));
    }
    if let Some(local) = dirs::data_local_dir() {
        let local_low = local.parent().map(|p| p.join("LocalLow"));
        roots.push((local, "Local"));
        if let Some(ll) = local_low {
            if ll.exists() {
                roots.push((ll, "LocalLow"));
            }
        }
    }
    if let Ok(prog_data) = std::env::var("ProgramData") {
        roots.push((PathBuf::from(prog_data), "ProgramData"));
    }
    if let Some(docs) = dirs::document_dir() {
        roots.push((docs, "Documents"));
    }

    let mut candidates: Vec<(PathBuf, String)> = Vec::new();
    for (root_path, scope) in roots {
        if !root_path.exists() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&root_path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let fname = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase();
                // Skip huge OS/system folders
                if matches!(
                    fname.as_str(),
                    "microsoft"
                        | "windows"
                        | "packages"
                        | "temp"
                        | "cache"
                        | "squirreltemp"
                        | "application data"
                        | "my music"
                        | "my pictures"
                        | "my videos"
                ) {
                    continue;
                }
                candidates.push((p, scope.to_string()));
            }
        }
    }

    candidates
        .into_par_iter()
        .map(|(path, scope)| {
            let name_lower = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let size_bytes = calc_dir_size(&path);
            IndexedAppDataDir {
                name_lower,
                path: path.to_string_lossy().to_string(),
                scope,
                size_bytes,
            }
        })
        .filter(|d| d.size_bytes > 0)
        .collect()
}

const GENERIC_APPDATA_TOKENS: &[&str] = &[
    "google",
    "microsoft",
    "adobe",
    "apple",
    "intel",
    "nvidia",
    "oracle",
    "valve",
    "steam",
    "mozilla",
    "jetbrains",
    "ubisoft",
    "electronic",
    "cloud",
    "code",
    "game",
    "games",
    "gaming",
    "launcher",
    "updater",
    "runtime",
    "driver",
    "helper",
    "service",
];

fn match_appdata_for_program(
    program_name: &str,
    _publisher: &str,
    install_location: &str,
    indexed: &[IndexedAppDataDir],
) -> Vec<AppDataFolder> {
    let mut tokens = normalize_tokens(program_name);
    if let Some(last_seg) = Path::new(install_location).file_name() {
        for t in normalize_tokens(&last_seg.to_string_lossy()) {
            if !tokens.contains(&t) {
                tokens.push(t);
            }
        }
    }

    let specific_tokens: Vec<String> = tokens
        .into_iter()
        .filter(|t| !GENERIC_APPDATA_TOKENS.contains(&t.as_str()))
        .collect();

    let full_name_clean: String = program_name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();

    let mut matched = Vec::new();
    let mut seen_paths = HashSet::new();

    for dir in indexed {
        let dir_clean: String = dir
            .name_lower
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        if dir_clean.len() < 4 || GENERIC_APPDATA_TOKENS.contains(&dir_clean.as_str()) {
            continue;
        }

        let exact_or_contains_full = !full_name_clean.is_empty()
            && (dir_clean == full_name_clean
                || (full_name_clean.len() >= 5 && dir_clean.contains(&full_name_clean)));

        let multi_token_match = if specific_tokens.len() >= 2 {
            // Require at least 2 specific tokens of the program name to appear in the folder name
            specific_tokens
                .iter()
                .filter(|t| dir_clean.contains(t.as_str()))
                .count()
                >= 2
        } else if specific_tokens.len() == 1 {
            let t = &specific_tokens[0];
            t.len() >= 5 && (dir_clean == *t || dir_clean.contains(t.as_str()))
        } else {
            false
        };

        if (exact_or_contains_full || multi_token_match) && seen_paths.insert(dir.path.clone()) {
            matched.push(AppDataFolder {
                path: dir.path.clone(),
                scope: dir.scope.clone(),
                size_bytes: dir.size_bytes,
            });
        }
    }

    matched.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    matched
}

fn discover_portable_programs(
    known_install_dirs: &HashSet<String>,
    extra_dirs: &[String],
) -> Vec<InstalledProgram> {
    let mut search_roots: Vec<PathBuf> = Vec::new();

    for d in extra_dirs {
        let p = PathBuf::from(d);
        if p.exists() && p.is_dir() {
            search_roots.push(p);
        }
    }

    // Common portable app locations on Windows
    let static_candidates = [
        "C:\\Portable",
        "C:\\Portables",
        "C:\\Tools",
        "C:\\Apps",
        "C:\\Games",
        "D:\\Portable",
        "D:\\Portables",
        "D:\\Tools",
        "D:\\Apps",
        "D:\\Programs",
        "D:\\Games",
        "E:\\Portable",
        "E:\\Tools",
        "E:\\Apps",
        "E:\\Games",
    ];
    for c in static_candidates {
        let p = PathBuf::from(c);
        if p.exists() && p.is_dir() {
            search_roots.push(p);
        }
    }

    if let Some(dl) = dirs::download_dir() {
        search_roots.push(dl);
    }
    if let Some(desk) = dirs::desktop_dir() {
        search_roots.push(desk);
    }
    if let Some(local) = dirs::data_local_dir() {
        let progs = local.join("Programs");
        if progs.exists() {
            search_roots.push(progs);
        }
    }

    // Deduplicate roots
    let mut unique_roots = Vec::new();
    let mut seen_roots = HashSet::new();
    for r in search_roots {
        let key = r.to_string_lossy().to_lowercase();
        if seen_roots.insert(key) {
            unique_roots.push(r);
        }
    }

    // Group executables by their immediate parent directory
    let mut folder_exes: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for root in unique_roots {
        for entry in WalkDir::new(&root)
            .max_depth(3)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy().to_lowercase();
                !matches!(
                    name.as_str(),
                    "node_modules" | ".git" | "$recycle.bin" | "system volume information" | "windows"
                ) && !name.contains("redist")
            })
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                != Some(true)
            {
                continue;
            }

            let file_name_lower = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if IGNORED_PORTABLE_EXES.contains(&file_name_lower.as_str()) {
                continue;
            }

            if let Some(parent) = path.parent() {
                let parent_lower = parent
                    .to_string_lossy()
                    .trim_end_matches('\\')
                    .to_lowercase();
                let inside_known = known_install_dirs.iter().any(|k| {
                    parent_lower == *k
                        || parent_lower.starts_with(&format!("{}\\", k))
                });
                if inside_known {
                    continue;
                }
                folder_exes
                    .entry(parent.to_path_buf())
                    .or_default()
                    .push(path.to_path_buf());
            }
        }
    }

    folder_exes
        .into_par_iter()
        .filter_map(|(folder, mut exes)| {
            if exes.is_empty() {
                return None;
            }
            exes.sort_by_key(|p| {
                std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
            });
            // Pick the largest exe in that folder as the primary executable
            let main_exe = exes.last()?.clone();
            let exe_stem = main_exe
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let folder_name = folder
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            // If it's directly inside Downloads or Desktop (shared folder), only measure the exe itself
            let is_shared_root = folder_name.eq_ignore_ascii_case("downloads")
                || folder_name.eq_ignore_ascii_case("desktop")
                || folder_name.eq_ignore_ascii_case("documents");

            let (display_name, install_loc, size_bytes) = if is_shared_root {
                let sz = fs::metadata(&main_exe).map(|m| m.len()).unwrap_or(0);
                (exe_stem, main_exe.to_string_lossy().to_string(), sz)
            } else {
                let sz = calc_dir_size(&folder);
                (
                    if folder_name.len() > 2 {
                        folder_name
                    } else {
                        exe_stem
                    },
                    folder.to_string_lossy().to_string(),
                    sz,
                )
            };

            let id = format!(
                "portable_{}",
                main_exe
                    .to_string_lossy()
                    .to_lowercase()
                    .replace(['\\', ':', ' '], "_")
            );

            Some(InstalledProgram {
                id,
                name: display_name,
                publisher: "Portable".to_string(),
                version: "Portable".to_string(),
                install_date: String::new(),
                install_location: install_loc,
                executable_path: main_exe.to_string_lossy().to_string(),
                display_icon: main_exe.to_string_lossy().to_string(),
                icon_data_url: None,
                uninstall_string: String::new(),
                quiet_uninstall_string: String::new(),
                registry_key_path: String::new(),
                source_type: "Portable".to_string(),
                is_orphaned: false,
                install_size_bytes: size_bytes,
                appdata_size_bytes: 0,
                total_size_bytes: size_bytes,
                appdata_folders: Vec::new(),
                available_update_version: None,
                winget_id: None,
            })
        })
        .collect()
}

pub fn run_full_scan(extra_portable_dirs: Vec<String>) -> ScanResult {
    let start = Instant::now();

    let mut raw_programs = Vec::new();
    raw_programs.extend(read_reg_programs_from_hive(
        HKEY_LOCAL_MACHINE,
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKLM",
    ));
    raw_programs.extend(read_reg_programs_from_hive(
        HKEY_LOCAL_MACHINE,
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKLM",
    ));
    raw_programs.extend(read_reg_programs_from_hive(
        HKEY_CURRENT_USER,
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKCU",
    ));

    // Deduplicate registry entries by lowercase name
    let mut seen_names = HashSet::new();
    let mut programs: Vec<InstalledProgram> = Vec::new();
    for p in raw_programs {
        let key = p.name.to_lowercase();
        if seen_names.insert(key) {
            programs.push(p);
        }
    }

    let known_install_dirs: HashSet<String> = programs
        .iter()
        .filter(|p| !p.install_location.is_empty())
        .map(|p| {
            p.install_location
                .trim_end_matches('\\')
                .to_lowercase()
        })
        .collect();

    // Index AppData folders, discover portable apps & Windows Store apps in parallel
    let ((appdata_index, portables), windows_apps) = rayon::join(
        || {
            rayon::join(
                index_appdata_directories,
                || discover_portable_programs(&known_install_dirs, &extra_portable_dirs),
            )
        },
        read_windows_store_apps,
    );

    programs.extend(portables);
    programs.extend(windows_apps);

    // Compute exact install folder size + detect orphaned registry entries + match AppData in parallel
    programs.par_iter_mut().for_each(|prog| {
        if prog.source_type == "WindowsApp" {
            if !prog.install_location.is_empty() && Path::new(&prog.install_location).exists() {
                prog.install_size_bytes = calc_dir_size(Path::new(&prog.install_location));
            }
            prog.total_size_bytes = prog.install_size_bytes + prog.appdata_size_bytes;
            return;
        }

        if prog.source_type == "Installed" {
            let loc_exists =
                !prog.install_location.is_empty() && Path::new(&prog.install_location).exists();
            let exe_exists =
                !prog.executable_path.is_empty() && Path::new(&prog.executable_path).exists();
            let uninst_exe = clean_exe_path(&prog.uninstall_string);
            let uninst_is_msi = uninst_exe.to_lowercase().contains("msiexec");
            let uninst_exists =
                !uninst_exe.is_empty() && !uninst_is_msi && Path::new(&uninst_exe).exists();

            if loc_exists {
                let disk_size = calc_dir_size(Path::new(&prog.install_location));
                if disk_size > 0 {
                    prog.install_size_bytes = disk_size;
                }
            } else if !exe_exists && !uninst_exists && !uninst_is_msi {
                // Program files were manually deleted while the registry entry remained
                prog.is_orphaned = true;
                prog.install_size_bytes = 0;
            }
        }

        let matched_appdata = match_appdata_for_program(
            &prog.name,
            &prog.publisher,
            &prog.install_location,
            &appdata_index,
        );
        let appdata_total: u64 = matched_appdata.iter().map(|f| f.size_bytes).sum();
        prog.appdata_folders = matched_appdata;
        prog.appdata_size_bytes = appdata_total;
        prog.total_size_bytes = prog.install_size_bytes + prog.appdata_size_bytes;
    });

    // Extract icons sequentially on one thread so Win32 GDI/Shell calls never race
    for prog in &mut programs {
        prog.icon_data_url = crate::icons::extract_icon_data_url(
            &prog.display_icon,
            &prog.executable_path,
            &prog.install_location,
        );
    }

    programs.sort_by(|a, b| b.total_size_bytes.cmp(&a.total_size_bytes));

    let total_installed = programs
        .iter()
        .filter(|p| p.source_type == "Installed")
        .count();
    let total_portable = programs
        .iter()
        .filter(|p| p.source_type == "Portable")
        .count();
    let total_install_bytes: u64 = programs.iter().map(|p| p.install_size_bytes).sum();
    let total_appdata_bytes: u64 = programs.iter().map(|p| p.appdata_size_bytes).sum();

    // Preserve remembered update info from previous cache when program version hasn't changed
    if let Some(prev_cache) = load_cached_scan() {
        let prev_map: HashMap<String, (Option<String>, Option<String>, String)> = prev_cache
            .programs
            .into_iter()
            .filter(|p| p.available_update_version.is_some())
            .map(|p| {
                (
                    p.id,
                    (p.available_update_version, p.winget_id, p.version),
                )
            })
            .collect();

        for prog in &mut programs {
            if let Some((avail, wg_id, old_ver)) = prev_map.get(&prog.id) {
                if prog.version == *old_ver && avail.as_deref() != Some(prog.version.as_str()) {
                    prog.available_update_version = avail.clone();
                    prog.winget_id = wg_id.clone();
                }
            }
        }
    }

    let res = ScanResult {
        programs,
        total_installed,
        total_portable,
        total_install_bytes,
        total_appdata_bytes,
        scan_duration_ms: start.elapsed().as_millis() as u64,
    };
    save_cached_scan(&res);
    res
}

fn get_cache_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("AppManager").join("scan_cache.json"))
}

pub fn load_cached_scan() -> Option<ScanResult> {
    let path = get_cache_path()?;
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<ScanResult>(&raw).ok()
}

pub fn save_cached_scan(res: &ScanResult) {
    let Some(path) = get_cache_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(res) {
        let _ = fs::write(path, json);
    }
}
