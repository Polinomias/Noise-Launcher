//! Launcher whitelist enforcement and admin management (`xPolinomias`).

use std::path::PathBuf;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{LauncherError, LauncherResult};
use crate::fs::atomic_write;

pub const ADMIN_USERNAME: &str = "xPolinomias";
pub const NOT_INVITED_MESSAGE: &str = "No has sido invitado a participar en alguna serie de Noise";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhitelistEntry {
    pub id: String,
    pub username: String,
    pub notes: Option<String>,
    pub added_by: String,
    pub created_at: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WhitelistFile {
    entries: Vec<WhitelistEntry>,
}

#[derive(Debug, Deserialize)]
struct RemoteWhitelistCheck {
    allowed: bool,
    message: Option<String>,
    note: Option<String>,
}

/// Manages launcher access whitelist (backed by remote API when available, plus local store).
pub struct WhitelistStore {
    file_path: PathBuf,
}

pub fn resolve_backend_url() -> String {
    std::env::var("NOISE_BACKEND_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "http://localhost:3000".to_string())
}

pub fn resolve_admin_key() -> Option<String> {
    std::env::var("NOISE_ADMIN_KEY")
        .or_else(|_| std::env::var("ADMIN_API_KEY"))
        .ok()
        .filter(|s| !s.trim().is_empty())
}

impl WhitelistStore {
    pub fn new(file_path: PathBuf) -> Self {
        Self { file_path }
    }

    pub fn is_admin(username: &str) -> bool {
        username.trim().eq_ignore_ascii_case(ADMIN_USERNAME)
    }

    /// Non-throwing access check returning `(allowed, invitation_note)`.
    pub async fn check_access(&self, http: &Client, username: &str) -> (bool, Option<String>) {
        match self.verify_allowed(http, username).await {
            Ok(note) => (true, note),
            Err(_) => (false, None),
        }
    }

    /// Checks whether `username` is allowed to sign in to Noise Launcher, returning any invitation note.
    pub async fn verify_allowed(
        &self,
        http: &Client,
        username: &str,
    ) -> LauncherResult<Option<String>> {
        let trimmed = username.trim();
        let base = resolve_backend_url();
        let url = format!(
            "{}/auth/whitelist/check?username={}",
            base.trim_end_matches('/'),
            trimmed
        );
        if let Ok(resp) = http
            .get(&url)
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await
        {
            if let Ok(parsed) = resp.json::<RemoteWhitelistCheck>().await {
                if parsed.allowed {
                    return Ok(parsed.note.filter(|n| !n.trim().is_empty()));
                }
                return Err(LauncherError::Validation(
                    parsed
                        .message
                        .unwrap_or_else(|| NOT_INVITED_MESSAGE.to_string()),
                ));
            }
        }

        let data = self.load().await?;
        if let Some(entry) = data
            .entries
            .iter()
            .find(|e| e.username.eq_ignore_ascii_case(trimmed))
        {
            return Ok(entry.notes.clone().filter(|n| !n.trim().is_empty()));
        }

        if Self::is_admin(trimmed) {
            return Ok(None);
        }

        Err(LauncherError::Validation(NOT_INVITED_MESSAGE.to_string()))
    }

    pub async fn list_remote_or_local(&self, http: &Client) -> LauncherResult<Vec<WhitelistEntry>> {
        if let Some(key) = resolve_admin_key() {
            let url = format!("{}/admin/whitelist", resolve_backend_url().trim_end_matches('/'));
            if let Ok(resp) = http
                .get(&url)
                .header("x-admin-key", key)
                .timeout(std::time::Duration::from_secs(4))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(entries) = resp.json::<Vec<WhitelistEntry>>().await {
                        let _ = self.save(&WhitelistFile { entries: entries.clone() }).await;
                        return Ok(entries);
                    }
                }
            }
        }
        self.list().await
    }

    pub async fn add_remote_or_local(
        &self,
        http: &Client,
        actor_username: &str,
        target_username: &str,
        notes: Option<String>,
    ) -> LauncherResult<WhitelistEntry> {
        if !Self::is_admin(actor_username) {
            return Err(LauncherError::Validation(
                "Solo el administrador xPolinomias puede gestionar la whitelist.".into(),
            ));
        }
        if let Some(key) = resolve_admin_key() {
            let url = format!("{}/admin/whitelist", resolve_backend_url().trim_end_matches('/'));
            let payload = serde_json::json!({
                "username": target_username.trim(),
                "notes": notes.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            });
            if let Ok(resp) = http
                .post(&url)
                .header("x-admin-key", key)
                .json(&payload)
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(entry) = resp.json::<WhitelistEntry>().await {
                        let mut data = self.load().await.unwrap_or_default();
                        data.entries.retain(|e| !e.username.eq_ignore_ascii_case(&entry.username));
                        data.entries.insert(0, entry.clone());
                        let _ = self.save(&data).await;
                        return Ok(entry);
                    }
                }
            }
        }
        self.add(actor_username, target_username, notes).await
    }

    pub async fn remove_remote_or_local(
        &self,
        http: &Client,
        actor_username: &str,
        id: &str,
    ) -> LauncherResult<bool> {
        if !Self::is_admin(actor_username) {
            return Err(LauncherError::Validation(
                "Solo el administrador xPolinomias puede gestionar la whitelist.".into(),
            ));
        }
        if let Some(key) = resolve_admin_key() {
            let url = format!(
                "{}/admin/whitelist/{}",
                resolve_backend_url().trim_end_matches('/'),
                id
            );
            let _ = http
                .delete(&url)
                .header("x-admin-key", key)
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await;
        }
        self.remove(actor_username, id).await
    }

    pub async fn list(&self) -> LauncherResult<Vec<WhitelistEntry>> {
        let data = self.load().await?;
        Ok(data.entries)
    }

    pub async fn add(
        &self,
        actor_username: &str,
        target_username: &str,
        notes: Option<String>,
    ) -> LauncherResult<WhitelistEntry> {
        if !Self::is_admin(actor_username) {
            return Err(LauncherError::Validation(
                "Only administrator xPolinomias can manage the whitelist.".into(),
            ));
        }

        let clean = target_username.trim();
        if clean.is_empty() || clean.len() > 32 {
            return Err(LauncherError::Validation("Invalid username".into()));
        }

        let mut data = self.load().await?;
        if let Some(existing) = data
            .entries
            .iter()
            .find(|e| e.username.eq_ignore_ascii_case(clean))
        {
            return Ok(existing.clone());
        }

        let entry = WhitelistEntry {
            id: Uuid::new_v4().to_string(),
            username: clean.to_string(),
            notes,
            added_by: ADMIN_USERNAME.to_string(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        data.entries.push(entry.clone());
        self.save(&data).await?;
        Ok(entry)
    }

    pub async fn remove(&self, actor_username: &str, id: &str) -> LauncherResult<bool> {
        if !Self::is_admin(actor_username) {
            return Err(LauncherError::Validation(
                "Only administrator xPolinomias can manage the whitelist.".into(),
            ));
        }
        let mut data = self.load().await?;
        let before = data.entries.len();
        data.entries.retain(|e| e.id != id);
        if data.entries.len() == before {
            return Ok(false);
        }
        self.save(&data).await?;
        Ok(true)
    }

    async fn load(&self) -> LauncherResult<WhitelistFile> {
        if !self.file_path.exists() {
            return Ok(WhitelistFile::default());
        }
        let raw = tokio::fs::read_to_string(&self.file_path).await?;
        Ok(serde_json::from_str(&raw)?)
    }

    async fn save(&self, data: &WhitelistFile) -> LauncherResult<()> {
        let json = serde_json::to_vec_pretty(data)?;
        atomic_write(&self.file_path, &json).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn allows_admin_and_blocks_uninvited_users() {
        let tmp = std::env::temp_dir().join(format!("noise_wl_{}.json", Uuid::new_v4()));
        let store = WhitelistStore::new(tmp.clone());
        let client = Client::new();

        assert!(store.verify_allowed(&client, "xPolinomias").await.is_ok());
        let err = store
            .verify_allowed(&client, "RandomPlayer")
            .await
            .expect_err("uninvited should fail");
        assert!(err.to_string().contains(NOT_INVITED_MESSAGE));

        store
            .add("xPolinomias", "RandomPlayer", Some("Friend".into()))
            .await
            .expect("admin can add");
        assert!(store.verify_allowed(&client, "RandomPlayer").await.is_ok());

        let _ = tokio::fs::remove_file(&tmp).await;
    }
}
