//! Asynchronous download manager with bounded concurrency, HTTP Range resume,
//! streaming disk I/O, SHA-256 verification, and cancellation support.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::sync::{RwLock, Semaphore};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use crate::error::{LauncherError, LauncherResult};
use crate::fs::verify_sha256_file;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DownloadTaskState {
    Queued,
    Downloading,
    Verifying,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTaskStatus {
    pub id: String,
    pub label: String,
    pub url: String,
    pub state: DownloadTaskState,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bytes_per_sec: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressSnapshot {
    pub active_count: usize,
    pub queued_count: usize,
    pub total_bytes_downloaded: u64,
    pub total_bytes_remaining: Option<u64>,
    pub aggregate_speed_bytes_per_sec: u64,
    pub tasks: Vec<DownloadTaskStatus>,
}

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub id: String,
    pub label: String,
    pub url: String,
    pub destination: PathBuf,
    pub expected_sha256: Option<String>,
    pub max_retries: u8,
}

struct ManagedTask {
    status: DownloadTaskStatus,
    cancel_token: CancellationToken,
}

/// Manages concurrent file downloads with resume and SHA-256 verification.
pub struct DownloadManager {
    client: Client,
    semaphore: Arc<Semaphore>,
    tasks: Arc<RwLock<HashMap<String, ManagedTask>>>,
}

impl DownloadManager {
    pub fn new(concurrency: usize) -> LauncherResult<Self> {
        let client = Client::builder()
            .user_agent(concat!("NoiseLauncher/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|err| LauncherError::Internal(format!("HTTP client init failed: {err}")))?;

        Ok(Self {
            client,
            semaphore: Arc::new(Semaphore::new(concurrency.clamp(1, 16))),
            tasks: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Returns a point-in-time snapshot of all tracked download tasks.
    pub async fn snapshot(&self) -> DownloadProgressSnapshot {
        let guard = self.tasks.read().await;
        let mut active_count = 0usize;
        let mut queued_count = 0usize;
        let mut total_bytes_downloaded = 0u64;
        let mut remaining_known = true;
        let mut total_bytes_remaining = 0u64;
        let mut aggregate_speed = 0u64;

        let mut tasks = Vec::with_capacity(guard.len());
        for entry in guard.values() {
            let s = &entry.status;
            match s.state {
                DownloadTaskState::Downloading | DownloadTaskState::Verifying => {
                    active_count += 1;
                    aggregate_speed += s.speed_bytes_per_sec;
                }
                DownloadTaskState::Queued => queued_count += 1,
                _ => {}
            }
            total_bytes_downloaded += s.downloaded_bytes;
            if matches!(
                s.state,
                DownloadTaskState::Queued
                    | DownloadTaskState::Downloading
                    | DownloadTaskState::Verifying
            ) {
                match s.total_bytes {
                    Some(total) => {
                        total_bytes_remaining += total.saturating_sub(s.downloaded_bytes);
                    }
                    None => remaining_known = false,
                }
            }
            tasks.push(s.clone());
        }

        DownloadProgressSnapshot {
            active_count,
            queued_count,
            total_bytes_downloaded,
            total_bytes_remaining: if remaining_known {
                Some(total_bytes_remaining)
            } else {
                None
            },
            aggregate_speed_bytes_per_sec: aggregate_speed,
            tasks,
        }
    }

    /// Requests cancellation of an active or queued download by task ID.
    pub async fn cancel(&self, task_id: &str) -> LauncherResult<bool> {
        let mut guard = self.tasks.write().await;
        let Some(task) = guard.get_mut(task_id) else {
            return Ok(false);
        };
        task.cancel_token.cancel();
        if matches!(
            task.status.state,
            DownloadTaskState::Queued | DownloadTaskState::Downloading
        ) {
            task.status.state = DownloadTaskState::Cancelled;
            task.status.speed_bytes_per_sec = 0;
        }
        Ok(true)
    }

    /// Enqueues and executes a single download, returning the final destination path.
    pub async fn download_file<F>(
        &self,
        req: DownloadRequest,
        on_progress: F,
    ) -> LauncherResult<PathBuf>
    where
        F: Fn(DownloadTaskStatus) + Send + Sync + 'static,
    {
        let cancel_token = CancellationToken::new();
        {
            let mut guard = self.tasks.write().await;
            guard.insert(
                req.id.clone(),
                ManagedTask {
                    status: DownloadTaskStatus {
                        id: req.id.clone(),
                        label: req.label.clone(),
                        url: req.url.clone(),
                        state: DownloadTaskState::Queued,
                        downloaded_bytes: 0,
                        total_bytes: None,
                        speed_bytes_per_sec: 0,
                        error: None,
                    },
                    cancel_token: cancel_token.clone(),
                },
            );
        }

        let _permit = tokio::select! {
            _ = cancel_token.cancelled() => {
                self.mark_cancelled(&req.id).await;
                return Err(LauncherError::Internal("Download cancelled".into()));
            }
            permit = self.semaphore.acquire() => {
                permit.map_err(|_| LauncherError::Internal("Download semaphore closed".into()))?
            }
        };

        let mut attempt = 0u8;
        loop {
            if cancel_token.is_cancelled() {
                self.mark_cancelled(&req.id).await;
                return Err(LauncherError::Internal("Download cancelled".into()));
            }

            match self
                .execute_attempt(&req, &cancel_token, &on_progress)
                .await
            {
                Ok(path) => return Ok(path),
                Err(err) if cancel_token.is_cancelled() => {
                    self.mark_cancelled(&req.id).await;
                    return Err(err);
                }
                Err(err) if attempt < req.max_retries => {
                    attempt += 1;
                    let backoff = Duration::from_millis(250 * 2u64.pow(u32::from(attempt - 1)));
                    warn!(
                        task_id = %req.id,
                        attempt,
                        error = %err,
                        "Retrying download after backoff"
                    );
                    tokio::select! {
                        _ = cancel_token.cancelled() => {
                            self.mark_cancelled(&req.id).await;
                            return Err(LauncherError::Internal("Download cancelled".into()));
                        }
                        _ = tokio::time::sleep(backoff) => {}
                    }
                }
                Err(err) => {
                    self.update_task(&req.id, |s| {
                        s.state = DownloadTaskState::Failed;
                        s.speed_bytes_per_sec = 0;
                        s.error = Some(err.to_string());
                    })
                    .await;
                    return Err(err);
                }
            }
        }
    }

    async fn execute_attempt<F>(
        &self,
        req: &DownloadRequest,
        cancel_token: &CancellationToken,
        on_progress: &F,
    ) -> LauncherResult<PathBuf>
    where
        F: Fn(DownloadTaskStatus) + Send + Sync,
    {
        if let Some(parent) = req.destination.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let part_path = part_file_path(&req.destination);
        let existing_len = match tokio::fs::metadata(&part_path).await {
            Ok(meta) => meta.len(),
            Err(_) => 0,
        };

        let mut request_builder = self.client.get(&req.url);
        if existing_len > 0 {
            request_builder = request_builder.header(RANGE, format!("bytes={existing_len}-"));
        }

        let response = tokio::select! {
            _ = cancel_token.cancelled() => {
                return Err(LauncherError::Internal("Download cancelled".into()));
            }
            res = request_builder.send() => {
                res.map_err(|err| LauncherError::Internal(format!("HTTP request failed: {err}")))?
            }
        };

        let status = response.status();
        if !status.is_success() && status != StatusCode::PARTIAL_CONTENT {
            return Err(LauncherError::Internal(format!(
                "Server returned HTTP {status} for {}",
                req.url
            )));
        }

        let (resume_from, total_bytes) = if status == StatusCode::PARTIAL_CONTENT {
            let total = parse_total_from_content_range(&response)
                .or_else(|| response.content_length().map(|len| existing_len + len));
            (existing_len, total)
        } else {
            let total = response
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());
            (0u64, total)
        };

        let mut file = if resume_from > 0 {
            tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&part_path)
                .await?
        } else {
            tokio::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&part_path)
                .await?
        };

        let mut downloaded = resume_from;
        let started = Instant::now();
        let mut last_emit = Instant::now();

        if let Some(s) = self
            .update_task(&req.id, |s| {
                s.state = DownloadTaskState::Downloading;
                s.downloaded_bytes = downloaded;
                s.total_bytes = total_bytes;
                s.error = None;
            })
            .await
        {
            on_progress(s);
        }

        let mut stream = response.bytes_stream();
        loop {
            let chunk = tokio::select! {
                _ = cancel_token.cancelled() => {
                    file.flush().await?;
                    return Err(LauncherError::Internal("Download cancelled".into()));
                }
                next = stream.next() => next,
            };

            match chunk {
                Some(Ok(bytes)) => {
                    file.write_all(&bytes).await?;
                    downloaded += bytes.len() as u64;

                    if last_emit.elapsed() >= Duration::from_millis(120) {
                        let elapsed = started.elapsed().as_secs_f64().max(0.001);
                        let speed = ((downloaded - resume_from) as f64 / elapsed) as u64;
                        if let Some(s) = self
                            .update_task(&req.id, |s| {
                                s.downloaded_bytes = downloaded;
                                s.total_bytes = total_bytes;
                                s.speed_bytes_per_sec = speed;
                            })
                            .await
                        {
                            on_progress(s);
                        }
                        last_emit = Instant::now();
                    }
                }
                Some(Err(err)) => {
                    file.flush().await?;
                    return Err(LauncherError::Internal(format!(
                        "Stream read error: {err}"
                    )));
                }
                None => break,
            }
        }

        file.flush().await?;
        drop(file);

        if let Some(expected_sha256) = &req.expected_sha256 {
            if let Some(s) = self
                .update_task(&req.id, |s| {
                    s.state = DownloadTaskState::Verifying;
                    s.downloaded_bytes = downloaded;
                    s.speed_bytes_per_sec = 0;
                })
                .await
            {
                on_progress(s);
            }

            let valid = verify_sha256_file(&part_path, expected_sha256).await?;
            if !valid {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(LauncherError::Validation(format!(
                    "SHA-256 verification failed for {}",
                    req.label
                )));
            }
        }

        tokio::fs::rename(&part_path, &req.destination).await?;
        info!(task_id = %req.id, bytes = downloaded, "Download completed");

        if let Some(s) = self
            .update_task(&req.id, |s| {
                s.state = DownloadTaskState::Completed;
                s.downloaded_bytes = downloaded;
                s.total_bytes = Some(downloaded);
                s.speed_bytes_per_sec = 0;
            })
            .await
        {
            on_progress(s);
        }

        debug!(path = %req.destination.display(), "Saved verified file");
        Ok(req.destination.clone())
    }

    async fn mark_cancelled(&self, task_id: &str) {
        self.update_task(task_id, |s| {
            s.state = DownloadTaskState::Cancelled;
            s.speed_bytes_per_sec = 0;
        })
        .await;
    }

    async fn update_task<F>(&self, task_id: &str, mutate: F) -> Option<DownloadTaskStatus>
    where
        F: FnOnce(&mut DownloadTaskStatus),
    {
        let mut guard = self.tasks.write().await;
        let entry = guard.get_mut(task_id)?;
        mutate(&mut entry.status);
        Some(entry.status.clone())
    }
}

fn part_file_path(dest: &PathBuf) -> PathBuf {
    let mut os = dest.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

fn parse_total_from_content_range(response: &reqwest::Response) -> Option<u64> {
    let raw = response.headers().get(CONTENT_RANGE)?.to_str().ok()?;
    let (_, total_str) = raw.split_once('/')?;
    total_str.trim().parse::<u64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_http_server(body: &'static [u8]) -> std::net::SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test listener");
        let addr = listener.local_addr().expect("local addr");

        tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut req_buf = [0u8; 1024];
                let _ = socket.read(&mut req_buf).await;
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(body).await;
            }
        });

        addr
    }

    #[tokio::test]
    async fn downloads_and_verifies_sha256() {
        let payload = b"noise-launcher-binary-payload";
        let addr = spawn_mock_http_server(payload).await;
        let expected_sha = hex::encode(Sha256::digest(payload));

        let tmp = std::env::temp_dir().join(format!("noise_dl_{}", uuid::Uuid::new_v4()));
        let dest = tmp.join("artifact.bin");
        let mgr = DownloadManager::new(2).expect("create manager");

        let out = mgr
            .download_file(
                DownloadRequest {
                    id: "test-1".into(),
                    label: "artifact.bin".into(),
                    url: format!("http://{addr}/artifact.bin"),
                    destination: dest.clone(),
                    expected_sha256: Some(expected_sha),
                    max_retries: 0,
                },
                |_| {},
            )
            .await
            .expect("download succeeds");

        assert_eq!(out, dest);
        let saved = tokio::fs::read(&dest).await.expect("read saved file");
        assert_eq!(saved, payload);
        let _ = tokio::fs::remove_dir_all(&tmp).await;
    }

    #[tokio::test]
    async fn rejects_sha256_mismatch() {
        let payload = b"corrupted-payload";
        let addr = spawn_mock_http_server(payload).await;

        let tmp = std::env::temp_dir().join(format!("noise_dl_bad_{}", uuid::Uuid::new_v4()));
        let dest = tmp.join("bad.bin");
        let mgr = DownloadManager::new(2).expect("create manager");

        let res = mgr
            .download_file(
                DownloadRequest {
                    id: "test-bad".into(),
                    label: "bad.bin".into(),
                    url: format!("http://{addr}/bad.bin"),
                    destination: dest.clone(),
                    expected_sha256: Some("f".repeat(64)),
                    max_retries: 0,
                },
                |_| {},
            )
            .await;

        assert!(res.is_err());
        assert!(!dest.exists());
        let _ = tokio::fs::remove_dir_all(&tmp).await;
    }
}
