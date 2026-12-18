use crate::error::{ApiError, AppResult};
use crate::platform::macos::hotkeys::Hotkeys;
use crate::platform::macos::notify::MacNotifier;
use crate::platform::macos::windows::WindowManager;
use crate::services::ai_key_store::KeyStore;
use crate::services::ai_parser::AiParser;
use crate::services::scheduler::SchedulerHandle;
use crate::singleton::InstanceGuard;
use crate::update::service::UpdateService;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::tray::TrayIcon;

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub windows: Arc<WindowManager>,
    pub scheduler: SchedulerHandle,
    pub hotkeys: Arc<Hotkeys>,
    pub notifier: Arc<MacNotifier>,
    pub key_store: Arc<dyn KeyStore>,
    pub ai: Arc<AiParser>,
    pub update: Arc<UpdateService>,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub app_version: String,
    pub tray: Mutex<Option<TrayIcon>>,
    pub singleton: Mutex<Option<InstanceGuard>>,
}

pub fn lock_db(db: &Mutex<Connection>) -> AppResult<MutexGuard<'_, Connection>> {
    db.lock().map_err(|_| ApiError::internal("数据库锁已损坏"))
}
