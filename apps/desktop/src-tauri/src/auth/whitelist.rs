//! Launcher whitelist enforcement and admin management (`xPolinomias`).

use std::path::PathBuf;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{LauncherError, LauncherResult};
use crate::fs::atomic_write;

pub const ADMIN_USERNAME: &str = "xPolinomias";
pub const NOT_INVITED_MESSAGE: &str = "No has sido invitado a participar en alguna serie de Noise";
const DEFAULT_FIREBASE_PROJECT_ID: &str = "minecraftlauncher-74557";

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

#[derive(Debug, Deserialize)]
struct FirestoreStringVal {
    #[serde(rename = "stringValue")]
    string_value: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FirestoreWhitelistFields {
    id: Option<FirestoreStringVal>,
    username: Option<FirestoreStringVal>,
    notes: Option<FirestoreStringVal>,
    #[serde(rename = "addedBy")]
    added_by: Option<FirestoreStringVal>,
    #[serde(rename = "createdAt")]
    created_at: Option<FirestoreStringVal>,
}

#[derive(Debug, Deserialize)]
struct FirestoreDocument {
    name: Option<String>,
    fields: Option<FirestoreWhitelistFields>,
}

#[derive(Debug, Deserialize)]
struct FirestoreQueryRow {
    document: Option<FirestoreDocument>,
}

#[derive(Debug, Deserialize)]
struct FirestoreListResponse {
    documents: Option<Vec<FirestoreDocument>>,
}

fn resolve_firebase_project_id() -> String {
    std::env::var("NOISE_FIREBASE_PROJECT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FIREBASE_PROJECT_ID.to_string())
}

async fn query_firestore_whitelist_field(
    http: &Client,
    project_id: &str,
    field_path: &str,
    value: &str,
) -> Option<Option<Option<String>>> {
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{project_id}/databases/(default)/documents:runQuery"
    );
    let body = serde_json::json!({
        "structuredQuery": {
            "from": [{ "collectionId": "whitelist" }],
            "where": {
                "fieldFilter": {
                    "field": { "fieldPath": field_path },
                    "op": "EQUAL",
                    "value": { "stringValue": value }
                }
            },
            "limit": 1
        }
    });

    let resp = http
        .post(&url)
        .json(&body)
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let rows = resp.json::<Vec<FirestoreQueryRow>>().await.ok()?;
    if let Some(doc) = rows.into_iter().find_map(|r| r.document) {
        let note = doc
            .fields
            .and_then(|f| f.notes)
            .and_then(|n| n.string_value)
            .filter(|s| !s.trim().is_empty());
        return Some(Some(note));
    }
    Some(None)
}

async fn check_firestore_whitelist(
    http: &Client,
    username: &str,
) -> Option<Result<Option<String>, ()>> {
    let project_id = resolve_firebase_project_id();
    let lower = username.trim().to_lowercase();
    match query_firestore_whitelist_field(http, &project_id, "usernameLower", &lower).await {
        Some(Some(note)) => return Some(Ok(note)),
        Some(None) => {
            if let Some(Some(note)) =
                query_firestore_whitelist_field(http, &project_id, "username", username.trim())
                    .await
            {
                return Some(Ok(note));
            }
            return Some(Err(()));
        }
        None => None,
    }
}

async fn list_firestore_whitelist(http: &Client) -> Option<Vec<WhitelistEntry>> {
    let project_id = resolve_firebase_project_id();
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{project_id}/databases/(default)/documents/whitelist?pageSize=200"
    );
    let resp = http
        .get(&url)
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let list = resp.json::<FirestoreListResponse>().await.ok()?;
    let entries = list
        .documents
        .unwrap_or_default()
        .into_iter()
        .filter_map(|doc| {
            let fields = doc.fields?;
            let username = fields.username?.string_value?;
            let doc_id = fields
                .id
                .and_then(|v| v.string_value)
                .or_else(|| {
                    doc.name
                        .and_then(|n| n.rsplit('/').next().map(str::to_string))
                })
                .unwrap_or_else(|| username.clone());
            Some(WhitelistEntry {
                id: doc_id,
                username,
                notes: fields
                    .notes
                    .and_then(|v| v.string_value)
                    .filter(|s| !s.trim().is_empty()),
                added_by: fields
                    .added_by
                    .and_then(|v| v.string_value)
                    .unwrap_or_else(|| ADMIN_USERNAME.to_string()),
                created_at: fields
                    .created_at
                    .and_then(|v| v.string_value)
                    .unwrap_or_default(),
            })
        })
        .collect();
    Some(entries)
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
        if Self::is_admin(trimmed) {
            return Ok(None);
        }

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

        if let Some(Ok(note)) = check_firestore_whitelist(http, trimmed).await {
            return Ok(note);
        }

        let data = self.load().await?;
        if let Some(entry) = data
            .entries
            .iter()
            .find(|e| e.username.eq_ignore_ascii_case(trimmed))
        {
            return Ok(entry.notes.clone().filter(|n| !n.trim().is_empty()));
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
        if let Some(entries) = list_firestore_whitelist(http).await {
            let _ = self.save(&WhitelistFile { entries: entries.clone() }).await;
            return Ok(entries);
        }
        self.list().await
    }

async fn add_firestore_whitelist(
    http: &Client,
    target_username: &str,
    notes: Option<&str>,
) -> LauncherResult<WhitelistEntry> {
    let trimmed = target_username.trim();
    if trimmed.is_empty() {
        return Err(LauncherError::Validation("El nombre de usuario no puede estar vacío.".into()));
    }
    let project_id = resolve_firebase_project_id();
    let lower = trimmed.to_lowercase();

    if let Some(existing) = list_firestore_whitelist(http).await {
        if let Some(found) = existing
            .into_iter()
            .find(|e| e.username.eq_ignore_ascii_case(trimmed))
        {
            return Ok(found);
        }
    }

    let id = Uuid::new_v4().to_string();
    let created_at = chrono::Utc::now().to_rfc3339();
    let clean_notes = notes.map(str::trim).filter(|s| !s.is_empty());

    let mut fields = serde_json::Map::new();
    fields.insert("id".to_string(), serde_json::json!({ "stringValue": id }));
    fields.insert(
        "username".to_string(),
        serde_json::json!({ "stringValue": trimmed }),
    );
    fields.insert(
        "usernameLower".to_string(),
        serde_json::json!({ "stringValue": lower }),
    );
    fields.insert(
        "addedBy".to_string(),
        serde_json::json!({ "stringValue": ADMIN_USERNAME }),
    );
    fields.insert(
        "createdAt".to_string(),
        serde_json::json!({ "stringValue": created_at }),
    );
    if let Some(note_text) = clean_notes {
        fields.insert(
            "notes".to_string(),
            serde_json::json!({ "stringValue": note_text }),
        );
    }

    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{project_id}/databases/(default)/documents/whitelist?documentId={id}"
    );
    let resp = http
        .post(&url)
        .json(&serde_json::json!({ "fields": fields }))
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|err| LauncherError::Internal(format!("No se pudo conectar con Firebase: {err}")))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(LauncherError::Internal(format!(
            "Firebase rechazó guardar en la whitelist ({status}): {body}"
        )));
    }

    Ok(WhitelistEntry {
        id,
        username: trimmed.to_string(),
        notes: clean_notes.map(str::to_string),
        added_by: ADMIN_USERNAME.to_string(),
        created_at,
    })
}

async fn remove_firestore_whitelist(http: &Client, id: &str) -> LauncherResult<bool> {
    let project_id = resolve_firebase_project_id();
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{project_id}/databases/(default)/documents/whitelist/{id}"
    );
    let resp = http
        .delete(&url)
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|err| LauncherError::Internal(format!("No se pudo conectar con Firebase: {err}")))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(false);
    }
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(LauncherError::Internal(format!(
            "Firebase rechazó eliminar de la whitelist ({status}): {body}"
        )));
    }
    Ok(true)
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
        let entry = Self::add_firestore_whitelist(http, target_username, notes.as_deref()).await?;
        let mut data = self.load().await.unwrap_or_default();
        data.entries
            .retain(|e| !e.username.eq_ignore_ascii_case(&entry.username));
        data.entries.insert(0, entry.clone());
        let _ = self.save(&data).await;
        Ok(entry)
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
            if let Ok(resp) = http
                .delete(&url)
                .header("x-admin-key", key)
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await
            {
                if resp.status().is_success() {
                    let _ = self.remove(actor_username, id).await;
                    return Ok(true);
                }
            }
        }
        let removed_remote = Self::remove_firestore_whitelist(http, id).await?;
        let removed_local = self.remove(actor_username, id).await.unwrap_or(false);
        Ok(removed_remote || removed_local)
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
