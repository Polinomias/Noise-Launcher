//! Restricted Windows Named Pipe IPC client for `NoiseAuthBridge.exe`.

use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use crate::error::{LauncherError, LauncherResult};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BridgeRequest<'a> {
    id: String,
    action: &'a str,
    client_id: Option<&'a str>,
    parent_hwnd: Option<i64>,
    account_id: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeResponse {
    pub id: String,
    pub ok: bool,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub wam_available: Option<bool>,
    pub access_token: Option<String>,
    pub account_id: Option<String>,
    pub username: Option<String>,
    pub expires_on: Option<String>,
}

/// Locates `NoiseAuthBridge.exe` adjacent to the launcher executable or in dev build output.
pub fn resolve_bridge_executable() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("NoiseAuthBridge.exe");
            if sibling.exists() {
                return Some(sibling);
            }
            let in_resources = dir.join("resources").join("NoiseAuthBridge.exe");
            if in_resources.exists() {
                return Some(in_resources);
            }
        }
    }

    let dev_release = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../auth-bridge/bin/Release/net8.0-windows10.0.19041.0/NoiseAuthBridge.exe");
    if dev_release.exists() {
        return Some(dev_release);
    }

    let dev_debug = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../auth-bridge/bin/Debug/net8.0-windows10.0.19041.0/NoiseAuthBridge.exe");
    if dev_debug.exists() {
        return Some(dev_debug);
    }

    None
}

#[cfg(windows)]
pub async fn invoke_bridge(
    action: &str,
    client_id: Option<&str>,
    parent_hwnd: Option<i64>,
    account_id: Option<&str>,
) -> LauncherResult<BridgeResponse> {
    use std::process::Stdio;
    use std::time::Duration;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::windows::named_pipe::ClientOptions;
    use tokio::process::Command;

    let exe = resolve_bridge_executable().ok_or_else(|| {
        LauncherError::Config(
            "NoiseAuthBridge.exe not found. Build apps/auth-bridge first.".into(),
        )
    })?;

    let pipe_name = format!("noise-auth-{}", Uuid::new_v4());
    let pipe_path = format!(r"\\.\pipe\{pipe_name}");

    info!(
        exe = %exe.display(),
        pipe = %pipe_name,
        action = %action,
        "Spawning NoiseAuthBridge process"
    );

    let mut cmd = Command::new(&exe);
    cmd.args(["--pipe", &pipe_name])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|err| {
        LauncherError::Internal(format!("Failed to launch auth bridge: {err}"))
    })?;

    let pid = child.id();
    info!(pid = ?pid, pipe = %pipe_name, "NoiseAuthBridge spawned");

    let stderr_handle = child.stderr.take();
    let stdout_handle = child.stdout.take();

    let mut client = None;
    let mut last_open_err = None;
    for attempt in 1..=60 {
        if let Ok(Some(exit_status)) = child.try_wait() {
            let mut stderr_text = String::new();
            if let Some(mut err_stream) = stderr_handle {
                let _ = err_stream.read_to_string(&mut stderr_text).await;
            }
            error!(
                pid = ?pid,
                exit_code = ?exit_status.code(),
                stderr = %stderr_text.trim(),
                "NoiseAuthBridge exited prematurely before opening named pipe"
            );
            return Err(LauncherError::Internal(format!(
                "NoiseAuthBridge exited prematurely (code {:?}): {}",
                exit_status.code(),
                stderr_text.trim()
            )));
        }

        match ClientOptions::new().open(&pipe_path) {
            Ok(c) => {
                debug!(attempt, pipe = %pipe_name, "Connected to NoiseAuthBridge named pipe");
                client = Some(c);
                break;
            }
            Err(err) => {
                last_open_err = Some(err.to_string());
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }

    if let Some(err_stream) = stderr_handle {
        tokio::spawn(async move {
            let mut lines = BufReader::new(err_stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                debug!(target: "auth_bridge_stderr", "{line}");
            }
        });
    }
    if let Some(out_stream) = stdout_handle {
        tokio::spawn(async move {
            let mut lines = BufReader::new(out_stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                debug!(target: "auth_bridge_stdout", "{line}");
            }
        });
    }

    let mut pipe = client.ok_or_else(|| {
        warn!(
            pid = ?pid,
            pipe = %pipe_name,
            last_error = ?last_open_err,
            "Timed out connecting to NoiseAuthBridge named pipe"
        );
        LauncherError::Internal(format!(
            "Timed out connecting to NoiseAuthBridge named pipe ({})",
            last_open_err.unwrap_or_else(|| "unknown error".into())
        ))
    })?;

    let req = BridgeRequest {
        id: Uuid::new_v4().to_string(),
        action,
        client_id,
        parent_hwnd,
        account_id,
    };

    let mut line = serde_json::to_string(&req)?;
    line.push('\n');
    pipe.write_all(line.as_bytes()).await?;
    pipe.flush().await?;

    let mut reader = BufReader::new(pipe);
    let mut resp_line = String::new();
    reader.read_line(&mut resp_line).await?;
    drop(reader);
    let _ = child.wait().await;

    let parsed: BridgeResponse = serde_json::from_str(resp_line.trim())?;
    info!(
        action = %action,
        ok = parsed.ok,
        error_code = ?parsed.error_code,
        "Received response from NoiseAuthBridge"
    );
    Ok(parsed)
}

#[cfg(not(windows))]
pub async fn invoke_bridge(
    _action: &str,
    _client_id: Option<&str>,
    _parent_hwnd: Option<i64>,
    _account_id: Option<&str>,
) -> LauncherResult<BridgeResponse> {
    Err(LauncherError::Config(
        "Windows Web Account Manager (WAM) is only supported on Windows 10/11.".into(),
    ))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bridge_check_wam_succeeds_over_named_pipe() {
        if resolve_bridge_executable().is_none() {
            return;
        }
        let resp = invoke_bridge("check_wam", None, None, None)
            .await
            .expect("bridge IPC should succeed");
        assert!(resp.ok);
        assert_eq!(resp.wam_available, Some(true));
    }
}
