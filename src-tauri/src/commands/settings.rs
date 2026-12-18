use crate::db;
use crate::db::dao;
use crate::domain::recurrence::today_str;
use crate::domain::types::ExportResult;
use crate::error::{ApiError, AppResult};
use crate::logging;
use crate::platform::macos::open;
use crate::services::exporter;
use crate::state::{lock_db, AppState};
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>, key: String) -> AppResult<Value> {
    let conn = lock_db(&state.db)?;
    Ok(dao::get_setting(&conn, &key)?.unwrap_or(Value::Null))
}

#[tauri::command]
pub async fn settings_set(
    state: State<'_, AppState>,
    key: String,
    value: Value,
) -> AppResult<()> {
    {
        let conn = lock_db(&state.db)?;
        dao::set_setting(&conn, &key, &value)?;
    }
    if key == "theme" {
        state.windows.broadcast_theme();
    }
    Ok(())
}

#[tauri::command]
pub async fn settings_db_path(state: State<'_, AppState>) -> AppResult<String> {
    Ok(state.data_dir.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn settings_open_db_folder(state: State<'_, AppState>) -> AppResult<()> {
    open::open_path(&state.windows.app_handle(), &state.data_dir)
}

#[tauri::command]
pub async fn settings_export_data(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ExportResult> {
    let now = db::now_ms();
    let payload = {
        let conn = lock_db(&state.db)?;
        exporter::build(&conn, &state.app_version, now)?
    };
    let json = serde_json::to_string_pretty(&payload)?;
    let today = today_str(now);
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("导出任务数据")
        .set_file_name(format!("done-{today}.json"))
        .add_filter("JSON", &["json"])
        .save_file(move |path| {
            let _ = tx.send(path);
        });
    let picked = rx.await.ok().flatten();
    let Some(file_path) = picked else {
        return Ok(ExportResult {
            saved: false,
            path: None,
        });
    };
    let path = file_path.into_path().map_err(ApiError::internal)?;
    std::fs::write(&path, json).map_err(ApiError::internal)?;
    Ok(ExportResult {
        saved: true,
        path: Some(path.to_string_lossy().into_owned()),
    })
}

#[tauri::command]
pub async fn settings_export_logs(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ExportResult> {
    let now = db::now_ms();
    let today = today_str(now);
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("导出日志")
        .set_file_name(format!("done-log-{today}.log"))
        .add_filter("Log", &["log"])
        .save_file(move |path| {
            let _ = tx.send(path);
        });
    let picked = rx.await.ok().flatten();
    let Some(file_path) = picked else {
        return Ok(ExportResult {
            saved: false,
            path: None,
        });
    };
    let path = file_path.into_path().map_err(ApiError::internal)?;
    let src = logging::log_file_path(&state.log_dir);
    std::fs::copy(&src, &path).map_err(ApiError::internal)?;
    Ok(ExportResult {
        saved: true,
        path: Some(path.to_string_lossy().into_owned()),
    })
}
