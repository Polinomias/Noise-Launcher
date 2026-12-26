use serde::Serialize;
use thiserror::Error;

/// Domain-level error type for Noise Launcher's Rust core.
#[derive(Debug, Error)]
pub enum LauncherError {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Internal error: {0}")]
    Internal(String),
}

/// Serialized error payload returned across the Tauri IPC boundary.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl From<LauncherError> for CommandError {
    fn from(err: LauncherError) -> Self {
        let code = match &err {
            LauncherError::Config(_) => "CONFIG_ERROR",
            LauncherError::Validation(_) => "VALIDATION_ERROR",
            LauncherError::Io(_) => "IO_ERROR",
            LauncherError::Serialization(_) => "SERIALIZATION_ERROR",
            LauncherError::Internal(_) => "INTERNAL_ERROR",
        };
        Self {
            code,
            message: err.to_string(),
        }
    }
}

pub type LauncherResult<T> = Result<T, LauncherError>;
