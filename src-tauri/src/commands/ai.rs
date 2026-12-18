use crate::domain::types::ParsedTask;
use crate::error::AppResult;
use crate::services::ai_key_store::{ai_key_hint as key_hint, set_ai_key};
use crate::services::ai_settings::load_ai_config;
use crate::state::{lock_db, AppState};
use tauri::State;

#[tauri::command]
pub async fn ai_parse(
    state: State<'_, AppState>,
    input: String,
    today: String,
) -> AppResult<ParsedTask> {
    let cfg = {
        let conn = lock_db(&state.db)?;
        load_ai_config(&conn, state.key_store.as_ref())?
    };
    state.ai.parse(&input, &today, &cfg).await
}

#[tauri::command]
pub async fn ai_set_key(state: State<'_, AppState>, key: String) -> AppResult<()> {
    set_ai_key(state.key_store.as_ref(), &key)
}

#[tauri::command]
pub async fn ai_key_hint(state: State<'_, AppState>) -> AppResult<Option<String>> {
    key_hint(state.key_store.as_ref())
}

#[tauri::command]
pub async fn ai_test_connection(state: State<'_, AppState>) -> AppResult<()> {
    let cfg = {
        let conn = lock_db(&state.db)?;
        load_ai_config(&conn, state.key_store.as_ref())?
    };
    state.ai.test_connection(&cfg).await
}
