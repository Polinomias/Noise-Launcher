//! Minecraft installation and launch orchestration engine.

pub mod adapters;
pub mod forge;
pub mod java;
pub mod vanilla;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::stream::{self, StreamExt};
use reqwest::Client;
use serde::Serialize;
use tokio::process::Command;
use tracing::info;

use crate::auth::UserProfile;
use crate::config::LauncherSettings;
use crate::downloads::{DownloadManager, DownloadRequest};
use crate::error::{LauncherError, LauncherResult};
use crate::fs::{atomic_write, ensure_instance_layout, validate_instance_id};
use crate::processes::{ProcessManager, ProcessStatusEvent};
use adapters::{get_adapter, ModLoaderType};
use forge::{forge_installer_url, ForgeVersionJson};
use java::resolve_java_for_version;
use vanilla::{
    library_allowed_on_host, maven_coord_to_path, AssetIndexJson, MojangVersionJson,
    MojangVersionManifest, MOJANG_RESOURCES_BASE_URL, MOJANG_VERSION_MANIFEST_URL,
};

pub const DEFAULT_MC_VERSION: &str = "1.20.1";
pub const DEFAULT_FORGE_VERSION: &str = "47.4.32";
pub const DEFAULT_INSTANCE_ID: &str = "survival-series";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgressEvent {
    pub instance_id: String,
    pub stage: String,
    pub message: String,
    pub current: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceStatus {
    pub instance_id: String,
    pub mc_version: String,
    pub forge_version: String,
    pub installed: bool,
    pub running: bool,
    pub instance_dir: String,
    pub mods_count: usize,
}

/// Coordinates Minecraft metadata resolution, loader adapters, and JVM argument generation.
pub struct MinecraftEngine {
    http: Client,
    instances_dir: PathBuf,
}

impl MinecraftEngine {
    pub fn new(instances_dir: PathBuf) -> LauncherResult<Self> {
        let http = Client::builder()
            .user_agent(concat!("NoiseLauncher/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|err| LauncherError::Internal(format!("Minecraft HTTP client error: {err}")))?;
        Ok(Self {
            http,
            instances_dir,
        })
    }

    pub fn instance_dir(&self, instance_id: &str) -> PathBuf {
        self.instances_dir.join(instance_id)
    }

    pub async fn get_instance_status(
        &self,
        instance_id: &str,
        processes: &ProcessManager,
    ) -> LauncherResult<InstanceStatus> {
        validate_instance_id(instance_id)?;
        let dir = self.instance_dir(instance_id);
        let forge_id = format!("{DEFAULT_MC_VERSION}-forge-{DEFAULT_FORGE_VERSION}");
        let forge_json = dir
            .join("versions")
            .join(&forge_id)
            .join(format!("{forge_id}.json"));
        let vanilla_jar = dir
            .join("versions")
            .join(DEFAULT_MC_VERSION)
            .join(format!("{DEFAULT_MC_VERSION}.jar"));

        let installed = forge_json.exists() && vanilla_jar.exists();
        let running = processes.is_running(instance_id).await;
        let mods_dir = dir.join("mods");
        let mods_count = std::fs::read_dir(&mods_dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| {
                        e.path()
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .map_or(false, |ext| ext.eq_ignore_ascii_case("jar"))
                    })
                    .count()
            })
            .unwrap_or(0);

        Ok(InstanceStatus {
            instance_id: instance_id.to_string(),
            mc_version: DEFAULT_MC_VERSION.to_string(),
            forge_version: DEFAULT_FORGE_VERSION.to_string(),
            installed,
            running,
            instance_dir: dir.to_string_lossy().into_owned(),
            mods_count,
        })
    }

    /// Copies and SHA-256-verifies `.jar` mods from `source_dir` into `instances/<id>/mods`.
    pub async fn sync_local_mods<F>(
        &self,
        instance_id: &str,
        source_dir: &Path,
        on_progress: F,
    ) -> LauncherResult<usize>
    where
        F: Fn(InstallProgressEvent) + Send + Sync + 'static,
    {
        validate_instance_id(instance_id)?;
        if !source_dir.exists() || !source_dir.is_dir() {
            return Err(LauncherError::Validation(format!(
                "La carpeta de mods no existe: {}",
                source_dir.display()
            )));
        }

        let scan_dir = if source_dir.join("mods").is_dir() {
            source_dir.join("mods")
        } else {
            source_dir.to_path_buf()
        };

        let mut jars: Vec<PathBuf> = Vec::new();
        let mut rd = tokio::fs::read_dir(&scan_dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map_or(false, |e| e.eq_ignore_ascii_case("jar"))
            {
                jars.push(path);
            }
        }
        jars.sort();

        if jars.is_empty() {
            return Err(LauncherError::Validation(
                "No se encontraron archivos .jar en esa carpeta.".into(),
            ));
        }

        let dir = ensure_instance_layout(&self.instances_dir, instance_id).await?;
        let mods_dir = dir.join("mods");
        let total = jars.len();

        for (idx, src) in jars.iter().enumerate() {
            let file_name = src
                .file_name()
                .ok_or_else(|| LauncherError::Validation("Nombre de archivo inválido".into()))?;
            let dest = mods_dir.join(file_name);

            let src_hash = crate::fs::compute_sha256_file(src).await?;
            let needs_copy = if dest.exists() {
                !crate::fs::verify_sha256_file(&dest, &src_hash).await?
            } else {
                true
            };

            if needs_copy {
                tokio::fs::copy(src, &dest).await?;
            }

            on_progress(InstallProgressEvent {
                instance_id: instance_id.to_string(),
                stage: "mods".into(),
                message: format!(
                    "Instalando mods: {} ({}/{})",
                    file_name.to_string_lossy(),
                    idx + 1,
                    total
                ),
                current: idx + 1,
                total,
            });
        }

        info!(instance = %instance_id, count = total, "Synced local mods");
        Ok(total)
    }

    /// Downloads a remote modpack `.zip` (with SHA-256 verification) and safely extracts it into `instances/<id>/mods`.
    pub async fn sync_remote_mods_zip<F>(
        &self,
        instance_id: &str,
        url: &str,
        expected_sha256: Option<&str>,
        downloads: &DownloadManager,
        on_progress: F,
    ) -> LauncherResult<usize>
    where
        F: Fn(InstallProgressEvent) + Send + Sync + 'static,
    {
        validate_instance_id(instance_id)?;
        let dir = ensure_instance_layout(&self.instances_dir, instance_id).await?;
        let mods_dir = dir.join("mods");
        let cache_dir = dir.join(".cache");
        tokio::fs::create_dir_all(&cache_dir).await?;

        let marker_path = cache_dir.join("mods.zip.sha256");
        if let Some(expected) = expected_sha256 {
            let marker_ok = tokio::fs::read_to_string(&marker_path)
                .await
                .map(|s| s.trim().eq_ignore_ascii_case(expected))
                .unwrap_or(false);
            let has_jars = std::fs::read_dir(&mods_dir)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .any(|e| e.path().extension().and_then(|s| s.to_str()) == Some("jar"))
                })
                .unwrap_or(false);
            if marker_ok && has_jars {
                return Ok(0);
            }
        }

        let zip_path = cache_dir.join("mods.zip");
        let progress_cb = Arc::new(on_progress);
        let dl_cb = Arc::clone(&progress_cb);
        let id_owned = instance_id.to_string();

        progress_cb(InstallProgressEvent {
            instance_id: id_owned.clone(),
            stage: "mods".into(),
            message: "Descargando paquete de mods...".into(),
            current: 0,
            total: 100,
        });

        downloads
            .download_file(
                crate::downloads::DownloadRequest {
                    id: format!("modpack-{instance_id}"),
                    label: "Paquete de mods".into(),
                    url: url.to_string(),
                    destination: zip_path.clone(),
                    expected_sha256: expected_sha256.map(str::to_string),
                    max_retries: 3,
                },
                move |task| {
                    let pct = match task.total_bytes {
                        Some(t) if t > 0 => ((task.downloaded_bytes * 100) / t).min(100) as usize,
                        _ => 0,
                    };
                    dl_cb(InstallProgressEvent {
                        instance_id: id_owned.clone(),
                        stage: "mods".into(),
                        message: format!("Descargando mods ({pct}%)..."),
                        current: pct,
                        total: 100,
                    });
                },
            )
            .await?;

        progress_cb(InstallProgressEvent {
            instance_id: instance_id.to_string(),
            stage: "mods".into(),
            message: "Extrayendo mods en la instancia...".into(),
            current: 100,
            total: 100,
        });

        let zip_clone = zip_path.clone();
        let mods_clone = mods_dir.clone();
        let extracted = tokio::task::spawn_blocking(move || {
            crate::versions::safe_extract_zip(&zip_clone, &mods_clone)
        })
        .await
        .map_err(|err| LauncherError::Internal(format!("Error al extraer mods: {err}")))??;

        if let Some(expected) = expected_sha256 {
            let _ = tokio::fs::write(&marker_path, expected).await;
        }
        let _ = tokio::fs::remove_file(&zip_path).await;

        info!(instance = %instance_id, count = extracted.len(), "Synced remote mods.zip");
        Ok(extracted.len())
    }

    pub async fn fetch_vanilla_version_json(
        &self,
        mc_version: &str,
    ) -> LauncherResult<(String, MojangVersionJson)> {
        let manifest: MojangVersionManifest = self
            .http
            .get(MOJANG_VERSION_MANIFEST_URL)
            .send()
            .await
            .map_err(|err| LauncherError::Internal(format!("Mojang manifest fetch failed: {err}")))?
            .json()
            .await
            .map_err(|err| LauncherError::Internal(format!("Mojang manifest parse failed: {err}")))?;

        let entry = manifest
            .versions
            .into_iter()
            .find(|v| v.id == mc_version)
            .ok_or_else(|| {
                LauncherError::Validation(format!("Unknown Minecraft version: {mc_version}"))
            })?;

        let raw = self
            .http
            .get(&entry.url)
            .send()
            .await
            .map_err(|err| LauncherError::Internal(format!("Version JSON fetch failed: {err}")))?
            .text()
            .await
            .map_err(|err| LauncherError::Internal(format!("Version JSON read failed: {err}")))?;

        let parsed: MojangVersionJson = serde_json::from_str(&raw)?;
        Ok((raw, parsed))
    }

    /// Prepares an isolated instance directory and validates the selected loader adapter.
    pub async fn prepare_instance(
        &self,
        instance_id: &str,
        mc_version: &str,
        loader: ModLoaderType,
        loader_version: &str,
    ) -> LauncherResult<PathBuf> {
        let adapter = get_adapter(loader);
        if !adapter.supports_version(mc_version, loader_version) {
            return Err(LauncherError::Validation(format!(
                "{} does not support {} ({})",
                adapter.display_name(),
                mc_version,
                loader_version
            )));
        }
        ensure_instance_layout(&self.instances_dir, instance_id).await
    }

    /// Installs Minecraft 1.20.1 + Forge 47.2.0 into an isolated instance directory.
    pub async fn install_forge_1201<F>(
        &self,
        instance_id: &str,
        settings: &LauncherSettings,
        downloads: &Arc<DownloadManager>,
        on_progress: F,
    ) -> LauncherResult<PathBuf>
    where
        F: Fn(InstallProgressEvent) + Send + Sync + 'static,
    {
        let java = resolve_java_for_version(settings.java_path.as_deref(), 17).await?;
        let dir = self
            .prepare_instance(
                instance_id,
                DEFAULT_MC_VERSION,
                ModLoaderType::Forge,
                DEFAULT_FORGE_VERSION,
            )
            .await?;

        on_progress(InstallProgressEvent {
            instance_id: instance_id.to_string(),
            stage: "metadata".into(),
            message: "Fetching Mojang 1.20.1 version manifest...".into(),
            current: 0,
            total: 1,
        });

        let (raw_vanilla_json, vanilla) =
            self.fetch_vanilla_version_json(DEFAULT_MC_VERSION).await?;

        let vanilla_dir = dir.join("versions").join(DEFAULT_MC_VERSION);
        tokio::fs::create_dir_all(&vanilla_dir).await?;
        atomic_write(
            &vanilla_dir.join(format!("{DEFAULT_MC_VERSION}.json")),
            raw_vanilla_json.as_bytes(),
        )
        .await?;

        // 1. Download Vanilla client.jar
        let client_jar = vanilla_dir.join(format!("{DEFAULT_MC_VERSION}.jar"));
        if !client_jar.exists() {
            on_progress(InstallProgressEvent {
                instance_id: instance_id.to_string(),
                stage: "client".into(),
                message: "Downloading Minecraft 1.20.1 client.jar...".into(),
                current: 0,
                total: 1,
            });
            downloads
                .download_file(
                    DownloadRequest {
                        id: format!("{instance_id}-client"),
                        label: "Minecraft 1.20.1 client.jar".into(),
                        url: vanilla.downloads.client.url.clone(),
                        destination: client_jar,
                        expected_sha256: None,
                        max_retries: 2,
                    },
                    |_| {},
                )
                .await?;
        }

        // 2. Download Vanilla libraries
        let mut lib_reqs = Vec::new();
        for lib in &vanilla.libraries {
            if !library_allowed_on_host(&lib.rules) {
                continue;
            }
            if let Some(dl) = &lib.downloads {
                if let Some(art) = &dl.artifact {
                    let rel = art
                        .path
                        .clone()
                        .or_else(|| maven_coord_to_path(&lib.name));
                    if let Some(rel_path) = rel {
                        let dest = dir.join("libraries").join(&rel_path);
                        if !dest.exists() {
                            lib_reqs.push(DownloadRequest {
                                id: format!("{instance_id}-lib-{}", lib.name),
                                label: lib.name.clone(),
                                url: art.url.clone(),
                                destination: dest,
                                expected_sha256: None,
                                max_retries: 2,
                            });
                        }
                    }
                }
            }
        }

        let total_libs = lib_reqs.len();
        if total_libs > 0 {
            on_progress(InstallProgressEvent {
                instance_id: instance_id.to_string(),
                stage: "libraries".into(),
                message: format!("Downloading {total_libs} Vanilla libraries..."),
                current: 0,
                total: total_libs,
            });
            let mut completed = 0usize;
            let mut stream = stream::iter(lib_reqs.into_iter().map(|req| {
                let dl = Arc::clone(downloads);
                async move { dl.download_file(req, |_| {}).await }
            }))
            .buffer_unordered(usize::from(settings.download_concurrency).clamp(1, 16));

            while let Some(res) = stream.next().await {
                res?;
                completed += 1;
                if completed % 5 == 0 || completed == total_libs {
                    on_progress(InstallProgressEvent {
                        instance_id: instance_id.to_string(),
                        stage: "libraries".into(),
                        message: format!("Libraries: {completed}/{total_libs}"),
                        current: completed,
                        total: total_libs,
                    });
                }
            }
        }

        // 3. Download Asset Index & Assets
        let indexes_dir = dir.join("assets").join("indexes");
        tokio::fs::create_dir_all(&indexes_dir).await?;
        let index_path = indexes_dir.join(format!("{}.json", vanilla.asset_index.id));
        if !index_path.exists() {
            downloads
                .download_file(
                    DownloadRequest {
                        id: format!("{instance_id}-asset-index"),
                        label: format!("Asset index {}", vanilla.asset_index.id),
                        url: vanilla.asset_index.url.clone(),
                        destination: index_path.clone(),
                        expected_sha256: None,
                        max_retries: 2,
                    },
                    |_| {},
                )
                .await?;
        }

        let index_raw = tokio::fs::read_to_string(&index_path).await?;
        let asset_index: AssetIndexJson = serde_json::from_str(&index_raw)?;
        let mut asset_reqs = Vec::new();
        for (name, obj) in &asset_index.objects {
            if obj.hash.len() < 2 {
                continue;
            }
            let prefix = &obj.hash[..2];
            let dest = dir
                .join("assets")
                .join("objects")
                .join(prefix)
                .join(&obj.hash);
            if !dest.exists() {
                asset_reqs.push(DownloadRequest {
                    id: format!("{instance_id}-asset-{}", obj.hash),
                    label: name.clone(),
                    url: format!("{MOJANG_RESOURCES_BASE_URL}/{prefix}/{}", obj.hash),
                    destination: dest,
                    expected_sha256: None,
                    max_retries: 2,
                });
            }
        }

        let total_assets = asset_reqs.len();
        if total_assets > 0 {
            on_progress(InstallProgressEvent {
                instance_id: instance_id.to_string(),
                stage: "assets".into(),
                message: format!("Downloading {total_assets} game assets..."),
                current: 0,
                total: total_assets,
            });
            let mut completed = 0usize;
            let mut stream = stream::iter(asset_reqs.into_iter().map(|req| {
                let dl = Arc::clone(downloads);
                async move { dl.download_file(req, |_| {}).await }
            }))
            .buffer_unordered(usize::from(settings.download_concurrency).clamp(1, 16));

            while let Some(res) = stream.next().await {
                res?;
                completed += 1;
                if completed % 50 == 0 || completed == total_assets {
                    on_progress(InstallProgressEvent {
                        instance_id: instance_id.to_string(),
                        stage: "assets".into(),
                        message: format!("Assets: {completed}/{total_assets}"),
                        current: completed,
                        total: total_assets,
                    });
                }
            }
        }

        // 4. Install Forge 1.20.1-47.2.0 via official Forge installer --installClient
        let forge_id = format!("{DEFAULT_MC_VERSION}-forge-{DEFAULT_FORGE_VERSION}");
        let forge_json = dir
            .join("versions")
            .join(&forge_id)
            .join(format!("{forge_id}.json"));
        if !forge_json.exists() {
            on_progress(InstallProgressEvent {
                instance_id: instance_id.to_string(),
                stage: "forge".into(),
                message: format!("Downloading Forge {DEFAULT_FORGE_VERSION} installer..."),
                current: 0,
                total: 2,
            });

            // Forge --installClient requires launcher_profiles.json in the target directory.
            let profiles_stub = dir.join("launcher_profiles.json");
            if !profiles_stub.exists() {
                atomic_write(&profiles_stub, br#"{"profiles":{}}"#).await?;
            }

            let installer_path = dir
                .join("tmp")
                .join(format!("forge-{DEFAULT_MC_VERSION}-{DEFAULT_FORGE_VERSION}-installer.jar"));
            downloads
                .download_file(
                    DownloadRequest {
                        id: format!("{instance_id}-forge-installer"),
                        label: format!("Forge {DEFAULT_FORGE_VERSION} Installer"),
                        url: forge_installer_url(DEFAULT_MC_VERSION, DEFAULT_FORGE_VERSION),
                        destination: installer_path.clone(),
                        expected_sha256: None,
                        max_retries: 2,
                    },
                    |_| {},
                )
                .await?;

            on_progress(InstallProgressEvent {
                instance_id: instance_id.to_string(),
                stage: "forge".into(),
                message: "Running Forge client installer (patching libraries)...".into(),
                current: 1,
                total: 2,
            });

            let output = Command::new(&java.path)
                .arg("-jar")
                .arg(&installer_path)
                .arg("--installClient")
                .arg(&dir)
                .current_dir(&dir)
                .output()
                .await
                .map_err(|err| {
                    LauncherError::Internal(format!("Failed to execute Forge installer: {err}"))
                })?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                return Err(LauncherError::Internal(format!(
                    "Forge installer failed (exit {:?}): {} {}",
                    output.status.code(),
                    stderr.trim(),
                    stdout.trim()
                )));
            }

            let _ = tokio::fs::remove_file(&installer_path).await;
        }

        on_progress(InstallProgressEvent {
            instance_id: instance_id.to_string(),
            stage: "complete".into(),
            message: "Minecraft 1.20.1 Forge is ready to play!".into(),
            current: 1,
            total: 1,
        });

        info!(instance = %instance_id, "Minecraft 1.20.1 Forge installation complete");
        Ok(dir)
    }

    /// Launches an installed Minecraft 1.20.1 Forge instance via `ProcessManager`.
    pub async fn launch_forge_1201<F, L>(
        &self,
        instance_id: &str,
        settings: &LauncherSettings,
        profile: &UserProfile,
        premium_token: Option<String>,
        processes: &ProcessManager,
        on_status: F,
        on_log: L,
    ) -> LauncherResult<Option<u32>>
    where
        F: Fn(ProcessStatusEvent) + Send + Sync + 'static,
        L: Fn(crate::processes::ProcessLogEvent) + Send + Sync + 'static,
    {
        validate_instance_id(instance_id)?;
        let dir = self.instance_dir(instance_id);
        let forge_id = format!("{DEFAULT_MC_VERSION}-forge-{DEFAULT_FORGE_VERSION}");
        let forge_json_path = dir
            .join("versions")
            .join(&forge_id)
            .join(format!("{forge_id}.json"));
        let vanilla_json_path = dir
            .join("versions")
            .join(DEFAULT_MC_VERSION)
            .join(format!("{DEFAULT_MC_VERSION}.json"));

        if !forge_json_path.exists() || !vanilla_json_path.exists() {
            return Err(LauncherError::Validation(
                "Minecraft 1.20.1 Forge is not installed yet. Click Install first.".into(),
            ));
        }

        let java = resolve_java_for_version(settings.java_path.as_deref(), 17).await?;
        let vanilla: MojangVersionJson =
            serde_json::from_str(&tokio::fs::read_to_string(&vanilla_json_path).await?)?;
        let forge: ForgeVersionJson =
            serde_json::from_str(&tokio::fs::read_to_string(&forge_json_path).await?)?;

        let libs_dir = dir.join("libraries");
        let natives_dir = dir.join("natives");
        tokio::fs::create_dir_all(&natives_dir).await?;

        // Build deduplicated classpath (Forge libraries + Vanilla libraries + client.jar)
        let mut classpath: Vec<PathBuf> = Vec::new();
        let mut seen_coords: HashSet<String> = HashSet::new();

        for lib in forge.libraries.iter().chain(vanilla.libraries.iter()) {
            if !library_allowed_on_host(&lib.rules) {
                continue;
            }
            let key = lib_dedup_key(&lib.name);
            if !seen_coords.insert(key) {
                continue;
            }
            let rel = lib
                .downloads
                .as_ref()
                .and_then(|d| d.artifact.as_ref())
                .and_then(|a| a.path.clone())
                .or_else(|| maven_coord_to_path(&lib.name));
            if let Some(r) = rel {
                let path = libs_dir.join(r);
                if path.exists() {
                    classpath.push(path);
                }
            }
        }
        // Note: Do NOT add `versions/1.20.1/1.20.1.jar` to `-cp` for Forge 1.20.1.
        // Forge's JPMS BootstrapLauncher loads its patched `client-*-srg.jar` as module `minecraft`;
        // including `1.20.1.jar` creates duplicate module `_1._20._1` and causes ResolutionException.

        let sep = if cfg!(windows) { ";" } else { ":" };
        let cp_str = classpath
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(sep);

        let access_token = if profile.account_type == "premium" {
            premium_token.ok_or_else(|| {
                LauncherError::Validation(
                    "Premium session token missing. Please sign in with Microsoft again.".into(),
                )
            })?
        } else {
            "0".to_string()
        };

        let mut vars = HashMap::new();
        vars.insert("library_directory", libs_dir.to_string_lossy().into_owned());
        vars.insert("classpath_separator", sep.to_string());
        vars.insert("version_name", forge_id.clone());
        vars.insert("natives_directory", natives_dir.to_string_lossy().into_owned());
        vars.insert("launcher_name", "NoiseLauncher".to_string());
        vars.insert("launcher_version", env!("CARGO_PKG_VERSION").to_string());
        vars.insert("classpath", cp_str.clone());
        vars.insert("auth_player_name", profile.username.clone());
        vars.insert("version_type", "release".to_string());
        vars.insert("game_directory", dir.to_string_lossy().into_owned());
        vars.insert(
            "assets_root",
            dir.join("assets").to_string_lossy().into_owned(),
        );
        let clean_uuid = profile
            .uuid
            .strip_prefix("offline-")
            .unwrap_or(&profile.uuid)
            .replace('-', "");

        vars.insert("assets_index_name", vanilla.asset_index.id.clone());
        vars.insert("auth_uuid", clean_uuid);
        vars.insert("auth_access_token", access_token);
        vars.insert("clientid", "0".to_string());
        vars.insert("auth_xuid", "0".to_string());
        vars.insert(
            "user_type",
            if profile.account_type == "premium" {
                "msa".to_string()
            } else {
                "legacy".to_string()
            },
        );
        vars.insert("resolution_width", settings.resolution_width.to_string());
        vars.insert("resolution_height", settings.resolution_height.to_string());

        let mut args: Vec<String> = vec![
            format!("-Xms{}M", settings.min_ram_mb),
            format!("-Xmx{}M", settings.max_ram_mb),
        ];

        // Vanilla JVM args + Forge JVM args
        if let Some(v_args) = &vanilla.arguments {
            args.extend(collect_string_args(&v_args.jvm, &vars));
        }
        if let Some(f_args) = &forge.arguments {
            args.extend(collect_string_args(&f_args.jvm, &vars));
        }

        args.push(forge.main_class.clone());

        // Vanilla game args + Forge game args
        if let Some(v_args) = &vanilla.arguments {
            args.extend(collect_string_args(&v_args.game, &vars));
        }
        if let Some(f_args) = &forge.arguments {
            args.extend(collect_string_args(&f_args.game, &vars));
        }

        if settings.fullscreen {
            args.push("--fullscreen".to_string());
        } else {
            args.push("--width".to_string());
            args.push(settings.resolution_width.to_string());
            args.push("--height".to_string());
            args.push(settings.resolution_height.to_string());
        }

        info!(
            instance = %instance_id,
            mc = DEFAULT_MC_VERSION,
            forge = DEFAULT_FORGE_VERSION,
            "Launching Minecraft 1.20.1 Forge"
        );

        processes
            .spawn_instance(
                instance_id.to_string(),
                Path::new(&java.path),
                &args,
                &dir,
                on_status,
                on_log,
            )
            .await
    }

    /// Builds standard JVM arguments from validated user settings (never exposing tokens).
    pub fn build_jvm_args(
        settings: &LauncherSettings,
        natives_dir: &Path,
        classpath: &[PathBuf],
    ) -> Vec<String> {
        let sep = if cfg!(windows) { ";" } else { ":" };
        let cp = classpath
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(sep);

        vec![
            format!("-Xms{}M", settings.min_ram_mb),
            format!("-Xmx{}M", settings.max_ram_mb),
            format!("-Djava.library.path={}", natives_dir.display()),
            "-cp".to_string(),
            cp,
        ]
    }
}

fn lib_dedup_key(coord: &str) -> String {
    let parts: Vec<&str> = coord.split(':').collect();
    if parts.len() >= 4 {
        format!("{}:{}:{}", parts[0], parts[1], parts[3])
    } else if parts.len() >= 2 {
        format!("{}:{}", parts[0], parts[1])
    } else {
        coord.to_string()
    }
}

fn collect_string_args(raw: &[serde_json::Value], vars: &HashMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        if let Some(s) = item.as_str() {
            out.push(substitute_vars(s, vars));
        }
    }
    out
}

fn substitute_vars(input: &str, vars: &HashMap<&str, String>) -> String {
    let mut result = input.to_string();
    for (k, v) in vars {
        let needle = format!("${{{k}}}");
        if result.contains(&needle) {
            result = result.replace(&needle, v);
        }
    }
    result
}
