use std::path::Path;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::error::{LauncherError, LauncherResult};

/// Initializes structured tracing to both stdout and a daily rotating log file.
///
/// The returned [`WorkerGuard`] must be kept alive for the lifetime of the application.
pub fn init_logging(logs_dir: &Path) -> LauncherResult<WorkerGuard> {
    std::fs::create_dir_all(logs_dir)?;

    let file_appender = tracing_appender::rolling::daily(logs_dir, "noise-launcher.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,noise_launcher_lib=debug"));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt::layer().with_target(true).with_thread_ids(false))
        .with(
            fmt::layer()
                .with_writer(non_blocking)
                .with_ansi(false)
                .with_target(true),
        )
        .try_init()
        .map_err(|err| LauncherError::Internal(format!("Failed to initialize logger: {err}")))?;

    Ok(guard)
}
