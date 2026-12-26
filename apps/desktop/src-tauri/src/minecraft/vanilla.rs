//! Mojang official version manifest and Vanilla Minecraft metadata models.

use serde::Deserialize;

pub const MOJANG_VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const MOJANG_RESOURCES_BASE_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Deserialize)]
pub struct MojangVersionManifest {
    pub versions: Vec<MojangVersionEntry>,
}

#[derive(Debug, Deserialize)]
pub struct MojangVersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub release_type: String,
    pub url: String,
    pub sha1: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MojangVersionJson {
    pub id: String,
    pub main_class: String,
    pub asset_index: AssetIndexRef,
    pub downloads: VersionDownloads,
    pub libraries: Vec<MojangLibrary>,
    pub arguments: Option<VersionArguments>,
    pub minecraft_arguments: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub struct VersionDownloads {
    pub client: DownloadArtifact,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DownloadArtifact {
    pub path: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub struct MojangLibrary {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Vec<OsRule>,
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<DownloadArtifact>,
}

#[derive(Debug, Deserialize)]
pub struct OsRule {
    pub action: String,
    pub os: Option<OsMatch>,
}

#[derive(Debug, Deserialize)]
pub struct OsMatch {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VersionArguments {
    #[serde(default)]
    pub game: Vec<serde_json::Value>,
    #[serde(default)]
    pub jvm: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct AssetIndexJson {
    pub objects: std::collections::HashMap<String, AssetObject>,
}

#[derive(Debug, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// Evaluates Mojang library OS rules for the current host OS.
pub fn library_allowed_on_host(rules: &[OsRule]) -> bool {
    if rules.is_empty() {
        return true;
    }

    let current_os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    };

    let mut allowed = false;
    for rule in rules {
        let os_matches = match &rule.os {
            None => true,
            Some(m) => m.name.as_deref().map_or(true, |n| n == current_os),
        };
        if os_matches {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

/// Converts a Maven coordinate (`group:artifact:version[:classifier]`) into a relative `.jar` path.
pub fn maven_coord_to_path(coord: &str) -> Option<String> {
    let parts: Vec<&str> = coord.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group_path = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    if let Some(classifier) = parts.get(3) {
        let clean_cls = classifier.split('@').next().unwrap_or(classifier);
        Some(format!(
            "{group_path}/{artifact}/{version}/{artifact}-{version}-{clean_cls}.jar"
        ))
    } else {
        Some(format!(
            "{group_path}/{artifact}/{version}/{artifact}-{version}.jar"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_maven_coordinates() {
        assert_eq!(
            maven_coord_to_path("net.minecraftforge:forge:1.20.1-47.2.0:universal").as_deref(),
            Some("net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-universal.jar")
        );
        assert_eq!(
            maven_coord_to_path("com.google.guava:guava:31.1-jre").as_deref(),
            Some("com/google/guava/guava/31.1-jre/guava-31.1-jre.jar")
        );
    }
}
