//! Java runtime detection, version parsing, and compatibility checks.

use std::path::{Path, PathBuf};
use serde::Serialize;
use tokio::process::Command;

use crate::error::{LauncherError, LauncherResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInstallation {
    pub path: String,
    pub major_version: u32,
    pub raw_version: String,
    pub vendor: Option<String>,
}

/// Scans standard Windows/Unix Java locations + `JAVA_HOME` + `PATH` for compatible runtimes.
pub async fn detect_java_installations() -> Vec<JavaInstallation> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        candidates.push(PathBuf::from(java_home).join("bin").join(java_bin_name()));
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let bin = dir.join(java_bin_name());
            if bin.exists() {
                candidates.push(bin);
            }
        }
    }

    #[cfg(windows)]
    {
        for root in [
            r"C:\Program Files\Eclipse Adoptium",
            r"C:\Program Files\Java",
            r"C:\Program Files\Microsoft",
            r"C:\Program Files\Zulu",
        ] {
            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries.flatten() {
                    let bin = entry.path().join("bin").join(java_bin_name());
                    if bin.exists() {
                        candidates.push(bin);
                    }
                }
            }
        }
    }

    candidates.sort();
    candidates.dedup();

    let mut results = Vec::new();
    for path in candidates {
        if let Ok(info) = inspect_java_executable(&path).await {
            results.push(info);
        }
    }
    results
}

/// Selects the best Java installation matching `required_major` (e.g. 17 for Minecraft 1.20.1).
pub async fn resolve_java_for_version(
    configured_path: Option<&str>,
    required_major: u32,
) -> LauncherResult<JavaInstallation> {
    if let Some(custom) = configured_path.filter(|s| !s.trim().is_empty()) {
        let info = inspect_java_executable(Path::new(custom)).await?;
        if info.major_version != required_major {
            return Err(LauncherError::Validation(format!(
                "Configured Java at '{}' is Java {}, but Java {} is required.",
                custom, info.major_version, required_major
            )));
        }
        return Ok(info);
    }

    let found = detect_java_installations().await;
    found
        .into_iter()
        .find(|j| j.major_version == required_major)
        .ok_or_else(|| {
            LauncherError::Config(format!(
                "No Java {required_major} runtime detected. Install Java {required_major} or set its path in Settings."
            ))
        })
}

/// Executes `<java> -version` and parses the major version.
pub async fn inspect_java_executable(path: &Path) -> LauncherResult<JavaInstallation> {
    if !path.exists() {
        return Err(LauncherError::Validation(format!(
            "Java executable does not exist: {}",
            path.display()
        )));
    }

    let output = Command::new(path)
        .arg("-version")
        .output()
        .await
        .map_err(|err| {
            LauncherError::Internal(format!(
                "Failed to execute '{}': {err}",
                path.display()
            ))
        })?;

    // `java -version` writes to stderr on HotSpot/OpenJDK.
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let combined = if stderr.trim().is_empty() {
        stdout.as_ref()
    } else {
        stderr.as_ref()
    };

    let raw_version = extract_version_string(combined).ok_or_else(|| {
        LauncherError::Internal(format!(
            "Could not parse Java version from '{}'",
            path.display()
        ))
    })?;
    let major_version = parse_java_major(&raw_version).ok_or_else(|| {
        LauncherError::Internal(format!("Invalid Java version string: {raw_version}"))
    })?;

    Ok(JavaInstallation {
        path: path.to_string_lossy().into_owned(),
        major_version,
        raw_version,
        vendor: None,
    })
}

pub fn extract_version_string(output: &str) -> Option<String> {
    let first_quote = output.find('"')?;
    let rest = &output[first_quote + 1..];
    let second_quote = rest.find('"')?;
    Some(rest[..second_quote].to_string())
}

pub fn parse_java_major(raw: &str) -> Option<u32> {
    let clean = raw.split(['-', '_']).next()?;
    let mut parts = clean.split('.');
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

fn java_bin_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_and_legacy_java_versions() {
        let out_17 = "openjdk version \"17.0.11\" 2024-04-16\nOpenJDK Runtime Environment Temurin-17.0.11+9";
        assert_eq!(extract_version_string(out_17).as_deref(), Some("17.0.11"));
        assert_eq!(parse_java_major("17.0.11"), Some(17));
        assert_eq!(parse_java_major("1.8.0_412"), Some(8));
        assert_eq!(parse_java_major("21.0.2-ea"), Some(21));
    }
}
