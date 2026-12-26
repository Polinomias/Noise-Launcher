//! Safe filesystem operations, isolated instance layout, and streaming SHA-256 verification.

use std::path::{Component, Path, PathBuf};
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;

use crate::error::{LauncherError, LauncherResult};

/// Subdirectories created for every isolated Minecraft instance.
const INSTANCE_SUBDIRS: &[&str] = &[
    "mods",
    "config",
    "resourcepacks",
    "shaderpacks",
    "saves",
    "logs",
    "libraries",
    "assets",
];

/// Resolves `relative` under `base` while rejecting any path traversal or rooted components.
pub fn resolve_safe_path(base: &Path, relative: &Path) -> LauncherResult<PathBuf> {
    if relative.as_os_str().is_empty() {
        return Err(LauncherError::Validation("Relative path cannot be empty".into()));
    }

    let mut clean = PathBuf::new();
    for component in relative.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(LauncherError::Validation(format!(
                    "Unsafe path component rejected: {}",
                    relative.display()
                )));
            }
        }
    }

    Ok(base.join(clean))
}

/// Validates an instance identifier (lowercase alphanumeric, `-`, `_`, 1..=64 chars).
pub fn validate_instance_id(instance_id: &str) -> LauncherResult<()> {
    let valid = !instance_id.is_empty()
        && instance_id.len() <= 64
        && instance_id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !valid {
        return Err(LauncherError::Validation(format!(
            "Invalid instance identifier: {instance_id}"
        )));
    }
    Ok(())
}

/// Creates the isolated directory tree for a Minecraft instance and returns its root path.
pub async fn ensure_instance_layout(
    instances_dir: &Path,
    instance_id: &str,
) -> LauncherResult<PathBuf> {
    validate_instance_id(instance_id)?;
    let root = resolve_safe_path(instances_dir, Path::new(instance_id))?;
    tokio::fs::create_dir_all(&root).await?;
    for subdir in INSTANCE_SUBDIRS {
        tokio::fs::create_dir_all(root.join(subdir)).await?;
    }
    Ok(root)
}

/// Writes `bytes` atomically via a temporary `.tmp` sibling file before renaming.
pub async fn atomic_write(path: &Path, bytes: &[u8]) -> LauncherResult<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);

    tokio::fs::write(&tmp_path, bytes).await?;
    tokio::fs::rename(&tmp_path, path).await?;
    Ok(())
}

/// Computes the lowercase hex SHA-256 digest of a file using buffered streaming I/O.
pub async fn compute_sha256_file(path: &Path) -> LauncherResult<String> {
    let file = tokio::fs::File::open(path).await?;
    let mut reader = tokio::io::BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];

    loop {
        let read = reader.read(&mut buf).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }

    Ok(hex::encode(hasher.finalize()))
}

/// Verifies that `path` matches `expected_hex` (case-insensitive SHA-256).
pub async fn verify_sha256_file(path: &Path, expected_hex: &str) -> LauncherResult<bool> {
    let actual = compute_sha256_file(path).await?;
    Ok(actual.eq_ignore_ascii_case(expected_hex.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal() {
        let base = Path::new("C:\\NoiseLauncher\\instances");
        assert!(resolve_safe_path(base, Path::new("../secret.txt")).is_err());
        assert!(resolve_safe_path(base, Path::new("pack/../../etc/passwd")).is_err());
        assert!(resolve_safe_path(base, Path::new("/abs/path")).is_err());
        assert!(resolve_safe_path(base, Path::new("")).is_err());
    }

    #[test]
    fn accepts_normal_relative_paths() {
        let base = Path::new("instances");
        let resolved = resolve_safe_path(base, Path::new("survival-series/mods/jei.jar"))
            .expect("valid relative path");
        assert_eq!(resolved, PathBuf::from("instances/survival-series/mods/jei.jar"));
    }

    #[tokio::test]
    async fn computes_and_verifies_sha256() {
        let unique = uuid::Uuid::new_v4().to_string();
        let tmp = std::env::temp_dir().join(format!("noise_fs_{unique}.bin"));
        atomic_write(&tmp, b"noise-launcher-test")
            .await
            .expect("atomic write");

        let digest = compute_sha256_file(&tmp).await.expect("hash file");
        assert_eq!(digest.len(), 64);
        assert!(verify_sha256_file(&tmp, &digest.to_uppercase())
            .await
            .expect("verify match"));
        assert!(!verify_sha256_file(&tmp, &"0".repeat(64))
            .await
            .expect("verify mismatch"));

        let _ = tokio::fs::remove_file(&tmp).await;
    }
}
