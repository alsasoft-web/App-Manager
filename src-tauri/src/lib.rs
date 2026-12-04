mod downloader;
mod icons;
mod models;
mod scanner;
mod uninstaller;
mod updater;

use models::{
    BundleCreationResult, CatalogApp, InstalledProgram, LeftoverItem, RestorePointInfo,
    ScanResult, UninstallOutcome, UpdateInfo,
};
use std::process::Command;
use tauri::{AppHandle, Manager};

#[tauri::command]
async fn scan_programs(extra_portable_dirs: Vec<String>) -> Result<ScanResult, String> {
    tokio::task::spawn_blocking(move || scanner::run_full_scan(extra_portable_dirs))
        .await
        .map_err(|e| format!("Scan task failed: {}", e))
}

#[tauri::command]
async fn get_cached_scan() -> Option<ScanResult> {
    tokio::task::spawn_blocking(scanner::load_cached_scan)
        .await
        .ok()
        .flatten()
}

#[tauri::command]
async fn save_scan_cache_cmd(scan_result: ScanResult) -> Result<(), String> {
    tokio::task::spawn_blocking(move || scanner::save_cached_scan(&scan_result))
        .await
        .map_err(|e| format!("Save cache failed: {}", e))
}

#[tauri::command]
async fn detect_program_updates() -> Result<Vec<UpdateInfo>, String> {
    tokio::task::spawn_blocking(updater::detect_updates)
        .await
        .map_err(|e| format!("Update check task failed: {}", e))?
}

#[tauri::command]
async fn upgrade_program(winget_id: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || updater::run_winget_upgrade(&winget_id))
        .await
        .map_err(|e| format!("Upgrade task failed: {}", e))?
}

#[tauri::command]
async fn create_system_restore_point(description: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || uninstaller::create_restore_point(&description))
        .await
        .map_err(|e| format!("Restore point task failed: {}", e))?
}

#[tauri::command]
async fn list_restore_points_cmd() -> Result<Vec<RestorePointInfo>, String> {
    tokio::task::spawn_blocking(uninstaller::list_restore_points)
        .await
        .map_err(|e| format!("List restore points task failed: {}", e))?
}

#[tauri::command]
async fn trigger_system_restore_cmd(sequence_number: u32) -> Result<String, String> {
    tokio::task::spawn_blocking(move || uninstaller::trigger_system_restore(sequence_number))
        .await
        .map_err(|e| format!("Trigger restore task failed: {}", e))?
}

#[tauri::command]
async fn batch_uninstall_programs(
    programs: Vec<InstalledProgram>,
) -> Result<Vec<UninstallOutcome>, String> {
    tokio::task::spawn_blocking(move || {
        programs
            .iter()
            .map(uninstaller::run_program_uninstaller)
            .collect()
    })
    .await
    .map_err(|e| format!("Batch uninstall task failed: {}", e))
}

#[tauri::command]
async fn scan_program_leftovers(program: InstalledProgram) -> Result<Vec<LeftoverItem>, String> {
    tokio::task::spawn_blocking(move || uninstaller::scan_leftovers_for_program(&program))
        .await
        .map_err(|e| format!("Leftover scan failed: {}", e))
}

#[tauri::command]
async fn remove_leftovers_cmd(items: Vec<LeftoverItem>) -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(move || uninstaller::remove_leftovers(items))
        .await
        .map_err(|e| format!("Leftover removal failed: {}", e))?
}

#[tauri::command]
fn get_app_catalog() -> Vec<CatalogApp> {
    downloader::get_builtin_catalog()
}

#[tauri::command]
async fn search_winget_apps(query: String) -> Result<Vec<CatalogApp>, String> {
    tokio::task::spawn_blocking(move || downloader::search_winget_catalog(&query))
        .await
        .map_err(|e| format!("Catalog search failed: {}", e))?
}

#[tauri::command]
async fn download_selected_apps(
    apps: Vec<CatalogApp>,
    dest_dir: String,
    handle: AppHandle,
) -> Result<Vec<String>, String> {
    let results = downloader::download_apps_concurrently(apps, dest_dir, handle).await?;
    let mut summary = Vec::new();
    for (id, res) in results {
        match res {
            Ok(p) => summary.push(format!("{}: {}", id, p.to_string_lossy())),
            Err(e) => summary.push(format!("{}: FAILED ({})", id, e)),
        }
    }
    Ok(summary)
}

#[tauri::command]
async fn create_bundle_installer_cmd(
    apps: Vec<CatalogApp>,
    output_dir: String,
    download_offline: bool,
    handle: AppHandle,
) -> Result<BundleCreationResult, String> {
    downloader::create_bundle_installer(apps, output_dir, download_offline, handle).await
}

#[tauri::command]
fn open_path_in_explorer(path: String) -> Result<(), String> {
    Command::new("explorer")
        .arg(&path)
        .spawn()
        .map_err(|e| format!("Failed to open Explorer: {}", e))?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            scan_programs,
            get_cached_scan,
            save_scan_cache_cmd,
            detect_program_updates,
            upgrade_program,
            create_system_restore_point,
            list_restore_points_cmd,
            trigger_system_restore_cmd,
            batch_uninstall_programs,
            scan_program_leftovers,
            remove_leftovers_cmd,
            get_app_catalog,
            search_winget_apps,
            download_selected_apps,
            create_bundle_installer_cmd,
            open_path_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
