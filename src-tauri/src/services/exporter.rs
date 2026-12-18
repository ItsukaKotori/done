use crate::db::dao;
use crate::db::schema::SCHEMA_VERSION;
use crate::domain::types::{
    ExportData, ExportPayload, ListStatus, EXPORT_FORMAT, EXPORT_VERSION,
};
use crate::error::AppResult;
use rusqlite::Connection;

/// 组装导出快照。reminders 是派生队列（调度器可从任务重建），刻意不入导出。
pub fn build(conn: &Connection, app_version: &str, now: i64) -> AppResult<ExportPayload> {
    let todos = dao::list_todos(conn, ListStatus::All)?;
    let occurrence_states = dao::list_all_occurrence_states(conn)?;
    let timers = dao::list_all_timers(conn)?;
    let settings = dao::all_settings(conn)?;
    Ok(ExportPayload {
        format: EXPORT_FORMAT.to_string(),
        version: EXPORT_VERSION,
        schema_version: SCHEMA_VERSION,
        exported_at: now,
        app_version: app_version.to_string(),
        data: ExportData {
            todos,
            occurrence_states,
            timers,
            settings,
        },
    })
}
