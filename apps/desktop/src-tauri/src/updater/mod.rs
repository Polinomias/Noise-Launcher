//! Independent Noise Launcher desktop auto-updater (separate from Minecraft modpack updates).

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

use crate::config::UpdateChannel;
use crate::error::{LauncherError, LauncherResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub channel: String,
    pub release_notes: String,
    pub installer_url: String,
    pub signature: String,
    pub mandatory: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherUpdateProgressEvent {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: f64,
    pub phase: String,
}

fn channel_to_str(channel: &UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Stable => "stable",
        UpdateChannel::Beta => "beta",
        UpdateChannel::Development => "development",
    }
}

const GITHUB_RELEASES_ENDPOINT: &str =
    "https://github.com/Polinomias/Noise-Launcher/releases/latest/download/latest.json";

fn build_updater(
    app: &AppHandle,
    backend_base_url: &str,
    channel: &UpdateChannel,
) -> LauncherResult<tauri_plugin_updater::Updater> {
    let channel_str = channel_to_str(channel);
    let github_url = GITHUB_RELEASES_ENDPOINT
        .parse::<tauri::Url>()
        .map_err(|err| LauncherError::Internal(format!("Invalid GitHub updater URL: {err}")))?;

    let mut endpoints = vec![github_url];
    if backend_base_url.starts_with("https://") {
        let backend_endpoint_str = format!(
            "{}/launcher/releases/tauri/{{{{target}}}}/{{{{arch}}}}/{{{{current_version}}}}?channel={channel_str}",
            backend_base_url.trim_end_matches('/')
        );
        if let Ok(backend_url) = backend_endpoint_str.parse::<tauri::Url>() {
            endpoints.push(backend_url);
        }
    }

    app.updater_builder()
        .endpoints(endpoints)
        .map_err(|err| LauncherError::Internal(format!("Failed to configure updater endpoint: {err}")))?
        .build()
        .map_err(|err| LauncherError::Internal(format!("Failed to initialize updater: {err}")))
}

/// Checks the configured Noise Backend Tauri endpoint for a signed launcher update.
pub async fn check_for_launcher_update(
    app: &AppHandle,
    backend_base_url: &str,
    channel: &UpdateChannel,
) -> LauncherResult<LauncherUpdateInfo> {
    let channel_str = channel_to_str(channel);
    let updater = build_updater(app, backend_base_url, channel)?;

    match updater
        .check()
        .await
        .map_err(|err| LauncherError::Internal(format!("Launcher update check failed: {err}")))?
    {
        Some(update) => Ok(LauncherUpdateInfo {
            current_version: update.current_version.clone(),
            latest_version: update.version.clone(),
            update_available: true,
            channel: channel_str.to_string(),
            release_notes: update.body.clone().unwrap_or_default(),
            installer_url: update.download_url.to_string(),
            signature: update.signature.clone(),
            mandatory: false,
        }),
        None => {
            let current = env!("CARGO_PKG_VERSION").to_string();
            Ok(LauncherUpdateInfo {
                current_version: current.clone(),
                latest_version: current,
                update_available: false,
                channel: channel_str.to_string(),
                release_notes: String::new(),
                installer_url: String::new(),
                signature: String::new(),
                mandatory: false,
            })
        }
    }
}

/// Downloads, verifies (Ed25519), installs the update, and restarts Noise Launcher.
pub async fn download_and_install_launcher_update(
    app: &AppHandle,
    backend_base_url: &str,
    channel: &UpdateChannel,
) -> LauncherResult<()> {
    let updater = build_updater(app, backend_base_url, channel)?;
    let Some(update) = updater
        .check()
        .await
        .map_err(|err| LauncherError::Internal(format!("Launcher update check failed: {err}")))?
    else {
        return Err(LauncherError::Validation(
            "No hay ninguna actualización disponible para instalar.".into(),
        ));
    };

    let app_progress = app.clone();
    let app_finish = app.clone();
    let mut downloaded_bytes: u64 = 0;

    update
        .download_and_install(
            move |chunk_length, content_length| {
                downloaded_bytes = downloaded_bytes.saturating_add(chunk_length as u64);
                let percent = match content_length {
                    Some(total) if total > 0 => {
                        ((downloaded_bytes as f64 / total as f64) * 100.0).min(100.0)
                    }
                    _ => 0.0,
                };
                let _ = app_progress.emit(
                    "updater://progress",
                    LauncherUpdateProgressEvent {
                        downloaded_bytes,
                        total_bytes: content_length,
                        percent,
                        phase: "downloading".to_string(),
                    },
                );
            },
            move || {
                let _ = app_finish.emit(
                    "updater://progress",
                    LauncherUpdateProgressEvent {
                        downloaded_bytes,
                        total_bytes: Some(downloaded_bytes),
                        percent: 100.0,
                        phase: "installing".to_string(),
                    },
                );
            },
        )
        .await
        .map_err(|err| LauncherError::Internal(format!("Error al instalar actualización: {err}")))?;

    app.restart();
}
