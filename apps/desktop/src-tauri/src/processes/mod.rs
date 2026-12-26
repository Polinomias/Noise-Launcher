//! Game process lifecycle management, log streaming, and crash detection.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, RwLock};
use tracing::{error, info, warn};

use crate::error::{LauncherError, LauncherResult};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProcessState {
    Starting,
    Running,
    Exited,
    Crashed,
    Stopped,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessStatusEvent {
    pub instance_id: String,
    pub pid: Option<u32>,
    pub state: ProcessState,
    pub exit_code: Option<i32>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessLogEvent {
    pub instance_id: String,
    pub stream: String,
    pub line: String,
}

struct ActiveProcess {
    pid: Option<u32>,
    child: Arc<Mutex<Child>>,
    stopped_by_user: Arc<std::sync::atomic::AtomicBool>,
}

/// Tracks and controls launched Minecraft JVM processes.
pub struct ProcessManager {
    active: Arc<RwLock<HashMap<String, ActiveProcess>>>,
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            active: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Returns `true` if the given `instance_id` currently has a tracked running process.
    pub async fn is_running(&self, instance_id: &str) -> bool {
        self.active.read().await.contains_key(instance_id)
    }

    /// Spawns a process for `instance_id` and monitors its lifecycle asynchronously.
    pub async fn spawn_instance<F, L>(
        &self,
        instance_id: String,
        program: &Path,
        args: &[String],
        working_dir: &Path,
        on_status: F,
        on_log: L,
    ) -> LauncherResult<Option<u32>>
    where
        F: Fn(ProcessStatusEvent) + Send + Sync + 'static,
        L: Fn(ProcessLogEvent) + Send + Sync + 'static,
    {
        if self.is_running(&instance_id).await {
            return Err(LauncherError::Validation(format!(
                "Instance '{instance_id}' is already running"
            )));
        }

        on_status(ProcessStatusEvent {
            instance_id: instance_id.clone(),
            pid: None,
            state: ProcessState::Starting,
            exit_code: None,
            message: None,
        });

        let mut cmd = Command::new(program);
        cmd.args(args)
            .current_dir(working_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(false);
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|err| {
            LauncherError::Internal(format!(
                "Failed to spawn '{}': {err}",
                program.display()
            ))
        })?;

        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let child_arc = Arc::new(Mutex::new(child));
        let stopped_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));

        {
            let mut guard = self.active.write().await;
            guard.insert(
                instance_id.clone(),
                ActiveProcess {
                    pid,
                    child: Arc::clone(&child_arc),
                    stopped_by_user: Arc::clone(&stopped_flag),
                },
            );
        }

        on_status(ProcessStatusEvent {
            instance_id: instance_id.clone(),
            pid,
            state: ProcessState::Running,
            exit_code: None,
            message: None,
        });

        let log_cb = Arc::new(on_log);

        if let Some(out) = stdout {
            let id_clone = instance_id.clone();
            let log_out = Arc::clone(&log_cb);
            tokio::spawn(async move {
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    info!(instance = %id_clone, stream = "stdout", "{line}");
                    log_out(ProcessLogEvent {
                        instance_id: id_clone.clone(),
                        stream: "stdout".to_string(),
                        line,
                    });
                }
            });
        }

        if let Some(err) = stderr {
            let id_clone = instance_id.clone();
            let log_err = Arc::clone(&log_cb);
            tokio::spawn(async move {
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    warn!(instance = %id_clone, stream = "stderr", "{line}");
                    log_err(ProcessLogEvent {
                        instance_id: id_clone.clone(),
                        stream: "stderr".to_string(),
                        line,
                    });
                }
            });
        }

        let active_map = Arc::clone(&self.active);
        let id_wait = instance_id.clone();
        tokio::spawn(async move {
            let status_res = {
                let mut guard = child_arc.lock().await;
                guard.wait().await
            };

            active_map.write().await.remove(&id_wait);
            let was_stopped = stopped_flag.load(std::sync::atomic::Ordering::SeqCst);

            match status_res {
                Ok(exit) => {
                    let code = exit.code();
                    let state = if was_stopped {
                        ProcessState::Stopped
                    } else if exit.success() {
                        ProcessState::Exited
                    } else {
                        ProcessState::Crashed
                    };
                    on_status(ProcessStatusEvent {
                        instance_id: id_wait,
                        pid,
                        state,
                        exit_code: code,
                        message: None,
                    });
                }
                Err(err) => {
                    error!(instance = %id_wait, error = %err, "Failed waiting for child process");
                    on_status(ProcessStatusEvent {
                        instance_id: id_wait,
                        pid,
                        state: ProcessState::Crashed,
                        exit_code: None,
                        message: Some(err.to_string()),
                    });
                }
            }
        });

        Ok(pid)
    }

    /// Terminates a running instance process by `instance_id`.
    pub async fn stop_instance(&self, instance_id: &str) -> LauncherResult<bool> {
        let entry = {
            let guard = self.active.read().await;
            guard.get(instance_id).map(|p| {
                (
                    p.pid,
                    Arc::clone(&p.child),
                    Arc::clone(&p.stopped_by_user),
                )
            })
        };

        let Some((pid, child_arc, stopped_flag)) = entry else {
            return Ok(false);
        };

        stopped_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        let mut child = child_arc.lock().await;
        child.kill().await.map_err(|err| {
            LauncherError::Internal(format!("Failed to stop process {pid:?}: {err}"))
        })?;
        info!(instance = %instance_id, pid = ?pid, "Stopped instance process");
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stop_unknown_instance_returns_false() {
        let mgr = ProcessManager::new();
        let stopped = mgr
            .stop_instance("non-existent")
            .await
            .expect("stop call succeeds");
        assert!(!stopped);
    }
}
