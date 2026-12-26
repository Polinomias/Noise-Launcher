/**
 * Shared TypeScript contracts for Noise Launcher ecosystem.
 * Kept in sync with Rust DTOs in `apps/desktop/src-tauri/src/`.
 */

export type ModLoaderType = "vanilla" | "forge" | "fabric" | "neoforge";

export type AccountType = "premium" | "offline";

export type InstallationState =
  | "not_installed"
  | "downloading"
  | "installing"
  | "verifying"
  | "ready"
  | "updating"
  | "launching"
  | "running"
  | "error";

export type UpdateChannel = "stable" | "beta" | "development";

export interface LauncherInfo {
  name: string;
  version: string;
  platform: string;
  arch: string;
  configDir: string;
  dataDir: string;
  instancesDir: string;
  logsDir: string;
}

export interface LauncherSettings {
  maxRamMb: number;
  minRamMb: number;
  javaPath: string | null;
  gameDir: string;
  resolutionWidth: number;
  resolutionHeight: number;
  fullscreen: boolean;
  downloadConcurrency: number;
  language: string;
  autoUpdate: boolean;
  updateChannel: UpdateChannel;
  closeLauncherOnLaunch: boolean;
}

export interface UserProfile {
  id: string;
  username: string;
  uuid: string;
  accountType: AccountType;
  avatarUrl: string | null;
  capeUrl: string | null;
  entitlementVerified: boolean;
  invitationNote: string | null;
  whitelisted?: boolean;
}

export interface OfflineProfile {
  id: string;
  username: string;
  localSkinPath: string | null;
  createdAt: string;
}

export interface WhitelistEntry {
  id: string;
  username: string;
  notes: string | null;
  addedBy: string;
  createdAt: string;
}

export interface ModpackSummary {
  id: string;
  name: string;
  version: string;
  minecraftVersion: string;
  loaderType: ModLoaderType;
  loaderVersion: string;
  requiredJavaMajor: number;
  description: string;
  thumbnailUrl: string | null;
  publishedAt: string;
  changelog: string;
  totalSizeBytes: number;
  status: InstallationState;
}

export interface JavaInstallation {
  path: string;
  majorVersion: number;
  rawVersion: string;
  vendor: string | null;
}

export interface InstanceStatus {
  instanceId: string;
  mcVersion: string;
  forgeVersion: string;
  installed: boolean;
  running: boolean;
  instanceDir: string;
  modsCount: number;
}

export interface VersionCatalogItem {
  id: string;
  title: string;
  description: string;
  bannerUrl: string | null;
  iconUrl: string | null;
  modsSourceDir: string | null;
  mcVersion: string;
  loaderType: ModLoaderType;
  loaderVersion: string;
}

export interface AnnouncementItem {
  id: string;
  title: string;
  body: string;
  pinned: boolean;
  publishedAt: string;
}

export interface InstallProgressEvent {
  instanceId: string;
  stage: string;
  message: string;
  current: number;
  total: number;
}

export interface CorePingResponse {
  status: "ok";
  timestamp: string;
  uptimeMs: number;
}

export interface SystemInfo {
  osName: string;
  osVersion: string;
  arch: string;
  cpuCount: number;
  totalMemoryMb: number;
  availableMemoryMb: number;
}

export type DownloadTaskState =
  | "queued"
  | "downloading"
  | "verifying"
  | "completed"
  | "cancelled"
  | "failed";

export interface DownloadTaskStatus {
  id: string;
  label: string;
  url: string;
  state: DownloadTaskState;
  downloadedBytes: number;
  totalBytes: number | null;
  speedBytesPerSec: number;
  error: string | null;
}

export interface DownloadProgressSnapshot {
  activeCount: number;
  queuedCount: number;
  totalBytesDownloaded: number;
  totalBytesRemaining: number | null;
  aggregateSpeedBytesPerSec: number;
  tasks: DownloadTaskStatus[];
}

export type ProcessState = "starting" | "running" | "exited" | "crashed" | "stopped";

export interface ProcessStatusEvent {
  instanceId: string;
  pid: number | null;
  state: ProcessState;
  exitCode: number | null;
  message: string | null;
}
