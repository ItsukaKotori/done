use crate::domain::recurrence::today_str;
use crate::domain::types::OccurrenceStatus;
use crate::error::{ApiError, AppResult};
use crate::platform::macos::windows::WindowManager;
use crate::services::{scheduler::SchedulerHandle, todo};
use rusqlite::Connection;
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

const TRAY_ID: &str = "done-tray";
const PAUSE_MS: i64 = 60 * 60 * 1000;

fn today_active_count(
    db: &Arc<Mutex<Connection>>,
    now: i64,
) -> AppResult<usize> {
    let conn = db
        .lock()
        .map_err(|_| ApiError::internal("数据库锁已损坏"))?;
    let today = today_str(now);
    let items = todo::list(&conn, &today, &today, now)?;
    Ok(items
        .iter()
        .filter(|i| i.state == OccurrenceStatus::Active)
        .count())
}

fn build_menu(
    app: &AppHandle,
    count: usize,
) -> AppResult<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", "打开主窗口", true, None::<&str>)
        .map_err(ApiError::internal)?;
    let today = MenuItem::with_id(
        app,
        "today-count",
        format!("今日待办：{count} 条"),
        false,
        None::<&str>,
    )
    .map_err(ApiError::internal)?;
    let sep1 = PredefinedMenuItem::separator(app).map_err(ApiError::internal)?;
    let pause = MenuItem::with_id(
        app,
        "pause",
        "暂停所有提醒 1 小时",
        true,
        None::<&str>,
    )
    .map_err(ApiError::internal)?;
    let sep2 = PredefinedMenuItem::separator(app).map_err(ApiError::internal)?;
    let quit = MenuItem::with_id(app, "quit", "退出 Done.", true, None::<&str>)
        .map_err(ApiError::internal)?;
    Menu::with_items(app, &[&open, &today, &sep1, &pause, &sep2, &quit])
        .map_err(ApiError::internal)
}

pub fn pause_with_dialog(app: &AppHandle, scheduler: &SchedulerHandle) {
    scheduler.pause(PAUSE_MS);
    app.dialog()
        .message("1 小时内的提醒将静默处理，过期项在恢复后补发。")
        .title("提醒已暂停")
        .kind(MessageDialogKind::Info)
        .show(|_| {});
}

pub fn build_tray(
    app: &AppHandle,
    wm: Arc<WindowManager>,
    scheduler: SchedulerHandle,
    db: Arc<Mutex<Connection>>,
) -> AppResult<TrayIcon> {
    let icon = Image::from_bytes(include_bytes!("../../../icons/trayTemplate.png"))
        .map_err(ApiError::internal)?;
    let count = today_active_count(&db, crate::db::now_ms()).unwrap_or(0);
    let menu = build_menu(app, count)?;

    let wm_click = wm.clone();
    let wm_menu = wm.clone();
    let scheduler_menu = scheduler.clone();
    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(icon)
        .tooltip("Done.")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(move |_tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                wm_click.show_main(None);
            }
        })
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => wm_menu.show_main(None),
            "pause" => pause_with_dialog(app, &scheduler_menu),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)
        .map_err(ApiError::internal)?;
    Ok(tray)
}

pub fn refresh_tray_count(
    tray: &TrayIcon,
    app: &AppHandle,
    _wm: &Arc<WindowManager>,
    _scheduler: &SchedulerHandle,
    db: &Arc<Mutex<Connection>>,
    now: i64,
) -> AppResult<()> {
    let count = today_active_count(db, now)?;
    let menu = build_menu(app, count)?;
    tray.set_menu(Some(menu)).map_err(ApiError::internal)?;
    Ok(())
}
