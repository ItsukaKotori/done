pub mod ai;
pub mod autostart;
pub mod hotkeys;
pub mod notify;
pub mod settings;
pub mod stats;
pub mod todos;
pub mod update;
pub mod window;

use crate::error::{ApiError, AppResult};
use crate::platform::macos::tray;
use crate::state::AppState;

/// 数据变更后的统一广播：通知窗口刷新并刷新托盘今日待办计数。
pub fn after_data_changed(state: &AppState, now: i64) -> AppResult<()> {
    state.windows.broadcast_changed();
    refresh_tray(state, now)
}

pub fn refresh_tray(state: &AppState, now: i64) -> AppResult<()> {
    let tray_opt = state
        .tray
        .lock()
        .map_err(|_| ApiError::internal("托盘锁已损坏"))?
        .clone();
    if let Some(tray) = tray_opt {
        tray::refresh_tray_count(
            &tray,
            &state.windows.app_handle(),
            &state.windows,
            &state.scheduler,
            &state.db,
            now,
        )?;
    }
    Ok(())
}
