use crate::error::{ApiError, AppResult};
use std::path::Path;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

pub fn open_path(app: &AppHandle, path: &Path) -> AppResult<()> {
    app.opener()
        .open_path(path.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|e| ApiError::new("OPEN_FOLDER_FAILED", e.to_string()))
}

pub fn open_notification_settings() -> AppResult<()> {
    let urls = [
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension",
        "x-apple.systempreferences:com.apple.preference.notifications",
    ];
    let mut last_err: Option<String> = None;
    for url in urls {
        match std::process::Command::new("open").arg(url).status() {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => last_err = Some(format!("open {url} 失败: {status}")),
            Err(e) => last_err = Some(e.to_string()),
        }
    }
    Err(ApiError::internal(
        last_err.unwrap_or_else(|| "无法打开系统通知设置".to_string()),
    ))
}
