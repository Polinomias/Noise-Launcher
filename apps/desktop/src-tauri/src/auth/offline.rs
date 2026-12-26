//! Local-only Offline profile management, completely separated from Premium auth.

use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{LauncherError, LauncherResult};
use crate::fs::atomic_write;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineProfile {
    pub id: String,
    pub username: String,
    pub local_skin_path: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfflineStoreData {
    active_id: Option<String>,
    profiles: Vec<OfflineProfile>,
}

/// Manages local offline profiles in `offline_profiles.json`.
pub struct OfflineProfileStore {
    file_path: PathBuf,
}

impl OfflineProfileStore {
    pub fn new(file_path: PathBuf) -> Self {
        Self { file_path }
    }

    pub async fn list(&self) -> LauncherResult<(Option<String>, Vec<OfflineProfile>)> {
        let data = self.load().await?;
        Ok((data.active_id, data.profiles))
    }

    pub async fn create(
        &self,
        username: &str,
        local_skin_path: Option<String>,
    ) -> LauncherResult<OfflineProfile> {
        validate_offline_username(username)?;
        let mut data = self.load().await?;

        if data
            .profiles
            .iter()
            .any(|p| p.username.eq_ignore_ascii_case(username))
        {
            return Err(LauncherError::Validation(format!(
                "An offline profile named '{username}' already exists."
            )));
        }

        let profile = OfflineProfile {
            id: format!("offline-{}", Uuid::new_v4()),
            username: username.to_string(),
            local_skin_path,
            created_at: chrono::Utc::now().to_rfc3339(),
        };

        data.active_id = Some(profile.id.clone());
        data.profiles.push(profile.clone());
        self.save(&data).await?;
        Ok(profile)
    }

    pub async fn select(&self, id: &str) -> LauncherResult<OfflineProfile> {
        let mut data = self.load().await?;
        let found = data
            .profiles
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(|| LauncherError::Validation("Offline profile not found".into()))?;
        data.active_id = Some(found.id.clone());
        self.save(&data).await?;
        Ok(found)
    }

    pub async fn delete(&self, id: &str) -> LauncherResult<bool> {
        let mut data = self.load().await?;
        let before = data.profiles.len();
        data.profiles.retain(|p| p.id != id);
        if data.profiles.len() == before {
            return Ok(false);
        }
        if data.active_id.as_deref() == Some(id) {
            data.active_id = data.profiles.first().map(|p| p.id.clone());
        }
        self.save(&data).await?;
        Ok(true)
    }

    async fn load(&self) -> LauncherResult<OfflineStoreData> {
        if !self.file_path.exists() {
            return Ok(OfflineStoreData::default());
        }
        let raw = tokio::fs::read_to_string(&self.file_path).await?;
        Ok(serde_json::from_str(&raw)?)
    }

    async fn save(&self, data: &OfflineStoreData) -> LauncherResult<()> {
        let json = serde_json::to_vec_pretty(data)?;
        atomic_write(&self.file_path, &json).await
    }
}

pub fn validate_offline_username(username: &str) -> LauncherResult<()> {
    let valid = (3..=16).contains(&username.len())
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid {
        return Err(LauncherError::Validation(
            "Offline username must be 3-16 characters (letters, numbers, underscore).".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn creates_selects_and_deletes_offline_profiles() {
        let tmp = std::env::temp_dir().join(format!("noise_off_{}.json", Uuid::new_v4()));
        let store = OfflineProfileStore::new(tmp.clone());

        let created = store.create("PlayerOne", None).await.expect("create");
        assert!(created.id.starts_with("offline-"));

        let (active, all) = store.list().await.expect("list");
        assert_eq!(active.as_deref(), Some(created.id.as_str()));
        assert_eq!(all.len(), 1);

        assert!(store.delete(&created.id).await.expect("delete"));
        let _ = tokio::fs::remove_file(&tmp).await;
    }
}
