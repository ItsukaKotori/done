use crate::commands::after_data_changed;
use crate::db;
use crate::db::dao;
use crate::domain::types::{
    ListStatus, OccurrenceHistory, OccurrenceItem, OccurrenceQuery, OccurrenceStatus,
    PreviewRequest, Todo, TodoDraft, TodoPatch,
};
use crate::error::AppResult;
use crate::services::todo;
use crate::state::{lock_db, AppState};
use tauri::State;

#[tauri::command]
pub async fn todos_list(
    state: State<'_, AppState>,
    query: OccurrenceQuery,
) -> AppResult<Vec<OccurrenceItem>> {
    let conn = lock_db(&state.db)?;
    todo::list(&conn, &query.from, &query.to, db::now_ms())
}

#[tauri::command]
pub async fn todos_list_all(
    state: State<'_, AppState>,
    status: String,
) -> AppResult<Vec<Todo>> {
    let status = match status.as_str() {
        "open" => ListStatus::Open,
        "done" => ListStatus::Done,
        _ => ListStatus::All,
    };
    let conn = lock_db(&state.db)?;
    todo::list_all(&conn, status)
}

#[tauri::command]
pub async fn todos_create(
    state: State<'_, AppState>,
    draft: TodoDraft,
) -> AppResult<Todo> {
    let now = db::now_ms();
    let todo = {
        let conn = lock_db(&state.db)?;
        todo::create(&conn, &draft, now)?
    };
    state.scheduler.sync_for(&todo);
    after_data_changed(&state, now)?;
    Ok(todo)
}

#[tauri::command]
pub async fn todos_update(
    state: State<'_, AppState>,
    id: i64,
    patch: TodoPatch,
) -> AppResult<Option<Todo>> {
    let now = db::now_ms();
    let updated = {
        let conn = lock_db(&state.db)?;
        todo::update(&conn, id, &patch, now)?
    };
    if let Some(ref t) = updated {
        state.scheduler.sync_for(t);
        after_data_changed(&state, now)?;
    }
    Ok(updated)
}

#[tauri::command]
pub async fn todos_delete(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    {
        let conn = lock_db(&state.db)?;
        todo::delete(&conn, id)?;
    }
    state.scheduler.sync_all();
    after_data_changed(&state, db::now_ms())?;
    Ok(())
}

#[tauri::command]
pub async fn todos_complete(
    state: State<'_, AppState>,
    todo_id: i64,
    date: Option<String>,
) -> AppResult<()> {
    let now = db::now_ms();
    let fresh = {
        let conn = lock_db(&state.db)?;
        todo::complete(&conn, todo_id, date.as_deref(), now)?;
        dao::get_todo(&conn, todo_id)?
    };
    if let Some(t) = fresh {
        state.scheduler.sync_for(&t);
    }
    after_data_changed(&state, now)?;
    Ok(())
}

#[tauri::command]
pub async fn todos_set_status(
    state: State<'_, AppState>,
    todo_id: i64,
    date: String,
    status: OccurrenceStatus,
) -> AppResult<()> {
    let now = db::now_ms();
    let fresh = {
        let conn = lock_db(&state.db)?;
        todo::set_status(&conn, todo_id, &date, status, now)?;
        dao::get_todo(&conn, todo_id)?
    };
    if let Some(t) = fresh {
        state.scheduler.sync_for(&t);
    }
    after_data_changed(&state, now)?;
    Ok(())
}

#[tauri::command]
pub async fn todos_snooze(
    state: State<'_, AppState>,
    todo_id: i64,
    date: String,
    minutes: i64,
) -> AppResult<()> {
    state.scheduler.snooze(todo_id, &date, minutes);
    Ok(())
}

#[tauri::command]
pub async fn todos_preview(
    state: State<'_, AppState>,
    request: PreviewRequest,
) -> AppResult<Vec<String>> {
    let now = db::now_ms();
    let conn = lock_db(&state.db)?;
    todo::preview(&conn, &request.draft, 5, request.todo_id, now)
}

#[tauri::command]
pub async fn todos_start_timer(
    state: State<'_, AppState>,
    todo_id: i64,
    date: Option<String>,
) -> AppResult<()> {
    let now = db::now_ms();
    {
        let conn = lock_db(&state.db)?;
        todo::start_timer(&conn, todo_id, date.as_deref(), now)?;
    }
    state.windows.broadcast_changed();
    Ok(())
}

#[tauri::command]
pub async fn todos_pause_timer(
    state: State<'_, AppState>,
    todo_id: i64,
    date: Option<String>,
) -> AppResult<()> {
    let now = db::now_ms();
    {
        let conn = lock_db(&state.db)?;
        todo::pause_timer(&conn, todo_id, date.as_deref(), now)?;
    }
    state.windows.broadcast_changed();
    Ok(())
}

#[tauri::command]
pub async fn todos_history(
    state: State<'_, AppState>,
    todo_id: i64,
    limit: Option<usize>,
) -> AppResult<OccurrenceHistory> {
    let now = db::now_ms();
    let conn = lock_db(&state.db)?;
    todo::history(&conn, todo_id, limit.unwrap_or(60), now)
}
