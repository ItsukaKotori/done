use crate::db;
use crate::domain::types::StatsSummary;
use crate::error::AppResult;
use crate::services::stats;
use crate::state::{lock_db, AppState};
use tauri::State;

#[tauri::command]
pub async fn stats_summary(state: State<'_, AppState>) -> AppResult<StatsSummary> {
    let conn = lock_db(&state.db)?;
    stats::summary(&conn, db::now_ms())
}
