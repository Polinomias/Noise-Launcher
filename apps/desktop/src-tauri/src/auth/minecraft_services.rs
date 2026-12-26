//! Minecraft Services authentication, Java Edition entitlement check, and profile retrieval.

use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};

use crate::auth::xbox::XstsSession;
use crate::error::{LauncherError, LauncherResult};

const MC_LOGIN_WITH_XBOX_URL: &str =
    "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_ENTITLEMENTS_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct McXboxLoginRequest {
    identity_token: String,
}

#[derive(Debug, Deserialize)]
pub struct McAuthResponse {
    pub access_token: String,
    pub expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct EntitlementsResponse {
    items: Vec<EntitlementItem>,
}

#[derive(Debug, Deserialize)]
struct EntitlementItem {
    name: String,
}

#[derive(Debug, Deserialize)]
pub struct McProfileResponse {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skins: Vec<McSkin>,
    #[serde(default)]
    pub capes: Vec<McCape>,
}

#[derive(Debug, Deserialize)]
pub struct McSkin {
    pub state: String,
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub struct McCape {
    pub state: String,
    pub url: String,
}

/// Exchanges an XSTS session for a Minecraft Services access token.
pub async fn login_with_xbox(
    client: &Client,
    xsts: &XstsSession,
) -> LauncherResult<McAuthResponse> {
    let payload = McXboxLoginRequest {
        identity_token: format!("XBL3.0 x={};{}", xsts.uhs, xsts.xsts_token),
    };

    let res = client
        .post(MC_LOGIN_WITH_XBOX_URL)
        .json(&payload)
        .send()
        .await
        .map_err(|err| LauncherError::Internal(format!("Minecraft login request failed: {err}")))?;

    if res.status() == StatusCode::FORBIDDEN {
        return Err(LauncherError::Config(
            "Minecraft Services rejected this Client ID (HTTP 403). Ensure the Entra ID app registration is allowlisted via aka.ms/mce-reviewappid.".into(),
        ));
    }

    if !res.status().is_success() {
        return Err(LauncherError::Internal(format!(
            "Minecraft login_with_xbox failed with HTTP {}",
            res.status()
        )));
    }

    res.json::<McAuthResponse>().await.map_err(|err| {
        LauncherError::Internal(format!("Invalid Minecraft auth response: {err}"))
    })
}

/// Verifies that the authenticated account owns Minecraft: Java Edition.
pub async fn verify_java_entitlement(client: &Client, mc_access_token: &str) -> LauncherResult<bool> {
    let res = client
        .get(MC_ENTITLEMENTS_URL)
        .bearer_auth(mc_access_token)
        .send()
        .await
        .map_err(|err| {
            LauncherError::Internal(format!("Entitlement check request failed: {err}"))
        })?;

    if res.status() == StatusCode::UNAUTHORIZED {
        return Err(LauncherError::Validation(
            "Minecraft session expired or invalid".into(),
        ));
    }
    if !res.status().is_success() {
        return Err(LauncherError::Internal(format!(
            "Entitlement service returned HTTP {}",
            res.status()
        )));
    }

    let parsed: EntitlementsResponse = res.json().await.map_err(|err| {
        LauncherError::Internal(format!("Invalid entitlement response: {err}"))
    })?;

    Ok(has_minecraft_java_entitlement(&parsed.items))
}

fn has_minecraft_java_entitlement(items: &[EntitlementItem]) -> bool {
    items
        .iter()
        .any(|item| item.name == "product_minecraft" || item.name == "game_minecraft")
}

/// Fetches the authenticated player's Minecraft profile (UUID, username, active skin & cape).
pub async fn fetch_profile(
    client: &Client,
    mc_access_token: &str,
) -> LauncherResult<McProfileResponse> {
    let res = client
        .get(MC_PROFILE_URL)
        .bearer_auth(mc_access_token)
        .send()
        .await
        .map_err(|err| LauncherError::Internal(format!("Profile request failed: {err}")))?;

    if res.status() == StatusCode::NOT_FOUND {
        return Err(LauncherError::Validation(
            "This account does not have a Minecraft Java profile.".into(),
        ));
    }
    if !res.status().is_success() {
        return Err(LauncherError::Internal(format!(
            "Profile service returned HTTP {}",
            res.status()
        )));
    }

    res.json::<McProfileResponse>()
        .await
        .map_err(|err| LauncherError::Internal(format!("Invalid profile response: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_java_entitlement() {
        let owned = vec![EntitlementItem {
            name: "product_minecraft".into(),
        }];
        let empty: Vec<EntitlementItem> = vec![];
        assert!(has_minecraft_java_entitlement(&owned));
        assert!(!has_minecraft_java_entitlement(&empty));
    }
}
