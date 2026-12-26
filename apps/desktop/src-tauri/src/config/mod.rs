use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::error::{LauncherError, LauncherResult};

/// Canonical filesystem locations for Noise Launcher.
#[derive(Debug, Clone)]
pub struct LauncherPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub instances_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl LauncherPaths {
    /// Resolves OS-appropriate directories using `directories::ProjectDirs`.
    pub fn resolve() -> LauncherResult<Self> {
        let project = ProjectDirs::from("com", "NoiseLauncher", "NoiseLauncher").ok_or_else(|| {
            LauncherError::Config("Could not determine OS application directories".into())
        })?;

        let config_dir = project.config_dir().to_path_buf();
        let data_dir = project.data_local_dir().to_path_buf();
        let instances_dir = data_dir.join("instances");
        let logs_dir = data_dir.join("logs");

        Ok(Self {
            config_dir,
            data_dir,
            instances_dir,
            logs_dir,
        })
    }

    pub fn ensure_dirs(&self) -> LauncherResult<()> {
        std::fs::create_dir_all(&self.config_dir)?;
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.instances_dir)?;
        std::fs::create_dir_all(&self.logs_dir)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    Stable,
    Beta,
    Development,
}

/// Persisted user configuration for Noise Launcher.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSettings {
    pub max_ram_mb: u32,
    pub min_ram_mb: u32,
    pub java_path: Option<String>,
    pub game_dir: String,
    pub resolution_width: u32,
    pub resolution_height: u32,
    pub fullscreen: bool,
    pub download_concurrency: u8,
    pub language: String,
    pub auto_update: bool,
    pub update_channel: UpdateChannel,
    pub close_launcher_on_launch: bool,
}

impl LauncherSettings {
    pub fn default_with_paths(paths: &LauncherPaths) -> Self {
        Self {
            max_ram_mb: 4096,
            min_ram_mb: 1024,
            java_path: None,
            game_dir: paths.instances_dir.to_string_lossy().into_owned(),
            resolution_width: 1280,
            resolution_height: 720,
            fullscreen: false,
            download_concurrency: 6,
            language: "en".to_string(),
            auto_update: true,
            update_channel: UpdateChannel::Stable,
            close_launcher_on_launch: false,
        }
    }

    /// Validates all settings before persistence or runtime use.
    pub fn validate(&self) -> LauncherResult<()> {
        if self.min_ram_mb < 512 {
            return Err(LauncherError::Validation(
                "Minimum RAM must be at least 512 MB".into(),
            ));
        }
        if self.max_ram_mb < self.min_ram_mb {
            return Err(LauncherError::Validation(
                "Maximum RAM cannot be less than Minimum RAM".into(),
            ));
        }
        if self.max_ram_mb > 65536 {
            return Err(LauncherError::Validation(
                "Maximum RAM cannot exceed 65536 MB".into(),
            ));
        }
        if self.resolution_width < 640 || self.resolution_height < 480 {
            return Err(LauncherError::Validation(
                "Resolution must be at least 640x480".into(),
            ));
        }
        if !(1..=16).contains(&self.download_concurrency) {
            return Err(LauncherError::Validation(
                "Download concurrency must be between 1 and 16".into(),
            ));
        }
        if self.game_dir.trim().is_empty() {
            return Err(LauncherError::Validation(
                "Game directory cannot be empty".into(),
            ));
        }
        if let Some(java) = &self.java_path {
            if java.trim().is_empty() {
                return Err(LauncherError::Validation(
                    "Java path cannot be blank when specified".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Atomic JSON configuration persistence store.
pub struct ConfigStore {
    file_path: PathBuf,
}

impl ConfigStore {
    pub fn new(file_path: PathBuf) -> Self {
        Self { file_path }
    }

    pub fn load_or_default(&self, paths: &LauncherPaths) -> LauncherResult<LauncherSettings> {
        if !self.file_path.exists() {
            let defaults = LauncherSettings::default_with_paths(paths);
            self.save(&defaults)?;
            return Ok(defaults);
        }

        let raw = std::fs::read_to_string(&self.file_path)?;
        let parsed: LauncherSettings = serde_json::from_str(&raw)?;
        parsed.validate()?;
        Ok(parsed)
    }

    pub fn save(&self, settings: &LauncherSettings) -> LauncherResult<()> {
        if let Some(parent) = self.file_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(settings)?;
        let tmp_path = self.tmp_path();
        std::fs::write(&tmp_path, json)?;
        std::fs::rename(&tmp_path, &self.file_path)?;
        Ok(())
    }

    fn tmp_path(&self) -> PathBuf {
        let mut p = self.file_path.as_os_str().to_os_string();
        p.push(".tmp");
        Path::new(&p).to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_paths(base: &Path) -> LauncherPaths {
        LauncherPaths {
            config_dir: base.join("config"),
            data_dir: base.join("data"),
            instances_dir: base.join("instances"),
            logs_dir: base.join("logs"),
        }
    }

    #[test]
    fn validates_ram_bounds() {
        let tmp = std::env::temp_dir().join("noise_test_bounds");
        let paths = sample_paths(&tmp);
        let mut s = LauncherSettings::default_with_paths(&paths);
        s.min_ram_mb = 2048;
        s.max_ram_mb = 1024;
        assert!(s.validate().is_err());
    }

    #[test]
    fn persists_and_reloads_settings() {
        let unique = uuid::Uuid::new_v4().to_string();
        let tmp = std::env::temp_dir().join(format!("noise_cfg_{unique}"));
        let paths = sample_paths(&tmp);
        paths.ensure_dirs().expect("create temp dirs");

        let store = ConfigStore::new(paths.config_dir.join("settings.json"));
        let mut s = store.load_or_default(&paths).expect("load defaults");
        s.max_ram_mb = 6144;
        store.save(&s).expect("save updated settings");

        let reloaded = store.load_or_default(&paths).expect("reload settings");
        assert_eq!(reloaded.max_ram_mb, 6144);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
