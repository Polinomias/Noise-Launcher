use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

use crate::auth::AuthService;
use crate::config::{ConfigStore, LauncherPaths, LauncherSettings};
use crate::downloads::DownloadManager;
use crate::error::LauncherResult;
use crate::minecraft::MinecraftEngine;
use crate::processes::ProcessManager;

/// Shared application state managed by Tauri.
pub struct AppState {
    started_at: Instant,
    paths: LauncherPaths,
    config_store: ConfigStore,
    settings: Arc<RwLock<LauncherSettings>>,
    downloads: Arc<DownloadManager>,
    processes: Arc<ProcessManager>,
    auth: Arc<AuthService>,
    minecraft: Arc<MinecraftEngine>,
}

impl AppState {
    /// Initializes launcher directories, loads persisted settings, and prepares shared state.
    pub fn initialize() -> LauncherResult<Self> {
        let paths = LauncherPaths::resolve()?;
        paths.ensure_dirs()?;

        let config_store = ConfigStore::new(paths.config_dir.join("settings.json"));
        let settings = config_store.load_or_default(&paths)?;
        let downloads = Arc::new(DownloadManager::new(usize::from(
            settings.download_concurrency,
        ))?);
        let processes = Arc::new(ProcessManager::new());
        let auth = Arc::new(AuthService::new(paths.config_dir.clone())?);
        let minecraft = Arc::new(MinecraftEngine::new(paths.instances_dir.clone())?);

        Ok(Self {
            started_at: Instant::now(),
            paths,
            config_store,
            settings: Arc::new(RwLock::new(settings)),
            downloads,
            processes,
            auth,
            minecraft,
        })
    }

    pub fn paths(&self) -> &LauncherPaths {
        &self.paths
    }

    pub fn downloads(&self) -> &Arc<DownloadManager> {
        &self.downloads
    }

    pub fn processes(&self) -> &Arc<ProcessManager> {
        &self.processes
    }

    pub fn auth(&self) -> &Arc<AuthService> {
        &self.auth
    }

    pub fn minecraft(&self) -> &Arc<MinecraftEngine> {
        &self.minecraft
    }

    pub fn uptime_ms(&self) -> u128 {
        self.started_at.elapsed().as_millis()
    }

    pub async fn get_settings(&self) -> LauncherSettings {
        self.settings.read().await.clone()
    }

    pub async fn update_settings(
        &self,
        next: LauncherSettings,
    ) -> LauncherResult<LauncherSettings> {
        next.validate()?;
        self.config_store.save(&next)?;
        let mut guard = self.settings.write().await;
        *guard = next.clone();
        Ok(next)
    }
}
