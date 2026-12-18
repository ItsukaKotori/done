pub mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod logging;
pub mod platform;
pub mod services;
pub mod singleton;
pub mod state;
pub mod update;

use crate::db::dao;
use crate::platform::macos::autostart;
use crate::platform::macos::hotkeys::{HotkeySlot, Hotkeys, TauriShortcutRegistrar};
use crate::platform::macos::keychain::MacKeyStore;
use crate::platform::macos::menu;
use crate::platform::macos::notify::MacNotifier;
use crate::platform::macos::tray;
use crate::platform::macos::windows::WindowManager;
use crate::services::ai_key_store::KeyStore;
use crate::services::ai_parser::{AiParser, ReqwestTransport};
use crate::services::scheduler::SchedulerHandle;
use crate::singleton::InstanceRole;
use crate::state::AppState;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::todos::todos_list,
            commands::todos::todos_list_all,
            commands::todos::todos_create,
            commands::todos::todos_update,
            commands::todos::todos_delete,
            commands::todos::todos_complete,
            commands::todos::todos_set_status,
            commands::todos::todos_snooze,
            commands::todos::todos_preview,
            commands::todos::todos_start_timer,
            commands::todos::todos_pause_timer,
            commands::todos::todos_history,
            commands::stats::stats_summary,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::settings::settings_db_path,
            commands::settings::settings_open_db_folder,
            commands::settings::settings_export_data,
            commands::settings::settings_export_logs,
            commands::autostart::autostart_get,
            commands::autostart::autostart_set,
            commands::hotkeys::hotkey_set,
            commands::hotkeys::hotkey_set_show_main,
            commands::hotkeys::hotkey_set_toggle_strip,
            commands::notify::notify_test,
            commands::notify::notify_is_supported,
            commands::notify::notify_open_settings,
            commands::window::win_minimize,
            commands::window::win_maximize_toggle,
            commands::window::win_hide,
            commands::window::win_self_hide,
            commands::window::win_close_quickadd,
            commands::window::win_open_editor,
            commands::window::win_collapse_strip,
            commands::window::win_strip_toggle,
            commands::window::win_expand_main,
            commands::window::win_main_ready,
            commands::ai::ai_parse,
            commands::ai::ai_set_key,
            commands::ai::ai_key_hint,
            commands::ai::ai_test_connection,
            commands::update::update_get_status,
            commands::update::update_check,
            commands::update::update_download,
            commands::update::update_cancel_download,
            commands::update::update_set_auto_check,
            commands::update::update_open_release,
            commands::update::update_show_downloaded,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir()?;
            let log_dir = app.path().app_log_dir()?;
            logging::init(&log_dir)?;

            let guard = match singleton::acquire(&data_dir)? {
                InstanceRole::Primary(guard) => guard,
                InstanceRole::Secondary => {
                    handle.exit(0);
                    return Ok(());
                }
            };

            let db_handle = db::open_db(&data_dir)?;
            let corrupt_file = db_handle.corrupt_file.clone();
            if let Some(name) = &corrupt_file {
                log::warn!("数据库损坏，已重命名为 {name} 并新建空库");
            }
            let db = Arc::new(Mutex::new(db_handle.conn));
            let hidden = std::env::args().any(|a| a == "--hidden");
            let wm = Arc::new(WindowManager::new(
                handle.clone(),
                db.clone(),
                hidden,
                corrupt_file,
            ));

            let notifier: Arc<MacNotifier> = MacNotifier::new(handle.clone(), wm.clone());
            notifier.request_authorization();
            let key_store: Arc<dyn KeyStore> = Arc::new(MacKeyStore::new());
            let ai = Arc::new(AiParser::new(Arc::new(ReqwestTransport::new())));
            let hotkeys = Arc::new(Hotkeys::new(Arc::new(TauriShortcutRegistrar::new(
                handle.clone(),
            ))));

            let downloads_dir = app
                .path()
                .download_dir()
                .ok()
                .or_else(|| {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Downloads"))
                })
                .unwrap_or_else(std::env::temp_dir);
            let update_version =
                commands::update::current_version(&app.package_info().version.to_string());
            let update = commands::update::service_for_data_dir(
                &data_dir,
                downloads_dir,
                update_version,
            );
            let update_emit_handle = handle.clone();
            update.set_on_change(Arc::new(move |status| {
                let _ = update_emit_handle.emit("event:update-changed", status);
            }));

            let periodic_handle = handle.clone();
            let on_periodic: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                if let Some(state) = periodic_handle.try_state::<AppState>() {
                    let tray_opt = match state.tray.lock() {
                        Ok(guard) => guard.clone(),
                        Err(_) => None,
                    };
                    if let Some(tray_icon) = tray_opt {
                        if let Err(e) = tray::refresh_tray_count(
                            &tray_icon,
                            &periodic_handle,
                            &state.windows,
                            &state.scheduler,
                            &state.db,
                            db::now_ms(),
                        ) {
                            log::warn!("刷新托盘计数失败: {}", e.message);
                        }
                    }
                }
            });
            let scheduler = SchedulerHandle::spawn(
                db.clone(),
                notifier.clone(),
                Arc::new(db::now_ms),
                Some(on_periodic),
            );

            let tray_icon = match tray::build_tray(
                &handle,
                wm.clone(),
                scheduler.clone(),
                db.clone(),
            ) {
                Ok(tray) => Some(tray),
                Err(e) => {
                    log::warn!("托盘初始化失败，继续运行: {}", e.message);
                    None
                }
            };

            let state = AppState {
                db: db.clone(),
                windows: wm.clone(),
                scheduler: scheduler.clone(),
                hotkeys: hotkeys.clone(),
                notifier: notifier.clone(),
                key_store: key_store.clone(),
                ai: ai.clone(),
                update: update.clone(),
                data_dir: data_dir.clone(),
                log_dir: log_dir.clone(),
                app_version: app.package_info().version.to_string(),
                tray: Mutex::new(tray_icon),
                singleton: Mutex::new(Some(guard)),
            };
            app.manage(state);

            let update_for_check = update.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                update_for_check.check(true).await;
            });

            match menu::build_app_menu(&handle, wm.clone()) {
                Ok(menu) => {
                    if let Err(e) = app.set_menu(menu) {
                        log::warn!("应用菜单设置失败: {e}");
                    }
                }
                Err(e) => log::warn!("应用菜单构建失败: {}", e.message),
            }

            for slot in [
                HotkeySlot::QuickAdd,
                HotkeySlot::ShowMain,
                HotkeySlot::ToggleStrip,
            ] {
                let cb: Arc<dyn Fn() + Send + Sync> = match slot {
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
                };
                let stored: Option<String> = db
                    .lock()
                    .ok()
                    .and_then(|conn| dao::get_setting(&conn, slot.setting_key()).ok().flatten())
                    .and_then(|v| v.as_str().map(str::to_string));
                let desired = stored
                    .clone()
                    .unwrap_or_else(|| slot.default_accelerator().to_string());
                let default = slot.default_accelerator();
                match hotkeys.register_startup(slot, &desired, default, cb) {
                    Ok(used) => {
                        let final_acc = used.unwrap_or_else(|| desired.clone());
                        let should_persist = stored.is_none() || final_acc != desired;
                        if should_persist {
                            if let Ok(conn) = db.lock() {
                                let _ = dao::set_setting(
                                    &conn,
                                    slot.setting_key(),
                                    &json!(final_acc),
                                );
                            }
                        }
                    }
                    Err(e) => log::warn!("全局热键 {} 注册失败: {e}", slot.setting_key()),
                }
            }

            wm.create_main();
            scheduler.sync_all();
            scheduler.start();

            // 自启动对齐：以 settings 意图（默认 false）为准修复 plist
            let want_autostart = db
                .lock()
                .ok()
                .and_then(|conn| dao::get_setting(&conn, "autostart").ok().flatten())
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if let (Ok(plist), Ok(exe)) = (autostart::default_plist_path(), std::env::current_exe()) {
                let actual = autostart::is_enabled_plist(&plist, &exe);
                if want_autostart != actual {
                    let result = if want_autostart {
                        autostart::enable_plist(&plist, &exe)
                    } else {
                        autostart::disable_plist(&plist)
                    };
                    if let Err(e) = result {
                        log::warn!("自启动状态对齐失败: {}", e.message);
                    }
                }
            }

            if let Some(state) = handle.try_state::<AppState>() {
                if let Ok(singleton) = state.singleton.lock() {
                    if let Some(guard) = singleton.as_ref() {
                        let wm = wm.clone();
                        guard.set_show_handler(Arc::new(move || wm.show_main(None)));
                    }
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let Some(state) = window.app_handle().try_state::<AppState>() {
                state.windows.handle_window_event(window.label(), event);
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Done.")
        .run(|app, event| match event {
            tauri::RunEvent::Reopen { .. } => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.windows.on_reopen();
                }
            }
            tauri::RunEvent::Exit => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.update.cancel_download();
                    state.hotkeys.unregister_all();
                    state.scheduler.stop();
                    if let Ok(mut tray) = state.tray.lock() {
                        tray.take();
                    }
                    if let Ok(mut singleton) = state.singleton.lock() {
                        singleton.take();
                    }
                    log::logger().flush();
                }
            }
            _ => {}
        });
}
