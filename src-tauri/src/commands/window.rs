use crate::domain::types::QuickAddDraftPayload;
use crate::error::AppResult;
use crate::state::AppState;
use tauri::{State, WebviewWindow};

#[tauri::command]
pub async fn win_minimize(state: State<'_, AppState>) -> AppResult<()> {
    state.windows.minimize();
    Ok(())
}

#[tauri::command]
pub async fn win_maximize_toggle(state: State<'_, AppState>) -> AppResult<()> {
    state.windows.maximize_toggle();
    Ok(())
}

#[tauri::command]
pub async fn win_hide(state: State<'_, AppState>) -> AppResult<()> {
    state.windows.hide_to_tray();
    Ok(())
}

#[tauri::command]
pub async fn win_self_hide(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> AppResult<()> {
    state.windows.hide_window(window.label());
    Ok(())
}

#[tauri::command]
pub async fn win_close_quickadd(state: State<'_, AppState>) -> AppResult<()> {
    state.windows.hide_quick_add();
    Ok(())
}

#[tauri::command]
pub async fn win_open_editor(
    state: State<'_, AppState>,
    draft: QuickAddDraftPayload,
) -> AppResult<()> {
    state.windows.open_editor_from_quick_add(draft);
    Ok(())
}

#[tauri::command]
pub async fn win_collapse_strip(state: State<'_, AppState>) -> AppResult<()> {
    state.windows.collapse_to_strip();
    Ok(())
}

#[tauri::command]
pub async fn win_strip_toggle(state: State<'_, AppState>) -> AppResult<()> {
    state.windows.toggle_strip();
    Ok(())
}

#[tauri::command]
pub async fn win_expand_main(state: State<'_, AppState>) -> AppResult<()> {
    state.windows.expand_from_strip();
    Ok(())
}

#[tauri::command]
pub async fn win_main_ready(state: State<'_, AppState>) -> AppResult<()> {
    state.windows.on_main_ready();
    Ok(())
}
