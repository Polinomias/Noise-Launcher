import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type {
  CorePingResponse,
  LauncherInfo,
  LauncherSettings,
  SystemInfo,
  UserProfile,
} from "@noise/shared-types";
import {
  extractErrorMessage,
  isTauriRuntime,
  launcherApi,
  type LauncherUpdateInfo,
  type LauncherUpdateProgressEvent,
} from "@/services/tauri";

export type NavSection =
  | "home"
  | "play"
  | "versions"
  | "profile"
  | "whitelist"
  | "downloads"
  | "settings";

export interface LauncherCoreState {
  isDesktopRuntime: boolean;
  loading: boolean;
  error: string | null;
  info: LauncherInfo | null;
  settings: LauncherSettings | null;
  systemInfo: SystemInfo | null;
  lastPing: CorePingResponse | null;
  activeProfile: UserProfile | null;
  launcherUpdate: LauncherUpdateInfo | null;
  checkingUpdate: boolean;
  installingUpdate: boolean;
  updateProgress: LauncherUpdateProgressEvent | null;
  updateError: string | null;
  dismissedUpdateVersion: string | null;
  setActiveProfile: (profile: UserProfile | null) => void;
  refresh: () => Promise<void>;
  refreshProfile: () => Promise<void>;
  saveSettings: (next: LauncherSettings) => Promise<boolean>;
  checkForUpdates: (silent?: boolean) => Promise<LauncherUpdateInfo | null>;
  installLauncherUpdate: () => Promise<void>;
  dismissUpdatePrompt: () => void;
}

export function useLauncherCore(): LauncherCoreState {
  const isDesktopRuntime = isTauriRuntime();
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<LauncherInfo | null>(null);
  const [settings, setSettings] = useState<LauncherSettings | null>(null);
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [lastPing, setLastPing] = useState<CorePingResponse | null>(null);
  const [activeProfile, setActiveProfile] = useState<UserProfile | null>(null);

  const [launcherUpdate, setLauncherUpdate] =
    useState<LauncherUpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateProgress, setUpdateProgress] =
    useState<LauncherUpdateProgressEvent | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [dismissedUpdateVersion, setDismissedUpdateVersion] = useState<
    string | null
  >(null);
  const startupCheckedRef = useRef(false);

  const refreshProfile = useCallback(async () => {
    if (!isDesktopRuntime) return;
    try {
      const profile = await launcherApi.getUserProfile();
      setActiveProfile(profile);
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to load user profile."));
    }
  }, [isDesktopRuntime]);

  const refresh = useCallback(async () => {
    if (!isDesktopRuntime) {
      setLoading(false);
      setError(
        "Running in browser preview mode. Launch via Tauri (`pnpm tauri:dev`) to connect to the Rust core.",
      );
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const [pingRes, infoRes, settingsRes, sysRes, profileRes] =
        await Promise.all([
          launcherApi.pingCore(),
          launcherApi.getLauncherInfo(),
          launcherApi.getLauncherSettings(),
          launcherApi.getSystemInfo(),
          launcherApi.getUserProfile(),
        ]);
      setLastPing(pingRes);
      setInfo(infoRes);
      setSettings(settingsRes);
      setSystemInfo(sysRes);
      setActiveProfile(profileRes);
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to query Rust core."));
    } finally {
      setLoading(false);
    }
  }, [isDesktopRuntime]);

  const saveSettings = useCallback(
    async (next: LauncherSettings): Promise<boolean> => {
      if (!isDesktopRuntime) {
        setError("Cannot save settings outside the Tauri desktop runtime.");
        return false;
      }
      setError(null);
      try {
        const updated = await launcherApi.updateLauncherSettings(next);
        setSettings(updated);
        return true;
      } catch (err) {
        setError(extractErrorMessage(err, "Failed to save settings."));
        return false;
      }
    },
    [isDesktopRuntime],
  );

  const checkForUpdates = useCallback(
    async (silent = false): Promise<LauncherUpdateInfo | null> => {
      if (!isDesktopRuntime) return null;
      setCheckingUpdate(true);
      if (!silent) {
        setUpdateError(null);
      }
      try {
        const result = await launcherApi.checkLauncherUpdates();
        setLauncherUpdate(result);
        if (result.updateAvailable && !silent) {
          setDismissedUpdateVersion(null);
        }
        return result;
      } catch (err) {
        if (!silent) {
          setUpdateError(
            extractErrorMessage(
              err,
              "No se pudo verificar si hay actualizaciones.",
            ),
          );
        }
        return null;
      } finally {
        setCheckingUpdate(false);
      }
    },
    [isDesktopRuntime],
  );

  const installLauncherUpdate = useCallback(async () => {
    if (!isDesktopRuntime) return;
    setInstallingUpdate(true);
    setUpdateError(null);
    setUpdateProgress({
      downloadedBytes: 0,
      totalBytes: null,
      percent: 0,
      phase: "downloading",
    });
    try {
      await launcherApi.installLauncherUpdate();
    } catch (err) {
      setInstallingUpdate(false);
      setUpdateError(
        extractErrorMessage(
          err,
          "No se pudo descargar o instalar la actualización.",
        ),
      );
    }
  }, [isDesktopRuntime]);

  const dismissUpdatePrompt = useCallback(() => {
    if (launcherUpdate?.latestVersion) {
      setDismissedUpdateVersion(launcherUpdate.latestVersion);
    }
  }, [launcherUpdate?.latestVersion]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (!isDesktopRuntime) return;
    let unlisten: (() => void) | undefined;
    void listen<LauncherUpdateProgressEvent>("updater://progress", (event) => {
      setUpdateProgress(event.payload);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [isDesktopRuntime]);

  useEffect(() => {
    if (
      !isDesktopRuntime ||
      !settings?.autoUpdate ||
      startupCheckedRef.current
    ) {
      return;
    }
    startupCheckedRef.current = true;
    void checkForUpdates(true);
  }, [isDesktopRuntime, settings?.autoUpdate, checkForUpdates]);

  return {
    isDesktopRuntime,
    loading,
    error,
    info,
    settings,
    systemInfo,
    lastPing,
    activeProfile,
    launcherUpdate,
    checkingUpdate,
    installingUpdate,
    updateProgress,
    updateError,
    dismissedUpdateVersion,
    setActiveProfile,
    refresh,
    refreshProfile,
    saveSettings,
    checkForUpdates,
    installLauncherUpdate,
    dismissUpdatePrompt,
  };
}
