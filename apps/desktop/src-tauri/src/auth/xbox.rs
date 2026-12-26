//! Xbox Live and XSTS authentication client.

use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, LauncherResult};

const XBL_AUTHENTICATE_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTHORIZE_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MINECRAFT_RELYING_PARTY: &str = "rp://api.minecraftservices.com/";

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XblAuthRequest<'a> {
    properties: XblProperties<'a>,
    relying_party: &'a str,
    token_type: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XblProperties<'a> {
    auth_method: &'a str,
    site_name: &'a str,
    rps_ticket: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XstsAuthRequest<'a> {
    properties: XstsProperties<'a>,
    relying_party: &'a str,
    token_type: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct XstsProperties<'a> {
    sandbox_id: &'a str,
    user_tokens: Vec<&'a str>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxTokenResponse {
    token: String,
    display_claims: XboxDisplayClaims,
}

#[derive(Debug, Deserialize)]
struct XboxDisplayClaims {
    xui: Vec<XboxXuiClaim>,
}

#[derive(Debug, Deserialize)]
struct XboxXuiClaim {
    uhs: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XstsErrorResponse {
    x_err: Option<u64>,
    message: Option<String>,
}

/// Result of Xbox Live + XSTS authentication (kept strictly inside Rust core).
#[derive(Debug, Clone)]
pub struct XstsSession {
    pub uhs: String,
    pub xsts_token: String,
}

/// Exchanges a Microsoft OAuth access token (acquired via WAM) for an Xbox Live token.
pub async fn authenticate_xbox_live(
    client: &Client,
    ms_access_token: &str,
) -> LauncherResult<(String, String)> {
    let payload = XblAuthRequest {
        properties: XblProperties {
            auth_method: "RPS",
            site_name: "user.auth.xboxlive.com",
            rps_ticket: format!("d={ms_access_token}"),
        },
        relying_party: "http://auth.xboxlive.com",
        token_type: "JWT",
    };

    let res = client
        .post(XBL_AUTHENTICATE_URL)
        .header("Accept", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|err| LauncherError::Internal(format!("Xbox Live request failed: {err}")))?;

    if !res.status().is_success() {
        return Err(LauncherError::Internal(format!(
            "Xbox Live authentication failed with HTTP {}",
            res.status()
        )));
    }

    let parsed: XboxTokenResponse = res
        .json()
        .await
        .map_err(|err| LauncherError::Internal(format!("Invalid Xbox Live response: {err}")))?;

    let uhs = parsed
        .display_claims
        .xui
        .into_iter()
        .next()
        .map(|c| c.uhs)
        .ok_or_else(|| LauncherError::Internal("Missing Xbox user hash (uhs)".into()))?;

    Ok((uhs, parsed.token))
}

/// Exchanges an Xbox Live token for an XSTS token scoped to Minecraft Services.
pub async fn authorize_xsts(client: &Client, xbl_token: &str) -> LauncherResult<XstsSession> {
    let payload = XstsAuthRequest {
        properties: XstsProperties {
            sandbox_id: "RETAIL",
            user_tokens: vec![xbl_token],
        },
        relying_party: MINECRAFT_RELYING_PARTY,
        token_type: "JWT",
    };

    let res = client
        .post(XSTS_AUTHORIZE_URL)
        .header("Accept", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|err| LauncherError::Internal(format!("XSTS request failed: {err}")))?;

    if res.status().is_success() {
        let parsed: XboxTokenResponse = res
            .json()
            .await
            .map_err(|err| LauncherError::Internal(format!("Invalid XSTS response: {err}")))?;
        let uhs = parsed
            .display_claims
            .xui
            .into_iter()
            .next()
            .map(|c| c.uhs)
            .ok_or_else(|| LauncherError::Internal("Missing XSTS user hash (uhs)".into()))?;

        return Ok(XstsSession {
            uhs,
            xsts_token: parsed.token,
        });
    }

    let status = res.status();
    let err_body = res.text().await.unwrap_or_default();
    if let Ok(xerr) = serde_json::from_str::<XstsErrorResponse>(&err_body) {
        if let Some(code) = xerr.x_err {
            return Err(LauncherError::Validation(map_xsts_error_code(code)));
        }
    }

    Err(LauncherError::Internal(format!(
        "XSTS authorization failed with HTTP {status}"
    )))
}

pub fn map_xsts_error_code(code: u64) -> String {
    match code {
        2148916233 => "This Microsoft account does not have an Xbox Live profile.".into(),
        2148916235 => "Xbox Live is not available in this country/region.".into(),
        2148916236 | 2148916237 => {
            "Adult verification is required on this Xbox Live account.".into()
        }
        2148916238 => {
            "Child account must be added to a Microsoft Family before signing in.".into()
        }
        other => format!("XSTS rejected authentication (code {other})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_xsts_codes() {
        assert!(map_xsts_error_code(2148916233).contains("Xbox Live profile"));
        assert!(map_xsts_error_code(2148916235).contains("country/region"));
        assert!(map_xsts_error_code(2148916238).contains("Child account"));
    }
}
