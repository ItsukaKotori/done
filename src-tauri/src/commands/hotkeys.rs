use crate::db::dao;
use crate::error::AppResult;
use crate::platform::macos::hotkeys::HotkeySlot;
use crate::platform::macos::windows::WindowManager;
use crate::state::{lock_db, AppState};
use serde_json::json;
use std::sync::Arc;
use tauri::State;

fn callback_for(slot: HotkeySlot, wm: &Arc<WindowManager>) -> Arc<dyn Fn() + Send + Sync> {
    match slot {
        HotkeySlot::QuickAdd => {
            let wm = wm.clone();
            Arc::new(move || wm.show_quick_add())
        }
        HotkeySlot::ShowMain => {
            let wm = wm.clone();
            Arc::new(move || wm.show_main(None))
        }
        HotkeySlot::ToggleStrip => {
            let wm = wm.clone();
            Arc::new(move || wm.toggle_strip_shortcut())
        }
    }
}

fn apply_hotkey(state: &AppState, slot: HotkeySlot, acc: &str) -> AppResult<()> {
    let cb = callback_for(slot, &state.windows);
    state.hotkeys.set(slot, acc, cb)?;
    let conn = lock_db(&state.db)?;
    dao::set_setting(&conn, slot.setting_key(), &json!(acc))?;
    Ok(())
}

#[tauri::command]
pub async fn hotkey_set(state: State<'_, AppState>, acc: String) -> AppResult<()> {
    apply_hotkey(&state, HotkeySlot::QuickAdd, &acc)
}

#[tauri::command]
pub async fn hotkey_set_show_main(state: State<'_, AppState>, acc: String) -> AppResult<()> {
    apply_hotkey(&state, HotkeySlot::ShowMain, &acc)
}

#[tauri::command]
pub async fn hotkey_set_toggle_strip(state: State<'_, AppState>, acc: String) -> AppResult<()> {
    apply_hotkey(&state, HotkeySlot::ToggleStrip, &acc)
}
