//! Forge loader metadata & installation resolution (targeting Minecraft 1.20.1 Forge).

use serde::Deserialize;

use crate::minecraft::vanilla::{maven_coord_to_path, MojangLibrary};

pub const FORGE_MAVEN_BASE: &str = "https://maven.minecraftforge.net";

/// Forge `install_profile.json` subset inside a Forge installer JAR.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgeInstallProfile {
    pub version: String,
    pub minecraft: String,
    pub json: String,
    #[serde(default)]
    pub libraries: Vec<MojangLibrary>,
}

/// Forge `version.json` embedded inside the Forge installer JAR.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgeVersionJson {
    pub id: String,
    pub inherits_from: String,
    pub main_class: String,
    #[serde(default)]
    pub libraries: Vec<MojangLibrary>,
    pub arguments: Option<crate::minecraft::vanilla::VersionArguments>,
}

/// Returns the official Forge installer Maven URL for a given MC + Forge version pair.
pub fn forge_installer_url(mc_version: &str, forge_version: &str) -> String {
    format!(
        "{FORGE_MAVEN_BASE}/net/minecraftforge/forge/{mc_version}-{forge_version}/forge-{mc_version}-{forge_version}-installer.jar"
    )
}

/// Resolves a Forge library download URL when `downloads.artifact.url` is omitted.
pub fn resolve_forge_library_url(lib: &MojangLibrary) -> Option<String> {
    if let Some(dl) = &lib.downloads {
        if let Some(art) = &dl.artifact {
            if !art.url.is_empty() {
                return Some(art.url.clone());
            }
        }
    }
    let rel = maven_coord_to_path(&lib.name)?;
    let base = lib.url.as_deref().unwrap_or(FORGE_MAVEN_BASE);
    Some(format!("{}/{rel}", base.trim_end_matches('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_forge_1201_installer_url() {
        let url = forge_installer_url("1.20.1", "47.2.0");
        assert_eq!(
            url,
            "https://maven.minecraftforge.net/net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-installer.jar"
        );
    }
}
