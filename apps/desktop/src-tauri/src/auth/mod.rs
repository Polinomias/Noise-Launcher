//! Authentication coordinator: separates Microsoft Premium (WAM) from Offline profiles,
//! persists non-secret Premium profile metadata, and enforces the launcher whitelist.

pub mod bridge_client;
pub mod minecraft_services;
pub mod offline;
pub mod whitelist;
pub mod xbox;

use std::path::PathBuf;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::error::{LauncherError, LauncherResult};
use crate::fs::atomic_write;
use bridge_client::invoke_bridge;
use minecraft_services::{fetch_profile, login_with_xbox, verify_java_entitlement};
use offline::{OfflineProfile, OfflineProfileStore};
use whitelist::WhitelistStore;
use xbox::{authenticate_xbox_live, authorize_xsts};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub account_type: String,
    pub avatar_url: Option<String>,
    pub cape_url: Option<String>,
    pub entitlement_verified: bool,
    #[serde(default)]
    pub invitation_note: Option<String>,
    #[serde(default = "default_true")]
    pub whitelisted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedPremiumSession {
    profile: UserProfile,
    ms_account_id: Option<String>,
}

/// Coordinates Premium (WAM) and Offline authentication without mixing identities or leaking tokens.
pub struct AuthService {
    http: Client,
    offline_store: OfflineProfileStore,
    whitelist: WhitelistStore,
    premium_session_path: PathBuf,
    active_premium: RwLock<Option<UserProfile>>,
    active_ms_account_id: RwLock<Option<String>>,
    active_mc_token: RwLock<Option<String>>,
}

impl AuthService {
    pub fn new(config_dir: PathBuf) -> LauncherResult<Self> {
        let http = Client::builder()
            .user_agent(concat!("NoiseLauncher/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|err| LauncherError::Internal(format!("Auth HTTP client error: {err}")))?;

        Ok(Self {
            http,
            offline_store: OfflineProfileStore::new(config_dir.join("offline_profiles.json")),
            whitelist: WhitelistStore::new(config_dir.join("whitelist.json")),
            premium_session_path: config_dir.join("premium_session.json"),
            active_premium: RwLock::new(None),
            active_ms_account_id: RwLock::new(None),
            active_mc_token: RwLock::new(None),
        })
    }

    pub fn offline_store(&self) -> &OfflineProfileStore {
        &self.offline_store
    }

    pub fn whitelist(&self) -> &WhitelistStore {
        &self.whitelist
    }

    pub fn http(&self) -> &Client {
        &self.http
    }

    pub async fn verify_whitelist(&self, username: &str) -> LauncherResult<Option<String>> {
        self.whitelist.verify_allowed(&self.http, username).await
    }

    pub async fn check_whitelist_access(&self, username: &str) -> (bool, Option<String>) {
        self.whitelist.check_access(&self.http, username).await
    }

    /// Checks whether WAM is available via `NoiseAuthBridge.exe`.
    pub async fn check_wam_available(&self) -> LauncherResult<bool> {
        let resp = invoke_bridge("check_wam", None, None, None).await?;
        Ok(resp.ok && resp.wam_available.unwrap_or(false))
    }

    /// Executes the full Microsoft WAM -> Xbox Live -> XSTS -> Minecraft Services flow.
    pub async fn login_microsoft(
        &self,
        client_id: &str,
        parent_hwnd: Option<i64>,
    ) -> LauncherResult<UserProfile> {
        if client_id.trim().is_empty() {
            return Err(LauncherError::Config(
                "Microsoft Client ID (NOISE_MS_CLIENT_ID) is not configured.".into(),
            ));
        }

        let bridge_resp =
            invoke_bridge("acquire_interactive", Some(client_id), parent_hwnd, None).await?;
        if !bridge_resp.ok {
            return Err(LauncherError::Validation(
                bridge_resp
                    .error_message
                    .unwrap_or_else(|| "WAM authentication failed".into()),
            ));
        }

        let ms_token = bridge_resp
            .access_token
            .ok_or_else(|| LauncherError::Internal("Bridge did not return access token".into()))?;
        let ms_account_id = bridge_resp.account_id;

        let (mc_access_token, mut profile) = self.exchange_ms_token_for_mc(&ms_token).await?;
        let (allowed, note) = self
            .whitelist
            .check_access(&self.http, &profile.username)
            .await;
        profile.whitelisted = allowed;
        profile.invitation_note = note;

        *self.active_mc_token.write().await = Some(mc_access_token.clone());
        *self.active_ms_account_id.write().await = ms_account_id.clone();
        *self.active_premium.write().await = Some(profile.clone());

        if let Ok(entry) = keyring::Entry::new("NoiseLauncher", "mc_session") {
            let _ = entry.set_password(&mc_access_token);
        }

        // Persist non-secret profile metadata + WAM account identifier so Premium stays signed in.
        let persisted = PersistedPremiumSession {
            profile: profile.clone(),
            ms_account_id,
        };
        if let Ok(bytes) = serde_json::to_vec_pretty(&persisted) {
            let _ = atomic_write(&self.premium_session_path, &bytes).await;
        }

        Ok(profile)
    }

    async fn exchange_ms_token_for_mc(
        &self,
        ms_token: &str,
    ) -> LauncherResult<(String, UserProfile)> {
        let (uhs, xbl_token) = authenticate_xbox_live(&self.http, ms_token).await?;
        let mut xsts = authorize_xsts(&self.http, &xbl_token).await?;
        if xsts.uhs.is_empty() {
            xsts.uhs = uhs;
        }

        let mc_auth = login_with_xbox(&self.http, &xsts).await?;
        let owns_mc = verify_java_entitlement(&self.http, &mc_auth.access_token).await?;
        if !owns_mc {
            return Err(LauncherError::Validation(
                "This Microsoft account does not own Minecraft: Java Edition.".into(),
            ));
        }

        let mc_profile = fetch_profile(&self.http, &mc_auth.access_token).await?;
        let avatar_url = mc_profile
            .skins
            .into_iter()
            .find(|s| s.state.eq_ignore_ascii_case("ACTIVE"))
            .map(|s| s.url.replacen("http://", "https://", 1));
        let cape_url = mc_profile
            .capes
            .into_iter()
            .find(|c| c.state.eq_ignore_ascii_case("ACTIVE"))
            .map(|c| c.url.replacen("http://", "https://", 1));

        let profile = UserProfile {
            id: mc_profile.id.clone(),
            username: mc_profile.name,
            uuid: mc_profile.id,
            account_type: "premium".to_string(),
            avatar_url,
            cape_url,
            entitlement_verified: true,
            invitation_note: None,
            whitelisted: true,
        };

        Ok((mc_auth.access_token, profile))
    }

    pub async fn get_active_profile(&self) -> LauncherResult<Option<UserProfile>> {
        if let Some(premium) = self.active_premium.read().await.clone() {
            return Ok(Some(premium));
        }

        if self.premium_session_path.exists() {
            if let Ok(raw) = tokio::fs::read_to_string(&self.premium_session_path).await {
                if let Ok(mut persisted) = serde_json::from_str::<PersistedPremiumSession>(&raw) {
                    let (allowed, note) = self
                        .whitelist
                        .check_access(&self.http, &persisted.profile.username)
                        .await;
                    persisted.profile.whitelisted = allowed;
                    persisted.profile.invitation_note = note;
                    *self.active_ms_account_id.write().await = persisted.ms_account_id;
                    *self.active_premium.write().await = Some(persisted.profile.clone());
                    return Ok(Some(persisted.profile));
                }
            }
        }

        let (active_id, profiles) = self.offline_store.list().await?;
        if let Some(id) = active_id {
            if let Some(off) = profiles.into_iter().find(|p| p.id == id) {
                let (allowed, note) = self.whitelist.check_access(&self.http, &off.username).await;
                return Ok(Some(offline_to_user_profile(off, note, allowed)));
            }
        }
        Ok(None)
    }

    /// Returns the active Minecraft token, silently refreshing via WAM if the app was restarted.
    pub async fn get_or_refresh_premium_token(&self, client_id: &str) -> LauncherResult<String> {
        if let Some(tok) = self.active_mc_token.read().await.clone() {
            return Ok(tok);
        }

        if !client_id.trim().is_empty() {
            let ms_account_id = self.active_ms_account_id.read().await.clone();
            let resp = invoke_bridge(
                "acquire_silent",
                Some(client_id),
                None,
                ms_account_id.as_deref(),
            )
            .await?;

            if resp.ok {
                if let Some(ms_token) = resp.access_token {
                    let (mc_token, profile) = self.exchange_ms_token_for_mc(&ms_token).await?;
                    *self.active_mc_token.write().await = Some(mc_token.clone());
                    *self.active_premium.write().await = Some(profile);
                    return Ok(mc_token);
                }
            }
        }

        if let Some(tok) = keyring::Entry::new("NoiseLauncher", "mc_session")
            .ok()
            .and_then(|e| e.get_password().ok())
        {
            return Ok(tok);
        }

        Err(LauncherError::Validation(
            "Premium session expired. Please sign in with Microsoft again.".into(),
        ))
    }

    pub async fn logout_premium(&self, client_id: Option<&str>) -> LauncherResult<()> {
        let ms_account_id = self.active_ms_account_id.read().await.clone();
        *self.active_premium.write().await = None;
        *self.active_ms_account_id.write().await = None;
        *self.active_mc_token.write().await = None;

        if self.premium_session_path.exists() {
            let _ = tokio::fs::remove_file(&self.premium_session_path).await;
        }
        if let Ok(entry) = keyring::Entry::new("NoiseLauncher", "mc_session") {
            let _ = entry.delete_credential();
        }
        if let Some(cid) = client_id.filter(|s| !s.trim().is_empty()) {
            let _ = invoke_bridge("logout", Some(cid), None, ms_account_id.as_deref()).await;
        }
        Ok(())
    }
}

pub fn resolve_ms_client_id() -> String {
    std::env::var("NOISE_MS_CLIENT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("NOISE_MS_CLIENT_ID").map(str::to_string))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "a578b5ad-ed98-432d-8383-3f7a7db9b863".to_string())
}

pub fn offline_to_user_profile(
    off: OfflineProfile,
    invitation_note: Option<String>,
    whitelisted: bool,
) -> UserProfile {
    UserProfile {
        id: off.id.clone(),
        username: off.username,
        uuid: off.id,
        account_type: "offline".to_string(),
        avatar_url: off.local_skin_path,
        cape_url: None,
        entitlement_verified: false,
        invitation_note,
        whitelisted,
    }
}
