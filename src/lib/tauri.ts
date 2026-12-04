import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  BundleCreationResult,
  CatalogApp,
  DownloadProgressEvent,
  InstalledProgram,
  LeftoverItem,
  RestorePointInfo,
  ScanResult,
  UninstallOutcome,
  UpdateInfo,
} from "@/types/app";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, i);
  return `${value >= 100 || i === 0 ? value.toFixed(0) : value.toFixed(2)} ${units[i]}`;
}

export async function scanPrograms(extraPortableDirs: string[]): Promise<ScanResult> {
  return invoke<ScanResult>("scan_programs", { extraPortableDirs });
}

export async function getCachedScan(): Promise<ScanResult | null> {
  return invoke<ScanResult | null>("get_cached_scan");
}

export async function saveScanCache(scanResult: ScanResult): Promise<void> {
  return invoke<void>("save_scan_cache_cmd", { scanResult });
}

export async function detectProgramUpdates(): Promise<UpdateInfo[]> {
  return invoke<UpdateInfo[]>("detect_program_updates");
}

export async function upgradeProgram(wingetId: string): Promise<string> {
  return invoke<string>("upgrade_program", { wingetId });
}

export async function createSystemRestorePoint(description: string): Promise<string> {
  return invoke<string>("create_system_restore_point", { description });
}

export async function listRestorePoints(): Promise<RestorePointInfo[]> {
  return invoke<RestorePointInfo[]>("list_restore_points_cmd");
}

export async function triggerSystemRestore(sequenceNumber: number): Promise<string> {
  return invoke<string>("trigger_system_restore_cmd", { sequenceNumber });
}

export async function batchUninstallPrograms(
  programs: InstalledProgram[]
): Promise<UninstallOutcome[]> {
  return invoke<UninstallOutcome[]>("batch_uninstall_programs", { programs });
}

export async function scanProgramLeftovers(program: InstalledProgram): Promise<LeftoverItem[]> {
  return invoke<LeftoverItem[]>("scan_program_leftovers", { program });
}

export async function removeLeftovers(items: LeftoverItem[]): Promise<string[]> {
  return invoke<string[]>("remove_leftovers_cmd", { items });
}

export async function getAppCatalog(): Promise<CatalogApp[]> {
  return invoke<CatalogApp[]>("get_app_catalog");
}

export async function searchWingetApps(query: string): Promise<CatalogApp[]> {
  return invoke<CatalogApp[]>("search_winget_apps", { query });
}

export async function downloadSelectedApps(
  apps: CatalogApp[],
  destDir: string
): Promise<string[]> {
  return invoke<string[]>("download_selected_apps", { apps, destDir });
}

export async function createBundleInstaller(
  apps: CatalogApp[],
  outputDir: string,
  downloadOffline: boolean
): Promise<BundleCreationResult> {
  return invoke<BundleCreationResult>("create_bundle_installer_cmd", {
    apps,
    outputDir,
    downloadOffline,
  });
}

export async function openPathInExplorer(path: string): Promise<void> {
  return invoke<void>("open_path_in_explorer", { path });
}

export async function pickFolderDialog(title: string): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title,
  });
  return typeof selected === "string" ? selected : null;
}

export async function onDownloadProgress(
  callback: (event: DownloadProgressEvent) => void
): Promise<UnlistenFn> {
  return listen<DownloadProgressEvent>("download-progress", (e) => callback(e.payload));
}
