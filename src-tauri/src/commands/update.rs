//! 更新命令：状态、检查、下载、取消、自动检查开关、Release 与 Finder。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::db;
use crate::error::{ApiError, AppResult};
use crate::state::AppState;
use crate::update::service::{UpdateOptions, UpdatePhase, UpdateService, UpdateStatus};
use crate::update::transport::{
    BoxFuture, CancelToken, DownloadError, ReqwestTransport, UpdateTransport,
};

pub fn get_update_status_with(service: &UpdateService) -> UpdateStatus {
    service.get_status()
}

pub async fn check_for_updates_with(service: &UpdateService) -> UpdateStatus {
    service.check(false).await
}

pub async fn download_update_with(service: &UpdateService) -> UpdateStatus {
    service.download().await
}

pub fn cancel_update_download_with(service: &UpdateService) -> UpdateStatus {
    service.cancel_download()
}

pub fn set_auto_check_updates_with(service: &UpdateService, enabled: bool) -> UpdateStatus {
    service.set_auto_check(enabled)
}

pub fn is_release_url_allowed(url: &str) -> bool {
    crate::update::version::is_repo_asset_url(url)
}

pub fn release_url_for(service: &UpdateService) -> String {
    service
        .latest_release_url()
        .unwrap_or_else(|| "https://github.com/ItsukaKotori/done/releases".to_string())
}

pub fn reveal_target_for(service: &UpdateService) -> Option<PathBuf> {
    service.downloaded_path()
}

pub fn should_reveal(before: &UpdateStatus, after: &UpdateStatus) -> bool {
    before.phase != UpdatePhase::Downloaded && after.phase == UpdatePhase::Downloaded
}

pub fn stale_release_url(service: &UpdateService, status: &UpdateStatus) -> Option<String> {
    if status.error.as_deref() == Some("更新文件已失效，请重新检查更新") {
        let url = release_url_for(service);
        is_release_url_allowed(&url).then_some(url)
    } else {
        None
    }
}

/// 调试构建允许用 `DONE_UPDATE_CURRENT_VERSION` 覆盖当前版本以便冒烟测试。
pub fn current_version(package_version: &str) -> String {
    if cfg!(debug_assertions) {
        std::env::var("DONE_UPDATE_CURRENT_VERSION")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| package_version.to_string())
    } else {
        package_version.to_string()
    }
}

struct UnavailableTransport;

impl UpdateTransport for UnavailableTransport {
    fn fetch_json<'a>(&'a self, _url: &'a str) -> BoxFuture<'a, Result<Value, String>> {
        Box::pin(async { Err("无法初始化更新网络请求".to_string()) })
    }

    fn fetch_text<'a>(&'a self, _url: &'a str) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async { Err("更新文件下载失败".to_string()) })
    }

    fn download<'a>(
        &'a self,
        _url: &'a str,
        _part: &'a Path,
        _cancel: CancelToken,
        _progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync + 'a>,
    ) -> BoxFuture<'a, Result<(), DownloadError>> {
        Box::pin(async { Err(DownloadError::new("更新文件下载失败")) })
    }
}

pub fn service_for_data_dir(
    data_dir: &Path,
    downloads_dir: PathBuf,
    version: String,
) -> Arc<UpdateService> {
    let transport: Arc<dyn UpdateTransport> = match ReqwestTransport::new(&version) {
        Ok(transport) => Arc::new(transport),
        Err(_) => Arc::new(UnavailableTransport),
    };
    Arc::new(UpdateService::new(UpdateOptions {
        current_version: version,
        state_path: data_dir.join("update-state.json"),
        downloads_dir,
        repo: ("ItsukaKotori".to_string(), "done".to_string()),
        packaged: !cfg!(debug_assertions),
        now: Arc::new(db::now_ms),
        transport,
    }))
}

#[tauri::command(async)]
pub fn update_get_status(state: State<'_, AppState>) -> AppResult<UpdateStatus> {
    Ok(get_update_status_with(&state.update))
}

#[tauri::command(async)]
pub async fn update_check(state: State<'_, AppState>) -> AppResult<UpdateStatus> {
    Ok(check_for_updates_with(&state.update).await)
}

#[tauri::command(async)]
pub async fn update_download(app: AppHandle, state: State<'_, AppState>) -> AppResult<UpdateStatus> {
    let before = get_update_status_with(&state.update);
    let status = download_update_with(&state.update).await;
    if should_reveal(&before, &status) {
        if let Some(path) = reveal_target_for(&state.update) {
            let _ = app.opener().reveal_item_in_dir(path);
        }
    }
    if let Some(url) = stale_release_url(&state.update, &status) {
        let _ = app.opener().open_url(url, None::<&str>);
    }
    Ok(status)
}

#[tauri::command(async)]
pub fn update_cancel_download(state: State<'_, AppState>) -> AppResult<UpdateStatus> {
    Ok(cancel_update_download_with(&state.update))
}

#[tauri::command(async)]
pub fn update_set_auto_check(state: State<'_, AppState>, enabled: bool) -> AppResult<UpdateStatus> {
    Ok(set_auto_check_updates_with(&state.update, enabled))
}

#[tauri::command(async)]
pub fn update_open_release(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let url = release_url_for(&state.update);
    if !is_release_url_allowed(&url) {
        return Err(ApiError::internal("更新页面地址无效"));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(ApiError::internal)
}

#[tauri::command(async)]
pub fn update_show_downloaded(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let Some(path) = reveal_target_for(&state.update) else {
        return Ok(());
    };
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(ApiError::internal)
}
