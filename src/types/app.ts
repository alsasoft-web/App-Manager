export interface AppDataFolder {
  path: string;
  scope: string;
  sizeBytes: number;
}

export interface InstalledProgram {
  id: string;
  name: string;
  publisher: string;
  version: string;
  installDate: string;
  installLocation: string;
  executablePath: string;
  displayIcon: string;
  iconDataUrl: string | null;
  uninstallString: string;
  quietUninstallString: string;
  registryKeyPath: string;
  sourceType: "Installed" | "Portable" | string;
  isOrphaned: boolean;
  installSizeBytes: number;
  appdataSizeBytes: number;
  totalSizeBytes: number;
  appdataFolders: AppDataFolder[];
  availableUpdateVersion: string | null;
  wingetId: string | null;
}

export interface ScanResult {
  programs: InstalledProgram[];
  totalInstalled: number;
  totalPortable: number;
  totalInstallBytes: number;
  totalAppdataBytes: number;
  scanDurationMs: number;
}

export interface LeftoverItem {
  id: string;
  kind: "File" | "Folder" | "RegistryKey" | "RegistryValue" | string;
  path: string;
  sizeBytes: number;
  programName: string;
  selected: boolean;
}

export interface UninstallOutcome {
  programId: string;
  programName: string;
  success: boolean;
  message: string;
  leftovers: LeftoverItem[];
}

export interface UpdateInfo {
  name: string;
  wingetId: string;
  installedVersion: string;
  availableVersion: string;
  source: string;
}

export interface CatalogApp {
  id: string;
  name: string;
  category: string;
  description: string;
  publisher: string;
  version: string;
  wingetId: string;
  downloadUrl: string;
  silentArgs: string;
  installerType: string;
  estimatedSizeMb: number;
  popular: boolean;
}

export interface DownloadProgressEvent {
  appId: string;
  appName: string;
  downloadedBytes: number;
  totalBytes: number;
  speedBytesPerSec: number;
  status: "downloading" | "completed" | "failed" | string;
  filePath: string | null;
  error: string | null;
}

export interface BundleCreationResult {
  outputDir: string;
  launcherCmdPath: string;
  launcherPs1Path: string;
  manifestPath: string;
  downloadedCount: number;
  wingetFallbackCount: number;
  errors: string[];
}

export interface RestorePointInfo {
  sequenceNumber: number;
  description: string;
  creationTime: string;
  restorePointType: string;
}
