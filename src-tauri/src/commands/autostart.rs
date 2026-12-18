use crate::db::dao;
use crate::error::{ApiError, AppResult};
use crate::platform::macos::autostart;
use crate::state::{lock_db, AppState};
use serde_json::json;
use tauri::State;

#[tauri::command]
pub async fn autostart_get(_state: State<'_, AppState>) -> AppResult<bool> {
    let plist = autostart::default_plist_path()?;
    let exe = std::env::current_exe().map_err(ApiError::internal)?;
    Ok(autostart::is_enabled_plist(&plist, &exe))
}

#[tauri::command]
pub async fn autostart_set(state: State<'_, AppState>, enabled: bool) -> AppResult<()> {
    let plist = autostart::default_plist_path()?;
    let exe = std::env::current_exe().map_err(ApiError::internal)?;
    if enabled {
        autostart::enable_plist(&plist, &exe)?;
    } else {
        autostart::disable_plist(&plist)?;
    }
    let conn = lock_db(&state.db)?;
    dao::set_setting(&conn, "autostart", &json!(enabled))?;
    Ok(())
}
