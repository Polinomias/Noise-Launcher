pub mod auth;
pub mod commands;
pub mod config;
pub mod downloads;
pub mod error;
pub mod fs;
pub mod logging;
pub mod minecraft;
pub mod processes;
pub mod state;
pub mod updater;
pub mod versions;

use state::AppState;
use tracing::{error, info};

/// Entry point for the Tauri 2 desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = match AppState::initialize() {
        Ok(state) => state,
        Err(err) => {
            eprintln!("Fatal: failed to initialize Noise Launcher state: {err}");
            std::process::exit(1);
        }
    };

    let _log_guard = match logging::init_logging(&app_state.paths().logs_dir) {
        Ok(guard) => Some(guard),
        Err(err) => {
            eprintln!("Warning: file logging disabled: {err}");
            None
        }
    };

    info!(
        version = env!("CARGO_PKG_VERSION"),
        "Starting Noise Launcher core"
    );

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::ping_core,
            commands::get_launcher_info,
            commands::get_launcher_settings,
            commands::update_launcher_settings,
            commands::get_system_info,
            commands::get_download_status,
            commands::cancel_download,
            commands::stop_minecraft,
            commands::get_user_profile,
            commands::check_wam_available,
            commands::login_microsoft,
            commands::login_offline,
            commands::list_offline_profiles,
            commands::select_offline_profile,
            commands::delete_offline_profile,
            commands::list_whitelist,
            commands::add_whitelist_user,
            commands::remove_whitelist_user,
            commands::logout,
            commands::detect_java,
            commands::get_instance_status,
            commands::install_version,
            commands::sync_local_mods,
            commands::launch_minecraft,
            commands::get_version_catalog,
            commands::create_version_item,
            commands::update_version_metadata,
            commands::delete_version_item,
            commands::get_announcements,
            commands::create_announcement,
            commands::validate_modpack_manifest,
            commands::check_launcher_updates,
            commands::install_launcher_update,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| {
            error!(error = %err, "Tauri application exited with error");
            std::process::exit(1);
        });
}
