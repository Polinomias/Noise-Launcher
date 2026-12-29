//! Remote modpack manifest validation, differential update planning, and safe ZIP extraction.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::auth::whitelist::{resolve_admin_key, resolve_backend_url};
use crate::error::{LauncherError, LauncherResult};
use crate::fs::{atomic_write, resolve_safe_path, validate_instance_id};
use crate::minecraft::adapters::ModLoaderType;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementItem {
    pub id: String,
    pub title: String,
    pub body: String,
    pub pinned: bool,
    pub published_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteNewsDto {
    id: String,
    title: String,
    body: String,
    pinned: bool,
    published_at: Option<String>,
    created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteVersionDto {
    version: String,
    minecraft_version: String,
    loader_type: String,
    loader_version: String,
    modpack: Option<RemoteModpackDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteModpackDto {
    slug: String,
    name: String,
    description: String,
    banner_url: Option<String>,
    thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionCatalogItem {
    pub id: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub mods_source_dir: Option<String>,
    pub mc_version: String,
    pub loader_type: ModLoaderType,
    pub loader_version: String,
}

impl Default for VersionCatalogItem {
    fn default() -> Self {
        Self {
            id: "survival-series".into(),
            title: "Webocraft: Returns".into(),
            description: "Official survival & adventure modded series powered by Minecraft 1.20.1 and Forge 47.2.0.".into(),
            banner_url: Some("/banners/webocraft-returns.jpg".into()),
            icon_url: None,
            mods_source_dir: Some(r"C:\Users\Polinomias\Desktop\ModPack WeboCraft Returns".into()),
            mc_version: "1.20.1".into(),
            loader_type: ModLoaderType::Forge,
            loader_version: "47.4.32".into(),
        }
    }
}

pub async fn load_version_catalog(config_dir: &Path) -> LauncherResult<Vec<VersionCatalogItem>> {
    let path = config_dir.join("version_catalog.json");
    if !path.exists() {
        let defaults = vec![VersionCatalogItem::default()];
        let bytes = serde_json::to_vec_pretty(&defaults)?;
        atomic_write(&path, &bytes).await?;
        return Ok(defaults);
    }
    let raw = tokio::fs::read_to_string(&path).await?;
    let mut items: Vec<VersionCatalogItem> = serde_json::from_str(&raw)?;
    let mut changed = false;
    for item in &mut items {
        if item.id == "survival-series"
            && (item.loader_version == "47.2.0" || item.loader_version == "47.3.30")
        {
            item.loader_version = "47.4.32".into();
            changed = true;
        }
    }
    if changed {
        let bytes = serde_json::to_vec_pretty(&items)?;
        let _ = atomic_write(&path, &bytes).await;
    }
    Ok(items)
}

const FIREBASE_PROJECT_ID: &str = "minecraftlauncher-74557";

fn normalize_image_url(url: Option<String>) -> Option<String> {
    url.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.starts_with("http://") {
                s.replacen("http://", "https://", 1)
            } else {
                s
            }
        })
}

async fn upsert_firestore_version(http: &reqwest::Client, item: &VersionCatalogItem) {
    let loader_str = match item.loader_type {
        ModLoaderType::Vanilla => "vanilla",
        ModLoaderType::Forge => "forge",
        ModLoaderType::Fabric => "fabric",
        ModLoaderType::NeoForge => "neoforge",
    };
    let mut fields = serde_json::Map::new();
    fields.insert("id".into(), serde_json::json!({ "stringValue": item.id }));
    fields.insert("title".into(), serde_json::json!({ "stringValue": item.title }));
    fields.insert("description".into(), serde_json::json!({ "stringValue": item.description }));
    fields.insert("mcVersion".into(), serde_json::json!({ "stringValue": item.mc_version }));
    fields.insert("loaderType".into(), serde_json::json!({ "stringValue": loader_str }));
    fields.insert("loaderVersion".into(), serde_json::json!({ "stringValue": item.loader_version }));
    if let Some(banner) = &item.banner_url {
        fields.insert("bannerUrl".into(), serde_json::json!({ "stringValue": banner }));
    }
    if let Some(icon) = &item.icon_url {
        fields.insert("iconUrl".into(), serde_json::json!({ "stringValue": icon }));
    }

    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{FIREBASE_PROJECT_ID}/databases/(default)/documents/versionCatalog/{}",
        item.id
    );
    let _ = http
        .patch(&url)
        .json(&serde_json::json!({ "fields": fields }))
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await;
}

async fn delete_firestore_version(http: &reqwest::Client, id: &str) {
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{FIREBASE_PROJECT_ID}/databases/(default)/documents/versionCatalog/{id}"
    );
    let _ = http
        .delete(&url)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await;
}

async fn fetch_firestore_versions(http: &reqwest::Client) -> Option<Vec<VersionCatalogItem>> {
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{FIREBASE_PROJECT_ID}/databases/(default)/documents/versionCatalog?pageSize=50"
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
    let val = resp.json::<serde_json::Value>().await.ok()?;
    let docs = val.get("documents")?.as_array()?;
    let list = docs
        .iter()
        .filter_map(|doc| {
            let f = doc.get("fields")?;
            let str_field = |k: &str| {
                f.get(k)
                    .and_then(|v| v.get("stringValue"))
                    .and_then(|s| s.as_str())
                    .map(str::to_string)
            };
            let id = str_field("id")?;
            let title = str_field("title")?;
            let description = str_field("description").unwrap_or_default();
            let mc_version = str_field("mcVersion").unwrap_or_else(|| "1.20.1".into());
            let loader_type = match str_field("loaderType").unwrap_or_default().as_str() {
                "vanilla" => ModLoaderType::Vanilla,
                "fabric" => ModLoaderType::Fabric,
                "neoforge" => ModLoaderType::NeoForge,
                _ => ModLoaderType::Forge,
            };
            let loader_version = str_field("loaderVersion").unwrap_or_else(|| "47.4.32".into());
            let banner_url = normalize_image_url(str_field("bannerUrl"));
            let icon_url = normalize_image_url(str_field("iconUrl"));

            Some(VersionCatalogItem {
                id,
                title,
                description,
                banner_url,
                icon_url,
                mods_source_dir: None,
                mc_version,
                loader_type,
                loader_version,
            })
        })
        .collect();
    Some(list)
}

pub async fn update_version_catalog_item(
    http: &reqwest::Client,
    config_dir: &Path,
    mut item: VersionCatalogItem,
) -> LauncherResult<Vec<VersionCatalogItem>> {
    validate_instance_id(&item.id)?;
    if item.title.trim().is_empty() {
        return Err(LauncherError::Validation("Version title cannot be empty".into()));
    }
    let mut items = load_version_catalog(config_dir).await?;
    item.title = item.title.trim().to_string();
    item.description = item.description.trim().to_string();
    item.banner_url = normalize_image_url(item.banner_url);
    item.icon_url = normalize_image_url(item.icon_url);
    item.mods_source_dir = item.mods_source_dir.filter(|s| !s.trim().is_empty());

    let saved_item = item.clone();
    if let Some(existing) = items.iter_mut().find(|i| i.id == item.id) {
        existing.title = item.title;
        existing.description = item.description;
        existing.banner_url = item.banner_url;
        existing.icon_url = item.icon_url;
        existing.mods_source_dir = item.mods_source_dir;
    } else {
        items.push(item);
    }
    let path = config_dir.join("version_catalog.json");
    let bytes = serde_json::to_vec_pretty(&items)?;
    atomic_write(&path, &bytes).await?;
    upsert_firestore_version(http, &saved_item).await;
    Ok(items)
}

pub async fn delete_version_catalog_item(
    http: &reqwest::Client,
    config_dir: &Path,
    id: &str,
) -> LauncherResult<Vec<VersionCatalogItem>> {
    validate_instance_id(id)?;
    let mut items = load_version_catalog(config_dir).await?;
    let before = items.len();
    items.retain(|i| i.id != id);
    if items.len() == before {
        return Err(LauncherError::Validation(format!(
            "No se encontró la versión '{id}'."
        )));
    }
    let path = config_dir.join("version_catalog.json");
    let bytes = serde_json::to_vec_pretty(&items)?;
    atomic_write(&path, &bytes).await?;
    delete_firestore_version(http, id).await;
    Ok(items)
}

pub async fn load_version_catalog_with_remote(
    http: &reqwest::Client,
    config_dir: &Path,
) -> LauncherResult<Vec<VersionCatalogItem>> {
    let mut items = load_version_catalog(config_dir).await?;
    let url = format!("{}/versions", resolve_backend_url().trim_end_matches('/'));
    if let Ok(resp) = http
        .get(&url)
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(remote) = resp.json::<Vec<RemoteVersionDto>>().await {
                for rv in remote {
                    if let Some(mp) = rv.modpack {
                        let loader = match rv.loader_type.to_lowercase().as_str() {
                            "vanilla" => ModLoaderType::Vanilla,
                            "fabric" => ModLoaderType::Fabric,
                            "neoforge" => ModLoaderType::NeoForge,
                            _ => ModLoaderType::Forge,
                        };
                        if !items.iter().any(|i| i.id == mp.slug) {
                            items.push(VersionCatalogItem {
                                id: mp.slug,
                                title: format!("{} ({})", mp.name, rv.version),
                                description: mp.description,
                                banner_url: mp.banner_url.or(mp.thumbnail),
                                icon_url: None,
                                mods_source_dir: None,
                                mc_version: rv.minecraft_version,
                                loader_type: loader,
                                loader_version: rv.loader_version,
                            });
                        }
                    }
                }
            }
        }
    }

    if let Some(remote_fs) = fetch_firestore_versions(http).await {
        let mut changed = false;
        for rv in remote_fs {
            if let Some(existing) = items.iter_mut().find(|i| i.id == rv.id) {
                if existing.title != rv.title
                    || existing.description != rv.description
                    || existing.banner_url != rv.banner_url
                    || existing.icon_url != rv.icon_url
                {
                    existing.title = rv.title;
                    existing.description = rv.description;
                    existing.banner_url = rv.banner_url;
                    existing.icon_url = rv.icon_url;
                    changed = true;
                }
            } else {
                items.push(rv);
                changed = true;
            }
        }
        if changed {
            let path = config_dir.join("version_catalog.json");
            let _ = atomic_write(&path, &serde_json::to_vec_pretty(&items)?).await;
        }
    }

    Ok(items)
}

pub async fn create_version_catalog_item(
    http: &reqwest::Client,
    config_dir: &Path,
    mut item: VersionCatalogItem,
) -> LauncherResult<Vec<VersionCatalogItem>> {
    validate_instance_id(&item.id)?;
    item.title = item.title.trim().to_string();
    item.description = item.description.trim().to_string();
    if item.title.is_empty() {
        return Err(LauncherError::Validation("El título de la versión no puede estar vacío.".into()));
    }
    item.banner_url = normalize_image_url(item.banner_url);
    item.icon_url = normalize_image_url(item.icon_url);
    item.mods_source_dir = item.mods_source_dir.filter(|s| !s.trim().is_empty());

    let mut items = load_version_catalog(config_dir).await?;
    if items.iter().any(|i| i.id == item.id) {
        return Err(LauncherError::Validation(format!(
            "Ya existe una versión con el ID '{}'.",
            item.id
        )));
    }
    items.push(item.clone());
    let path = config_dir.join("version_catalog.json");
    atomic_write(&path, &serde_json::to_vec_pretty(&items)?).await?;
    upsert_firestore_version(http, &item).await;

    // Best-effort publish to remote Firebase Backend when admin key is configured
    if let Some(key) = resolve_admin_key() {
        let base = resolve_backend_url();
        let base = base.trim_end_matches('/');
        if let Ok(mp_res) = http
            .post(format!("{base}/admin/modpacks"))
            .header("x-admin-key", &key)
            .json(&serde_json::json!({
                "slug": item.id,
                "name": item.title,
                "description": item.description,
                "bannerUrl": item.banner_url,
            }))
            .send()
            .await
        {
            if let Ok(mp_json) = mp_res.json::<serde_json::Value>().await {
                if let Some(mp_id) = mp_json.get("id").and_then(|v| v.as_str()) {
                    let loader_enum = match item.loader_type {
                        ModLoaderType::Vanilla => "VANILLA",
                        ModLoaderType::Forge => "FORGE",
                        ModLoaderType::Fabric => "FABRIC",
                        ModLoaderType::NeoForge => "NEOFORGE",
                    };
                    if let Ok(ver_res) = http
                        .post(format!("{base}/admin/versions"))
                        .header("x-admin-key", &key)
                        .json(&serde_json::json!({
                            "modpackId": mp_id,
                            "version": "1.0.0",
                            "minecraftVersion": item.mc_version,
                            "loaderType": loader_enum,
                            "loaderVersion": item.loader_version,
                            "requiredJavaMajor": 17,
                            "changelog": item.description,
                        }))
                        .send()
                        .await
                    {
                        if let Ok(ver_json) = ver_res.json::<serde_json::Value>().await {
                            if let Some(ver_id) = ver_json.get("id").and_then(|v| v.as_str()) {
                                let _ = http
                                    .post(format!("{base}/admin/versions/{ver_id}/publish"))
                                    .header("x-admin-key", &key)
                                    .send()
                                    .await;
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(items)
}

pub async fn load_announcements(
    http: &reqwest::Client,
    config_dir: &Path,
) -> LauncherResult<Vec<AnnouncementItem>> {
    let url = format!("{}/news", resolve_backend_url().trim_end_matches('/'));
    let path = config_dir.join("announcements.json");

    if let Ok(resp) = http
        .get(&url)
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(remote) = resp.json::<Vec<RemoteNewsDto>>().await {
                let items: Vec<AnnouncementItem> = remote
                    .into_iter()
                    .map(|n| AnnouncementItem {
                        id: n.id,
                        title: n.title,
                        body: n.body,
                        pinned: n.pinned,
                        published_at: n.published_at.unwrap_or(n.created_at),
                    })
                    .collect();
                let _ = atomic_write(&path, &serde_json::to_vec_pretty(&items)?).await;
                return Ok(items);
            }
        }
    }

    // Fallback to direct Firestore REST read so all players see announcements without local backend.
    let fs_url = "https://firestore.googleapis.com/v1/projects/minecraftlauncher-74557/databases/(default)/documents/news?pageSize=50";
    if let Ok(resp) = http
        .get(fs_url)
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                if let Some(docs) = val.get("documents").and_then(|d| d.as_array()) {
                    let mut items: Vec<AnnouncementItem> = docs
                        .iter()
                        .filter_map(|doc| {
                            let fields = doc.get("fields")?;
                            let id = fields.get("id")?.get("stringValue")?.as_str()?.to_string();
                            let title = fields.get("title")?.get("stringValue")?.as_str()?.to_string();
                            let body = fields.get("body")?.get("stringValue")?.as_str()?.to_string();
                            let pinned = fields
                                .get("pinned")
                                .and_then(|p| p.get("booleanValue"))
                                .and_then(|b| b.as_bool())
                                .unwrap_or(false);
                            let published_at = fields
                                .get("publishedAt")
                                .or_else(|| fields.get("createdAt"))
                                .and_then(|p| p.get("stringValue"))
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            Some(AnnouncementItem {
                                id,
                                title,
                                body,
                                pinned,
                                published_at,
                            })
                        })
                        .collect();
                    items.sort_by(|a, b| b.published_at.cmp(&a.published_at));
                    let _ = atomic_write(&path, &serde_json::to_vec_pretty(&items)?).await;
                    return Ok(items);
                }
            }
        }
    }

    if !path.exists() {
        return Ok(vec![]);
    }
    let raw = tokio::fs::read_to_string(&path).await?;
    Ok(serde_json::from_str(&raw)?)
}

pub async fn publish_announcement(
    http: &reqwest::Client,
    config_dir: &Path,
    title: String,
    body: String,
    pinned: bool,
) -> LauncherResult<Vec<AnnouncementItem>> {
    let clean_title = title.trim().to_string();
    let clean_body = body.trim().to_string();
    if clean_title.is_empty() || clean_body.is_empty() {
        return Err(LauncherError::Validation(
            "El título y el mensaje del anuncio son obligatorios.".into(),
        ));
    }

    let news_id = uuid::Uuid::new_v4().to_string();
    let now_iso = chrono::Utc::now().to_rfc3339();
    let mut synced_backend = false;

    if let Some(key) = resolve_admin_key() {
        let url = format!("{}/admin/news", resolve_backend_url().trim_end_matches('/'));
        if let Ok(resp) = http
            .post(&url)
            .header("x-admin-key", key)
            .json(&serde_json::json!({
                "title": clean_title,
                "body": clean_body,
                "pinned": pinned,
                "publishNow": true,
            }))
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
        {
            if resp.status().is_success() {
                synced_backend = true;
            }
        }
    }

    if !synced_backend {
        let fs_url = format!(
            "https://firestore.googleapis.com/v1/projects/minecraftlauncher-74557/databases/(default)/documents/news?documentId={news_id}"
        );
        let _ = http
            .post(&fs_url)
            .json(&serde_json::json!({
                "fields": {
                    "id": { "stringValue": news_id },
                    "title": { "stringValue": clean_title },
                    "body": { "stringValue": clean_body },
                    "pinned": { "booleanValue": pinned },
                    "publishedAt": { "stringValue": now_iso },
                    "createdAt": { "stringValue": now_iso },
                    "updatedAt": { "stringValue": now_iso },
                }
            }))
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await;
    }

    let path = config_dir.join("announcements.json");
    let mut current: Vec<AnnouncementItem> = if path.exists() {
        serde_json::from_str(&tokio::fs::read_to_string(&path).await?).unwrap_or_default()
    } else {
        vec![]
    };

    current.insert(
        0,
        AnnouncementItem {
            id: news_id,
            title: clean_title,
            body: clean_body,
            pinned,
            published_at: now_iso,
        },
    );
    atomic_write(&path, &serde_json::to_vec_pretty(&current)?).await?;
    Ok(current)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderSpec {
    #[serde(rename = "type")]
    pub loader_type: ModLoaderType,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaRequirement {
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFileEntry {
    pub path: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub url: String,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModpackManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub minecraft_version: String,
    pub loader: LoaderSpec,
    pub java: JavaRequirement,
    pub description: String,
    pub thumbnail_url: Option<String>,
    pub published_at: String,
    pub changelog: String,
    pub files: Vec<ManifestFileEntry>,
    pub status: String,
}

impl ModpackManifest {
    /// Validates untrusted remote manifest data before use.
    pub fn validate(&self) -> LauncherResult<()> {
        validate_instance_id(&self.id)?;
        if self.name.trim().is_empty() || self.version.trim().is_empty() {
            return Err(LauncherError::Validation(
                "Manifest name and version cannot be empty".into(),
            ));
        }
        if self.minecraft_version.trim().is_empty() {
            return Err(LauncherError::Validation(
                "Manifest minecraftVersion cannot be empty".into(),
            ));
        }
        let dummy_base = Path::new("instance");
        for file in &self.files {
            resolve_safe_path(dummy_base, Path::new(&file.path))?;
            if file.sha256.len() != 64 || !file.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(LauncherError::Validation(format!(
                    "Invalid SHA-256 hash for '{}'",
                    file.path
                )));
            }
            if !file.url.starts_with("https://") && !file.url.starts_with("http://") {
                return Err(LauncherError::Validation(format!(
                    "Invalid download URL scheme for '{}'",
                    file.path
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DifferentialPlan {
    pub to_download: Vec<ManifestFileEntry>,
    pub to_remove: Vec<String>,
    pub unchanged_count: usize,
}

/// Computes a differential update plan between `local` (if any) and `remote` manifests.
///
/// Only previously-managed files that were removed in `remote` are scheduled for removal;
/// user-generated files (saves, options, personal resourcepacks) are never touched.
pub fn plan_differential_update(
    remote: &ModpackManifest,
    local: Option<&ModpackManifest>,
    existing_hashes: &HashMap<String, String>,
) -> LauncherResult<DifferentialPlan> {
    remote.validate()?;

    let mut to_download = Vec::new();
    let mut unchanged_count = 0usize;
    let mut remote_paths = HashMap::with_capacity(remote.files.len());

    for file in &remote.files {
        remote_paths.insert(file.path.as_str(), file);
        match existing_hashes.get(&file.path) {
            Some(actual_sha) if actual_sha.eq_ignore_ascii_case(&file.sha256) => {
                unchanged_count += 1;
            }
            _ => to_download.push(file.clone()),
        }
    }

    let mut to_remove = Vec::new();
    if let Some(prev) = local {
        for old_file in &prev.files {
            if !remote_paths.contains_key(old_file.path.as_str()) {
                to_remove.push(old_file.path.clone());
            }
        }
    }

    Ok(DifferentialPlan {
        to_download,
        to_remove,
        unchanged_count,
    })
}

/// Safely extracts a ZIP archive into `dest_dir`, rejecting Zip-Slip path traversal.
pub fn safe_extract_zip(zip_path: &Path, dest_dir: &Path) -> LauncherResult<Vec<PathBuf>> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|err| LauncherError::Validation(format!("Invalid ZIP archive: {err}")))?;

    let mut extracted = Vec::with_capacity(archive.len());
    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|err| LauncherError::Internal(format!("ZIP entry error: {err}")))?;
        let enclosed = entry
            .enclosed_name()
            .ok_or_else(|| LauncherError::Validation("Unsafe ZIP entry path rejected".into()))?;
        let target_path = resolve_safe_path(dest_dir, &enclosed)?;

        if entry.is_dir() {
            std::fs::create_dir_all(&target_path)?;
        } else {
            if let Some(parent) = target_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&target_path)?;
            std::io::copy(&mut entry, &mut out)?;
            extracted.push(target_path);
        }
    }
    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest(files: Vec<ManifestFileEntry>) -> ModpackManifest {
        ModpackManifest {
            id: "survival-series".into(),
            name: "Survival Series".into(),
            version: "1.0.0".into(),
            minecraft_version: "1.20.1".into(),
            loader: LoaderSpec {
                loader_type: ModLoaderType::Forge,
                version: "47.2.0".into(),
            },
            java: JavaRequirement { major_version: 17 },
            description: "Official series modpack".into(),
            thumbnail_url: None,
            published_at: "2026-12-24T00:00:00Z".into(),
            changelog: "Initial release".into(),
            files,
            status: "published".into(),
        }
    }

    #[test]
    fn plans_differential_update_accurately() {
        let sha_a = "a".repeat(64);
        let sha_b_old = "b".repeat(64);
        let sha_b_new = "c".repeat(64);
        let sha_removed = "d".repeat(64);

        let local = sample_manifest(vec![
            ManifestFileEntry {
                path: "mods/a.jar".into(),
                sha256: sha_a.clone(),
                size_bytes: 100,
                url: "https://cdn.example.com/a.jar".into(),
                required: true,
            },
            ManifestFileEntry {
                path: "mods/b.jar".into(),
                sha256: sha_b_old.clone(),
                size_bytes: 200,
                url: "https://cdn.example.com/b.jar".into(),
                required: true,
            },
            ManifestFileEntry {
                path: "mods/old.jar".into(),
                sha256: sha_removed,
                size_bytes: 50,
                url: "https://cdn.example.com/old.jar".into(),
                required: true,
            },
        ]);

        let remote = sample_manifest(vec![
            ManifestFileEntry {
                path: "mods/a.jar".into(),
                sha256: sha_a.clone(),
                size_bytes: 100,
                url: "https://cdn.example.com/a.jar".into(),
                required: true,
            },
            ManifestFileEntry {
                path: "mods/b.jar".into(),
                sha256: sha_b_new.clone(),
                size_bytes: 210,
                url: "https://cdn.example.com/b-v2.jar".into(),
                required: true,
            },
        ]);

        let mut disk = HashMap::new();
        disk.insert("mods/a.jar".into(), sha_a);
        disk.insert("mods/b.jar".into(), sha_b_old);

        let plan = plan_differential_update(&remote, Some(&local), &disk).expect("plan");
        assert_eq!(plan.unchanged_count, 1);
        assert_eq!(plan.to_download.len(), 1);
        assert_eq!(plan.to_download[0].path, "mods/b.jar");
        assert_eq!(plan.to_remove, vec!["mods/old.jar"]);
    }
}
