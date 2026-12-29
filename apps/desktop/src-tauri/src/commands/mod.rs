use chrono::Utc;
use serde::Serialize;
use sysinfo::System;
use tauri::{AppHandle, Emitter, State};
use tracing::info;

use crate::auth::offline::OfflineProfile;
use crate::auth::whitelist::{resolve_backend_url, WhitelistEntry};
use crate::auth::{offline_to_user_profile, resolve_ms_client_id, UserProfile};
use crate::config::LauncherSettings;
use crate::downloads::DownloadProgressSnapshot;
use crate::error::{CommandError, LauncherError};
use crate::fs::validate_instance_id;
use crate::minecraft::java::{detect_java_installations, JavaInstallation};
use crate::minecraft::{InstanceStatus, DEFAULT_INSTANCE_ID};
use crate::state::AppState;
use crate::updater::{
    check_for_launcher_update, download_and_install_launcher_update, LauncherUpdateInfo,
};
use crate::versions::{
    create_version_catalog_item, delete_version_catalog_item, load_announcements,
    load_version_catalog_with_remote, publish_announcement, update_version_catalog_item,
    AnnouncementItem, ModpackManifest, VersionCatalogItem,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorePingResponse {
    pub status: &'static str,
    pub timestamp: String,
    pub uptime_ms: u128,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub platform: &'static str,
    pub arch: &'static str,
    pub config_dir: String,
    pub data_dir: String,
    pub instances_dir: String,
    pub logs_dir: String,
}

#[tauri::command]
pub async fn ping_core(state: State<'_, AppState>) -> Result<CorePingResponse, CommandError> {
    Ok(CorePingResponse {
        status: "ok",
        timestamp: Utc::now().to_rfc3339(),
        uptime_ms: state.uptime_ms(),
    })
}

#[tauri::command]
pub async fn get_launcher_info(state: State<'_, AppState>) -> Result<LauncherInfo, CommandError> {
    let paths = state.paths();
    Ok(LauncherInfo {
        name: "Noise Launcher",
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        config_dir: paths.config_dir.to_string_lossy().into_owned(),
        data_dir: paths.data_dir.to_string_lossy().into_owned(),
        instances_dir: paths.instances_dir.to_string_lossy().into_owned(),
        logs_dir: paths.logs_dir.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub async fn get_launcher_settings(
    state: State<'_, AppState>,
) -> Result<LauncherSettings, CommandError> {
    Ok(state.get_settings().await)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub os_name: String,
    pub os_version: String,
    pub arch: &'static str,
    pub cpu_count: usize,
    pub total_memory_mb: u64,
    pub available_memory_mb: u64,
}

#[tauri::command]
pub async fn get_system_info() -> Result<SystemInfo, CommandError> {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());

    Ok(SystemInfo {
        os_name: System::name().unwrap_or_else(|| std::env::consts::OS.to_string()),
        os_version: System::os_version().unwrap_or_else(|| "unknown".to_string()),
        arch: std::env::consts::ARCH,
        cpu_count: sys.cpus().len(),
        total_memory_mb: sys.total_memory() / (1024 * 1024),
        available_memory_mb: sys.available_memory() / (1024 * 1024),
    })
}

#[tauri::command]
pub async fn get_download_status(
    state: State<'_, AppState>,
) -> Result<DownloadProgressSnapshot, CommandError> {
    Ok(state.downloads().snapshot().await)
}

#[tauri::command]
pub async fn cancel_download(
    state: State<'_, AppState>,
    task_id: String,
) -> Result<bool, CommandError> {
    if task_id.trim().is_empty() {
        return Err(LauncherError::Validation("taskId cannot be empty".into()).into());
    }
    let cancelled = state.downloads().cancel(&task_id).await?;
    Ok(cancelled)
}

#[tauri::command]
pub async fn stop_minecraft(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<bool, CommandError> {
    validate_instance_id(&instance_id)?;
    let stopped = state.processes().stop_instance(&instance_id).await?;
    Ok(stopped)
}

#[tauri::command]
pub async fn get_user_profile(
    state: State<'_, AppState>,
) -> Result<Option<UserProfile>, CommandError> {
    Ok(state.auth().get_active_profile().await?)
}

#[tauri::command]
pub async fn check_wam_available(state: State<'_, AppState>) -> Result<bool, CommandError> {
    Ok(state.auth().check_wam_available().await?)
}

#[tauri::command]
pub async fn login_microsoft(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
) -> Result<UserProfile, CommandError> {
    let client_id = resolve_ms_client_id();

    #[cfg(windows)]
    let parent_hwnd = window.hwnd().ok().map(|h| h.0 as i64);
    #[cfg(not(windows))]
    let parent_hwnd: Option<i64> = {
        let _ = &window;
        None
    };

    let profile = state.auth().login_microsoft(&client_id, parent_hwnd).await?;
    info!(username = %profile.username, "Microsoft Premium login succeeded");
    Ok(profile)
}

#[tauri::command]
pub async fn login_offline(
    state: State<'_, AppState>,
    username: String,
    local_skin_path: Option<String>,
) -> Result<UserProfile, CommandError> {
    let (allowed, note) = state.auth().check_whitelist_access(&username).await;
    let created = state
        .auth()
        .offline_store()
        .create(&username, local_skin_path)
        .await?;
    info!(username = %created.username, "Created offline profile");
    Ok(offline_to_user_profile(created, note, allowed))
}

#[tauri::command]
pub async fn list_offline_profiles(
    state: State<'_, AppState>,
) -> Result<Vec<OfflineProfile>, CommandError> {
    let (_, profiles) = state.auth().offline_store().list().await?;
    Ok(profiles)
}

#[tauri::command]
pub async fn select_offline_profile(
    state: State<'_, AppState>,
    id: String,
) -> Result<UserProfile, CommandError> {
    let selected = state.auth().offline_store().select(&id).await?;
    let (allowed, note) = state
        .auth()
        .check_whitelist_access(&selected.username)
        .await;
    Ok(offline_to_user_profile(selected, note, allowed))
}

#[tauri::command]
pub async fn list_whitelist(
    state: State<'_, AppState>,
) -> Result<Vec<WhitelistEntry>, CommandError> {
    Ok(state
        .auth()
        .whitelist()
        .list_remote_or_local(state.auth().http())
        .await?)
}

#[tauri::command]
pub async fn add_whitelist_user(
    state: State<'_, AppState>,
    username: String,
    notes: Option<String>,
) -> Result<WhitelistEntry, CommandError> {
    let actor = state
        .auth()
        .get_active_profile()
        .await?
        .map(|p| p.username)
        .unwrap_or_default();
    Ok(state
        .auth()
        .whitelist()
        .add_remote_or_local(state.auth().http(), &actor, &username, notes)
        .await?)
}

#[tauri::command]
pub async fn remove_whitelist_user(
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, CommandError> {
    let actor = state
        .auth()
        .get_active_profile()
        .await?
        .map(|p| p.username)
        .unwrap_or_default();
    Ok(state
        .auth()
        .whitelist()
        .remove_remote_or_local(state.auth().http(), &actor, &id)
        .await?)
}

#[tauri::command]
pub async fn delete_offline_profile(
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, CommandError> {
    Ok(state.auth().offline_store().delete(&id).await?)
}

#[tauri::command]
pub async fn logout(state: State<'_, AppState>) -> Result<(), CommandError> {
    let client_id = Some(resolve_ms_client_id());
    state.auth().logout_premium(client_id.as_deref()).await?;
    info!("Logged out of Microsoft session");
    Ok(())
}

#[tauri::command]
pub async fn detect_java() -> Result<Vec<JavaInstallation>, CommandError> {
    Ok(detect_java_installations().await)
}

#[tauri::command]
pub async fn get_instance_status(
    state: State<'_, AppState>,
    instance_id: Option<String>,
) -> Result<InstanceStatus, CommandError> {
    let id = instance_id.unwrap_or_else(|| DEFAULT_INSTANCE_ID.to_string());
    Ok(state
        .minecraft()
        .get_instance_status(&id, state.processes())
        .await?)
}

const DEFAULT_REMOTE_MODPACK_ZIP_URL: &str =
    "https://github.com/Polinomias/Noise-Launcher/releases/download/modpack-1.0.1/mods.zip";
const DEFAULT_REMOTE_MODPACK_ZIP_SHA256: &str =
    "8345c20f6aedd8c7adad47429a467499b6a3f913f5d27169d40ddf41c8b8af47";

async fn ensure_instance_mods(
    app: &tauri::AppHandle,
    state: &AppState,
    id: &str,
) -> Result<(), LauncherError> {
    let mut synced_local = false;
    if let Ok(catalog) =
        load_version_catalog_with_remote(state.auth().http(), &state.paths().config_dir).await
    {
        if let Some(source) = catalog
            .into_iter()
            .find(|v| v.id == id)
            .and_then(|v| v.mods_source_dir)
        {
            let src_path = std::path::PathBuf::from(source);
            if src_path.is_dir() {
                let app_mods = app.clone();
                let _ = state
                    .minecraft()
                    .sync_local_mods(id, &src_path, move |evt| {
                        let _ = app_mods.emit("install://progress", evt);
                    })
                    .await?;
                synced_local = true;
            }
        }
    }

    if !synced_local {
        let app_mods = app.clone();
        let _ = state
            .minecraft()
            .sync_remote_mods_zip(
                id,
                DEFAULT_REMOTE_MODPACK_ZIP_URL,
                Some(DEFAULT_REMOTE_MODPACK_ZIP_SHA256),
                state.downloads(),
                move |evt| {
                    let _ = app_mods.emit("install://progress", evt);
                },
            )
            .await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn install_version(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    instance_id: Option<String>,
) -> Result<InstanceStatus, CommandError> {
    let id = instance_id.unwrap_or_else(|| DEFAULT_INSTANCE_ID.to_string());
    let settings = state.get_settings().await;
    let app_handle = app.clone();
    state
        .minecraft()
        .install_forge_1201(&id, &settings, state.downloads(), move |evt| {
            let _ = app_handle.emit("install://progress", evt);
        })
        .await?;

    ensure_instance_mods(&app, &state, &id).await?;

    Ok(state
        .minecraft()
        .get_instance_status(&id, state.processes())
        .await?)
}

#[tauri::command]
pub async fn sync_local_mods(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    instance_id: Option<String>,
    source_dir: String,
) -> Result<InstanceStatus, CommandError> {
    let id = instance_id.unwrap_or_else(|| DEFAULT_INSTANCE_ID.to_string());
    let app_handle = app.clone();
    state
        .minecraft()
        .sync_local_mods(&id, std::path::Path::new(&source_dir), move |evt| {
            let _ = app_handle.emit("install://progress", evt);
        })
        .await?;

    Ok(state
        .minecraft()
        .get_instance_status(&id, state.processes())
        .await?)
}

#[tauri::command]
pub async fn launch_minecraft(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    instance_id: Option<String>,
) -> Result<Option<u32>, CommandError> {
    let id = instance_id.unwrap_or_else(|| DEFAULT_INSTANCE_ID.to_string());
    let profile = state
        .auth()
        .get_active_profile()
        .await?
        .ok_or_else(|| {
            LauncherError::Validation(
                "No active profile. Sign in with Microsoft or create an Offline profile first."
                    .into(),
            )
        })?;

    let settings = state.get_settings().await;
    let premium_token = if profile.account_type == "premium" {
        let client_id = resolve_ms_client_id();
        Some(
            state
                .auth()
                .get_or_refresh_premium_token(&client_id)
                .await?,
        )
    } else {
        None
    };
    if let Ok(inst_status) = state.minecraft().get_instance_status(&id, state.processes()).await {
        let marker_path = state
            .paths()
            .instances_dir
            .join(&id)
            .join(".cache")
            .join("mods.zip.sha256");
        let marker_matches = tokio::fs::read_to_string(&marker_path)
            .await
            .map(|s| s.trim().eq_ignore_ascii_case(DEFAULT_REMOTE_MODPACK_ZIP_SHA256))
            .unwrap_or(false);
        if inst_status.mods_count == 0 || !marker_matches {
            ensure_instance_mods(&app, &state, &id).await?;
        }
    }
    let app_handle = app.clone();
    let app_log = app.clone();
    let close_on_launch = settings.close_launcher_on_launch;
    let pid = state
        .minecraft()
        .launch_forge_1201(
            &id,
            &settings,
            &profile,
            premium_token,
            state.processes(),
            move |evt| {
                let _ = app_handle.emit("process://status", evt);
            },
            move |log_evt| {
                let _ = app_log.emit("process://log", log_evt);
            },
        )
        .await?;

    if close_on_launch {
        let app_exit = app.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(450)).await;
            app_exit.exit(0);
        });
    }

    Ok(pid)
}

#[tauri::command]
pub async fn get_version_catalog(
    state: State<'_, AppState>,
) -> Result<Vec<VersionCatalogItem>, CommandError> {
    Ok(load_version_catalog_with_remote(state.auth().http(), &state.paths().config_dir).await?)
}

#[tauri::command]
pub async fn create_version_item(
    state: State<'_, AppState>,
    item: VersionCatalogItem,
) -> Result<Vec<VersionCatalogItem>, CommandError> {
    let actor = state
        .auth()
        .get_active_profile()
        .await?
        .map(|p| p.username)
        .unwrap_or_default();
    if !crate::auth::whitelist::WhitelistStore::is_admin(&actor) {
        return Err(LauncherError::Validation(
            "Solo el administrador xPolinomias puede crear nuevas versiones.".into(),
        )
        .into());
    }
    Ok(create_version_catalog_item(state.auth().http(), &state.paths().config_dir, item).await?)
}

#[tauri::command]
pub async fn get_announcements(
    state: State<'_, AppState>,
) -> Result<Vec<AnnouncementItem>, CommandError> {
    Ok(load_announcements(state.auth().http(), &state.paths().config_dir).await?)
}

#[tauri::command]
pub async fn create_announcement(
    state: State<'_, AppState>,
    title: String,
    body: String,
    pinned: bool,
) -> Result<Vec<AnnouncementItem>, CommandError> {
    let actor = state
        .auth()
        .get_active_profile()
        .await?
        .map(|p| p.username)
        .unwrap_or_default();
    if !crate::auth::whitelist::WhitelistStore::is_admin(&actor) {
        return Err(LauncherError::Validation(
            "Solo el administrador xPolinomias puede publicar anuncios.".into(),
        )
        .into());
    }
    Ok(publish_announcement(
        state.auth().http(),
        &state.paths().config_dir,
        title,
        body,
        pinned,
    )
    .await?)
}

#[tauri::command]
pub async fn update_version_metadata(
    state: State<'_, AppState>,
    item: VersionCatalogItem,
) -> Result<Vec<VersionCatalogItem>, CommandError> {
    let actor = state
        .auth()
        .get_active_profile()
        .await?
        .map(|p| p.username)
        .unwrap_or_default();
    if !crate::auth::whitelist::WhitelistStore::is_admin(&actor) {
        return Err(LauncherError::Validation(
            "Only administrator xPolinomias can edit version metadata.".into(),
        )
        .into());
    }
    Ok(update_version_catalog_item(state.auth().http(), &state.paths().config_dir, item).await?)
}

#[tauri::command]
pub async fn delete_version_item(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<VersionCatalogItem>, CommandError> {
    let actor = state
        .auth()
        .get_active_profile()
        .await?
        .map(|p| p.username)
        .unwrap_or_default();
    if !crate::auth::whitelist::WhitelistStore::is_admin(&actor) {
        return Err(LauncherError::Validation(
            "Solo el administrador xPolinomias puede eliminar versiones.".into(),
        )
        .into());
    }
    Ok(delete_version_catalog_item(state.auth().http(), &state.paths().config_dir, &id).await?)
}

#[tauri::command]
pub async fn validate_modpack_manifest(manifest: ModpackManifest) -> Result<bool, CommandError> {
    manifest.validate()?;
    Ok(true)
}

fn validate_backend_url(backend_url: &str) -> Result<(), CommandError> {
    if !backend_url.starts_with("https://")
        && !backend_url.starts_with("http://localhost")
        && !backend_url.starts_with("http://127.0.0.1")
    {
        return Err(LauncherError::Validation(
            "Backend URL must use HTTPS (or http://localhost / http://127.0.0.1 in development)."
                .into(),
        )
        .into());
    }
    Ok(())
}

#[tauri::command]
pub async fn check_launcher_updates(
    app: AppHandle,
    state: State<'_, AppState>,
    backend_url: Option<String>,
) -> Result<LauncherUpdateInfo, CommandError> {
    let settings = state.get_settings().await;
    let url = backend_url.unwrap_or_else(resolve_backend_url);
    validate_backend_url(&url)?;
    let info = check_for_launcher_update(&app, &url, &settings.update_channel).await?;
    Ok(info)
}

#[tauri::command]
pub async fn install_launcher_update(
    app: AppHandle,
    state: State<'_, AppState>,
    backend_url: Option<String>,
) -> Result<(), CommandError> {
    let settings = state.get_settings().await;
    let url = backend_url.unwrap_or_else(resolve_backend_url);
    validate_backend_url(&url)?;
    download_and_install_launcher_update(&app, &url, &settings.update_channel).await?;
    Ok(())
}

#[tauri::command]
pub async fn update_launcher_settings(
    state: State<'_, AppState>,
    settings: LauncherSettings,
) -> Result<LauncherSettings, CommandError> {
    let updated = state.update_settings(settings).await?;
    info!("Updated launcher settings");
    Ok(updated)
}
