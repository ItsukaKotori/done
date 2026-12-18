use crate::domain::types::ShowMainPayload;
use crate::error::{ApiError, AppResult};
use crate::platform::macos::windows::WindowManager;
use std::sync::Arc;
use tauri::menu::{
    AboutMetadata, IsMenuItem, Menu, MenuEvent, MenuItem, MenuItemBuilder,
    PredefinedMenuItem, Submenu,
};
use tauri::{AppHandle, Wry};

pub fn build_app_menu(app: &AppHandle, wm: Arc<WindowManager>) -> AppResult<Menu<Wry>> {
    let meta = AboutMetadata {
        name: Some("Done.".to_string()),
        version: Some(app.package_info().version.to_string()),
        ..Default::default()
    };
    let about = PredefinedMenuItem::about(app, None, Some(meta)).map_err(ApiError::internal)?;
    let sep1 = PredefinedMenuItem::separator(app).map_err(ApiError::internal)?;

    let wm_settings = wm.clone();
    let settings = MenuItemBuilder::with_id("settings", "设置…")
        .accelerator("CmdOrCtrl+,")
        .handler(move |_item: &MenuItem<Wry>, _event: MenuEvent| {
            wm_settings.show_main(Some(ShowMainPayload {
                open_settings: Some(true),
                ..Default::default()
            }));
        })
        .build(app)
        .map_err(ApiError::internal)?;

    let sep2 = PredefinedMenuItem::separator(app).map_err(ApiError::internal)?;
    let hide = PredefinedMenuItem::hide(app, None).map_err(ApiError::internal)?;
    let hide_others = PredefinedMenuItem::hide_others(app, None).map_err(ApiError::internal)?;
    let show_all = PredefinedMenuItem::show_all(app, None).map_err(ApiError::internal)?;
    let sep3 = PredefinedMenuItem::separator(app).map_err(ApiError::internal)?;
    let quit = PredefinedMenuItem::quit(app, None).map_err(ApiError::internal)?;

    let app_items: Vec<&dyn IsMenuItem<Wry>> = vec![
        &about,
        &sep1,
        &settings,
        &sep2,
        &hide,
        &hide_others,
        &show_all,
        &sep3,
        &quit,
    ];
    let app_menu = Submenu::with_items(app, "Done.", true, &app_items)
        .map_err(ApiError::internal)?;

    let undo = PredefinedMenuItem::undo(app, None).map_err(ApiError::internal)?;
    let redo = PredefinedMenuItem::redo(app, None).map_err(ApiError::internal)?;
    let edit_sep1 = PredefinedMenuItem::separator(app).map_err(ApiError::internal)?;
    let cut = PredefinedMenuItem::cut(app, None).map_err(ApiError::internal)?;
    let copy = PredefinedMenuItem::copy(app, None).map_err(ApiError::internal)?;
    let paste = PredefinedMenuItem::paste(app, None).map_err(ApiError::internal)?;
    let select_all = PredefinedMenuItem::select_all(app, None).map_err(ApiError::internal)?;
    let edit_items: Vec<&dyn IsMenuItem<Wry>> =
        vec![&undo, &redo, &edit_sep1, &cut, &copy, &paste, &select_all];
    let edit_menu = Submenu::with_items(app, "编辑", true, &edit_items)
        .map_err(ApiError::internal)?;

    let minimize = PredefinedMenuItem::minimize(app, None).map_err(ApiError::internal)?;
    let maximize = PredefinedMenuItem::maximize(app, None).map_err(ApiError::internal)?;
    let win_sep = PredefinedMenuItem::separator(app).map_err(ApiError::internal)?;
    let close = PredefinedMenuItem::close_window(app, None).map_err(ApiError::internal)?;
    let win_items: Vec<&dyn IsMenuItem<Wry>> = vec![&minimize, &maximize, &win_sep, &close];
    let window_menu = Submenu::with_items(app, "窗口", true, &win_items)
        .map_err(ApiError::internal)?;

    let top: Vec<&dyn IsMenuItem<Wry>> = vec![&app_menu, &edit_menu, &window_menu];
    Menu::with_items(app, &top).map_err(ApiError::internal)
}
