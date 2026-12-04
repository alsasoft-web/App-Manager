use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppDataFolder {
    pub path: String,
    pub scope: String, // "Roaming" | "Local" | "LocalLow" | "ProgramData" | "Documents"
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledProgram {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub install_date: String,
    pub install_location: String,
    pub executable_path: String,
    pub display_icon: String,
    pub icon_data_url: Option<String>,
    pub uninstall_string: String,
    pub quiet_uninstall_string: String,
    pub registry_key_path: String,
    pub source_type: String, // "Installed" | "Portable"
    pub is_orphaned: bool,
    pub install_size_bytes: u64,
    pub appdata_size_bytes: u64,
    pub total_size_bytes: u64,
    pub appdata_folders: Vec<AppDataFolder>,
    pub available_update_version: Option<String>,
    pub winget_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub programs: Vec<InstalledProgram>,
    pub total_installed: usize,
    pub total_portable: usize,
    pub total_install_bytes: u64,
    pub total_appdata_bytes: u64,
    pub scan_duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverItem {
    pub id: String,
    pub kind: String, // "File" | "Folder" | "RegistryKey" | "RegistryValue"
    pub path: String,
    pub size_bytes: u64,
    pub program_name: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallOutcome {
    pub program_id: String,
    pub program_name: String,
    pub success: bool,
    pub message: String,
    pub leftovers: Vec<LeftoverItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub name: String,
    pub winget_id: String,
    pub installed_version: String,
    pub available_version: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogApp {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub publisher: String,
    pub version: String,
    pub winget_id: String,
    pub download_url: String,
    pub silent_args: String,
    pub installer_type: String, // "exe" | "msi" | "zip"
    pub estimated_size_mb: u32,
    pub popular: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub app_id: String,
    pub app_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: u64,
    pub status: String, // "downloading" | "completed" | "failed"
    pub file_path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleCreationResult {
    pub output_dir: String,
    pub launcher_cmd_path: String,
    pub launcher_ps1_path: String,
    pub manifest_path: String,
    pub downloaded_count: usize,
    pub winget_fallback_count: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePointInfo {
    pub sequence_number: u32,
    pub description: String,
    pub creation_time: String,
    pub restore_point_type: String,
}
