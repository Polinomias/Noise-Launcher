import { invoke } from "@tauri-apps/api/core";
import type {
  AnnouncementItem,
  CorePingResponse,
  DownloadProgressSnapshot,
  InstanceStatus,
  JavaInstallation,
  LauncherInfo,
  LauncherSettings,
  OfflineProfile,
  SystemInfo,
  UserProfile,
  VersionCatalogItem,
  WhitelistEntry,
} from "@noise/shared-types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

export function extractErrorMessage(err: unknown, fallback: string): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string" && err.trim().length > 0) return err;
  if (err && typeof err === "object" && "message" in err) {
    const msg = (err as { message?: unknown }).message;
    const code = "code" in err ? (err as { code?: unknown }).code : undefined;
    if (typeof msg === "string" && msg.trim().length > 0) {
      return typeof code === "string" && code.length > 0
        ? `[${code}] ${msg}`
        : msg;
    }
  }
  return fallback;
}

export const launcherApi = {
  pingCore(): Promise<CorePingResponse> {
    return invoke<CorePingResponse>("ping_core");
  },

  getLauncherInfo(): Promise<LauncherInfo> {
    return invoke<LauncherInfo>("get_launcher_info");
  },

  getLauncherSettings(): Promise<LauncherSettings> {
    return invoke<LauncherSettings>("get_launcher_settings");
  },

  updateLauncherSettings(
    settings: LauncherSettings,
  ): Promise<LauncherSettings> {
    return invoke<LauncherSettings>("update_launcher_settings", { settings });
  },

  getSystemInfo(): Promise<SystemInfo> {
    return invoke<SystemInfo>("get_system_info");
  },

  getDownloadStatus(): Promise<DownloadProgressSnapshot> {
    return invoke<DownloadProgressSnapshot>("get_download_status");
  },

  cancelDownload(taskId: string): Promise<boolean> {
    return invoke<boolean>("cancel_download", { taskId });
  },

  stopMinecraft(instanceId: string): Promise<boolean> {
    return invoke<boolean>("stop_minecraft", { instanceId });
  },

  getUserProfile(): Promise<UserProfile | null> {
    return invoke<UserProfile | null>("get_user_profile");
  },

  checkWamAvailable(): Promise<boolean> {
    return invoke<boolean>("check_wam_available");
  },

  loginMicrosoft(): Promise<UserProfile> {
    return invoke<UserProfile>("login_microsoft");
  },

  loginOffline(
    username: string,
    localSkinPath: string | null = null,
  ): Promise<UserProfile> {
    return invoke<UserProfile>("login_offline", { username, localSkinPath });
  },

  listOfflineProfiles(): Promise<OfflineProfile[]> {
    return invoke<OfflineProfile[]>("list_offline_profiles");
  },

  selectOfflineProfile(id: string): Promise<UserProfile> {
    return invoke<UserProfile>("select_offline_profile", { id });
  },

  deleteOfflineProfile(id: string): Promise<boolean> {
    return invoke<boolean>("delete_offline_profile", { id });
  },

  listWhitelist(): Promise<WhitelistEntry[]> {
    return invoke<WhitelistEntry[]>("list_whitelist");
  },

  addWhitelistUser(
    username: string,
    notes: string | null = null,
  ): Promise<WhitelistEntry> {
    return invoke<WhitelistEntry>("add_whitelist_user", { username, notes });
  },

  removeWhitelistUser(id: string): Promise<boolean> {
    return invoke<boolean>("remove_whitelist_user", { id });
  },

  logout(): Promise<void> {
    return invoke<void>("logout");
  },

  detectJava(): Promise<JavaInstallation[]> {
    return invoke<JavaInstallation[]>("detect_java");
  },

  getInstanceStatus(instanceId?: string): Promise<InstanceStatus> {
    return invoke<InstanceStatus>("get_instance_status", { instanceId });
  },

  installVersion(instanceId?: string): Promise<InstanceStatus> {
    return invoke<InstanceStatus>("install_version", { instanceId });
  },

  syncLocalMods(
    sourceDir: string,
    instanceId?: string,
  ): Promise<InstanceStatus> {
    return invoke<InstanceStatus>("sync_local_mods", {
      sourceDir,
      instanceId,
    });
  },

  launchMinecraft(instanceId?: string): Promise<number | null> {
    return invoke<number | null>("launch_minecraft", { instanceId });
  },

  getVersionCatalog(): Promise<VersionCatalogItem[]> {
    return invoke<VersionCatalogItem[]>("get_version_catalog");
  },

  createVersionItem(item: VersionCatalogItem): Promise<VersionCatalogItem[]> {
    return invoke<VersionCatalogItem[]>("create_version_item", { item });
  },

  updateVersionMetadata(
    item: VersionCatalogItem,
  ): Promise<VersionCatalogItem[]> {
    return invoke<VersionCatalogItem[]>("update_version_metadata", { item });
  },

  deleteVersionItem(id: string): Promise<VersionCatalogItem[]> {
    return invoke<VersionCatalogItem[]>("delete_version_item", { id });
  },

  getAnnouncements(): Promise<AnnouncementItem[]> {
    return invoke<AnnouncementItem[]>("get_announcements");
  },

  createAnnouncement(
    title: string,
    body: string,
    pinned = true,
  ): Promise<AnnouncementItem[]> {
    return invoke<AnnouncementItem[]>("create_announcement", {
      title,
      body,
      pinned,
    });
  },

  checkLauncherUpdates(backendUrl?: string): Promise<LauncherUpdateInfo> {
    return invoke<LauncherUpdateInfo>("check_launcher_updates", {
      backendUrl,
    });
  },

  installLauncherUpdate(backendUrl?: string): Promise<void> {
    return invoke<void>("install_launcher_update", {
      backendUrl,
    });
  },
};

export interface LauncherUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  channel: string;
  releaseNotes: string;
  installerUrl: string;
  signature: string;
  mandatory: boolean;
}

export interface LauncherUpdateProgressEvent {
  downloadedBytes: number;
  totalBytes: number | null;
  percent: number;
  phase: "downloading" | "installing" | string;
}
