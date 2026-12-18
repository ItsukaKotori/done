use crate::error::{ApiError, AppResult};
use log::{LevelFilter, Log, Metadata, Record};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

struct LoggerState {
    file: Option<File>,
    path: Option<PathBuf>,
}

impl LoggerState {
    const fn new() -> Self {
        Self {
            file: None,
            path: None,
        }
    }
}

static STATE: Mutex<LoggerState> = Mutex::new(LoggerState::new());
static LOGGER: FileLogger = FileLogger;
static INIT: OnceLock<()> = OnceLock::new();

pub struct FileLogger;

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} [{}] {}: {}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
            record.level(),
            record.target(),
            record.args()
        );
        let Ok(mut state) = STATE.lock() else {
            return;
        };
        let Some(path) = state.path.clone() else {
            return;
        };
        if rotate_if_needed(&path, MAX_LOG_BYTES).is_err() {
            return;
        }
        if state.file.is_none() {
            if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
                state.file = Some(file);
            } else {
                return;
            }
        }
        if let Some(file) = state.file.as_mut() {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {
        if let Ok(mut state) = STATE.lock() {
            if let Some(file) = state.file.as_mut() {
                let _ = file.flush();
            }
        }
    }
}

pub fn log_file_path(log_dir: &Path) -> PathBuf {
    log_dir.join("done.log")
}

pub fn init(log_dir: &Path) -> AppResult<()> {
    std::fs::create_dir_all(log_dir).map_err(ApiError::internal)?;
    let path = log_file_path(log_dir);
    {
        let mut state = STATE
            .lock()
            .map_err(|_| ApiError::internal("log state poisoned"))?;
        state.path = Some(path.clone());
        state.file = Some(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(ApiError::internal)?,
        );
    }
    if INIT.set(()).is_ok() {
        let _ = log::set_logger(&LOGGER);
        log::set_max_level(LevelFilter::Info);
    }
    Ok(())
}

/// Rotate `path` to `path.1` when it would exceed `max_bytes`.
/// Returns true when a rotation happened.
fn rotate_if_needed(path: &Path, max_bytes: u64) -> std::io::Result<bool> {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if size <= max_bytes {
        return Ok(false);
    }
    let backup = {
        let mut os = path.as_os_str().to_os_string();
        os.push(".1");
        PathBuf::from(os)
    };
    if backup.exists() {
        let _ = std::fs::remove_file(&backup);
    }
    std::fs::rename(path, &backup)?;
    // Recreate the active log file so the logger keeps a valid handle path.
    let _ = OpenOptions::new().create(true).append(true).open(path)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_when_over_threshold() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("done.log");
        std::fs::write(&path, vec![b'a'; 32]).unwrap();
        assert!(!rotate_if_needed(&path, 64).unwrap());
        let rotated = rotate_if_needed(&path, 16).unwrap();
        assert!(rotated);
        let backup = dir.path().join("done.log.1");
        assert_eq!(std::fs::metadata(&backup).unwrap().len(), 32);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    }
}
