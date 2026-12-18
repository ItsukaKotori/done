use crate::error::{ApiError, AppResult};
use crate::platform::macos::notify::NOTIFY_UNSUPPORTED_MSG;
use crate::platform::macos::open;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn notify_test(state: State<'_, AppState>) -> AppResult<()> {
    if !state.notifier.is_supported().await {
        return Err(ApiError::new(
            "NOTIFY_UNSUPPORTED",
            NOTIFY_UNSUPPORTED_MSG,
        ));
    }
    state.notifier.send_test()
}

#[tauri::command]
pub async fn notify_is_supported(state: State<'_, AppState>) -> AppResult<bool> {
    Ok(state.notifier.is_supported().await)
}

#[tauri::command]
pub async fn notify_open_settings() -> AppResult<()> {
    open::open_notification_settings()
}
