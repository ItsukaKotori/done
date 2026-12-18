use crate::db::dao;
use crate::domain::types::{
    FocusTodo, QuickAddDraftPayload, ShowMainPayload, StripState,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;
use tauri::webview::PageLoadEvent;
use tauri::window::Color;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, TitleBarStyle,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

pub const STRIP_KEY: &str = "strip_geometry";
const STRIP_W: u32 = 600;
const STRIP_H_COLLAPSED: u32 = 32;
const STRIP_H_EXPANDED: u32 = 380;
const STRIP_MIN_W: u32 = 320;
const STRIP_MIN_EXPANDED_H: u32 = 240;
const QUICK_W: f64 = 560.0;
const QUICK_H: f64 = 160.0;

/// 长条窗位置与尺寸（逻辑像素，持久化到 settings）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StripGeometry {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub expanded_h: u32,
}

/// 显示器工作区（逻辑像素）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// 位置仍在任一显示器可见区域内则复用（要求横向中心点落在显示器内且纵向有交叠）。
pub fn inside_some_display(g: &StripGeometry, areas: &[WorkArea]) -> bool {
    areas.iter().any(|a| {
        let right = a.x + a.width as i32;
        let bottom = a.y + a.height as i32;
        let center_x = g.x + (g.w as i32) / 2;
        g.x < right
            && g.x + g.w as i32 > a.x
            && g.y < bottom
            && g.y + 40 > a.y
            && center_x > a.x
            && center_x < right
    })
}

pub fn clamp_strip_width(w: u32) -> u32 {
    w.max(STRIP_MIN_W)
}

pub fn expanded_height(saved: u32) -> u32 {
    saved.max(STRIP_MIN_EXPANDED_H)
}

pub struct WindowManager {
    inner: Arc<Inner>,
}

struct Inner {
    app: AppHandle,
    db: Arc<Mutex<rusqlite::Connection>>,
    hidden: bool,
    corrupt_file: Option<String>,
    main_ready: AtomicBool,
    shown: AtomicBool,
    strip_expanded: AtomicBool,
    suppress_first_reopen: AtomicBool,
    pending_show: Mutex<Vec<ShowMainPayload>>,
    corrupt_warned: AtomicBool,
    geo_generation: AtomicU64,
    weak_self: OnceLock<Weak<Inner>>,
}

impl WindowManager {
    pub fn new(
        app: AppHandle,
        db: Arc<Mutex<rusqlite::Connection>>,
        hidden: bool,
        corrupt_file: Option<String>,
    ) -> Self {
        let suppress = hidden;
        let inner = Arc::new(Inner {
            app,
            db,
            hidden,
            corrupt_file,
            main_ready: AtomicBool::new(false),
            shown: AtomicBool::new(false),
            strip_expanded: AtomicBool::new(false),
            suppress_first_reopen: AtomicBool::new(suppress),
            pending_show: Mutex::new(Vec::new()),
            corrupt_warned: AtomicBool::new(false),
            geo_generation: AtomicU64::new(0),
            weak_self: OnceLock::new(),
        });
        let _ = inner.weak_self.set(Arc::downgrade(&inner));
        Self { inner }
    }

    pub fn app_handle(&self) -> AppHandle {
        self.inner.app.clone()
    }

    pub fn create_main(&self) {
        self.inner.create_main();
    }

    pub fn handle_window_event(&self, label: &str, event: &WindowEvent) {
        self.inner.handle_window_event(label, event);
    }

    pub fn show_main(&self, payload: Option<ShowMainPayload>) {
        self.inner.show_main(payload);
    }

    pub fn on_main_ready(&self) {
        self.inner.on_main_ready();
    }

    pub fn on_reopen(&self) {
        self.inner.on_reopen();
    }

    pub fn show_quick_add(&self) {
        self.inner.show_quick_add();
    }

    pub fn hide_quick_add(&self) {
        self.inner.hide_quick_add();
    }

    pub fn open_editor_from_quick_add(&self, draft: QuickAddDraftPayload) {
        self.inner.open_editor_from_quick_add(draft);
    }

    pub fn collapse_to_strip(&self) {
        self.inner.collapse_to_strip();
    }

    pub fn expand_from_strip(&self) {
        self.inner.expand_from_strip();
    }

    pub fn toggle_strip(&self) {
        self.inner.toggle_strip();
    }

    pub fn toggle_strip_shortcut(&self) {
        self.inner.toggle_strip_shortcut();
    }

    pub fn strip_expanded(&self) -> bool {
        self.inner.strip_expanded.load(Ordering::SeqCst)
    }

    pub fn minimize(&self) {
        self.inner.minimize();
    }

    pub fn maximize_toggle(&self) {
        self.inner.maximize_toggle();
    }

    pub fn hide_to_tray(&self) {
        self.inner.hide_to_tray();
    }

    pub fn hide_window(&self, label: &str) {
        self.inner.hide_window(label);
    }

    pub fn broadcast_changed(&self) {
        self.inner.emit_data_changed(&["main", "strip"]);
    }

    pub fn broadcast_theme(&self) {
        self.inner.emit_data_changed(&["main", "strip", "quickadd"]);
    }

    pub fn focus_todo(&self, todo_id: i64, date: &str) {
        self.inner.focus_todo(todo_id, date);
    }

    pub fn corrupt_file(&self) -> Option<String> {
        self.inner.corrupt_file.clone()
    }
}

impl Inner {
    fn weak(&self) -> Weak<Inner> {
        self.weak_self.get().cloned().unwrap_or_else(Weak::new)
    }

    fn window(&self, label: &str) -> Option<WebviewWindow> {
        self.app.get_webview_window(label)
    }

    fn emit_data_changed(&self, labels: &[&str]) {
        for label in labels {
            if self.app.get_webview_window(label).is_some() {
                let _ = self.app.emit_to(*label, "event:data-changed", ());
            }
        }
    }

    fn create_main(&self) {
        if self.window("main").is_some() {
            return;
        }
        let weak = self.weak();
        let built = WebviewWindowBuilder::new(
            &self.app,
            "main",
            WebviewUrl::App("index.html".into()),
        )
        .title("Done.")
        .inner_size(1200.0, 750.0)
        .min_inner_size(960.0, 600.0)
        .visible(false)
        .background_color(Color(11, 11, 13, 255))
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
        .on_page_load(move |_window, payload| {
            if matches!(payload.event(), PageLoadEvent::Started) {
                if let Some(inner) = weak.upgrade() {
                    inner.main_ready.store(false, Ordering::SeqCst);
                }
            }
        })
        .build();
        if let Err(e) = built {
            log::error!("创建主窗口失败: {e}");
        }
    }

    fn show_main(&self, payload: Option<ShowMainPayload>) {
        if self.window("main").is_none() {
            self.create_main();
        }
        if let Some(win) = self.window("main") {
            if win.is_minimized().unwrap_or(false) {
                let _ = win.unminimize();
            }
            let _ = win.show();
            let _ = win.set_focus();
            self.shown.store(true, Ordering::SeqCst);
        }
        if let Some(p) = payload {
            if self.main_ready.load(Ordering::SeqCst) {
                let _ = self.app.emit_to("main", "event:show-main", p);
            } else {
                self.pending_show.lock().unwrap().push(p);
            }
        }
    }

    fn on_main_ready(&self) {
        self.main_ready.store(true, Ordering::SeqCst);
        if !self.hidden && !self.shown.load(Ordering::SeqCst) {
            self.shown.store(true, Ordering::SeqCst);
            if let Some(win) = self.window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }
        let pending: Vec<ShowMainPayload> = {
            let mut guard = self.pending_show.lock().unwrap();
            guard.drain(..).collect()
        };
        for p in pending {
            let _ = self.app.emit_to("main", "event:show-main", p);
        }
        if let Some(file) = &self.corrupt_file {
            if !self.corrupt_warned.swap(true, Ordering::SeqCst) {
                let message = format!(
                    "原数据库已损坏，已改名为 {file} 并新建空数据库。"
                );
                self.app
                    .dialog()
                    .message(message)
                    .title("数据库已修复")
                    .kind(MessageDialogKind::Warning)
                    .show(|_| {});
            }
        }
    }

    fn on_reopen(&self) {
        if self.suppress_first_reopen.swap(false, Ordering::SeqCst) {
            return;
        }
        self.show_main(None);
    }

    fn show_quick_add(&self) {
        let win = if let Some(w) = self.window("quickadd") {
            w
        } else {
            let built = WebviewWindowBuilder::new(
                &self.app,
                "quickadd",
                WebviewUrl::App("index.html".into()),
            )
            .title("Done.")
            .inner_size(QUICK_W, QUICK_H)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .visible(false)
            .build();
            match built {
                Ok(w) => w,
                Err(e) => {
                    log::error!("创建快速添加窗口失败: {e}");
                    return;
                }
            }
        };

        if let Ok(cursor) = self.app.cursor_position() {
            let monitor = self
                .app
                .monitor_from_point(cursor.x, cursor.y)
                .ok()
                .flatten()
                .or_else(|| self.app.primary_monitor().ok().flatten());
            if let Some(m) = monitor {
                let scale = m.scale_factor();
                let pos = m.position();
                let size = m.size();
                let w = (QUICK_W * scale).round() as i32;
                let h = (QUICK_H * scale).round() as i32;
                let x = pos.x + (size.width as i32 - w) / 2;
                let y = pos.y + (size.height as i32 - h) / 2;
                let _ = win.set_position(PhysicalPosition::new(x, y));
            }
        }
        let _ = win.show();
        let _ = win.set_focus();
        let _ = self
            .app
            .emit_to("quickadd", "event:quickadd-focus-input", ());
    }

    fn hide_quick_add(&self) {
        if let Some(win) = self.window("quickadd") {
            let _ = win.hide();
        }
    }

    fn open_editor_from_quick_add(&self, draft: QuickAddDraftPayload) {
        self.show_main(Some(ShowMainPayload {
            quick_add_draft: Some(draft),
            ..Default::default()
        }));
        self.hide_quick_add();
    }

    fn current_work_areas(&self) -> Vec<WorkArea> {
        let mut out = Vec::new();
        if let Ok(monitors) = self.app.available_monitors() {
            for m in monitors {
                let scale = m.scale_factor();
                let wa = m.work_area();
                out.push(WorkArea {
                    x: (wa.position.x as f64 / scale).round() as i32,
                    y: (wa.position.y as f64 / scale).round() as i32,
                    width: (wa.size.width as f64 / scale).max(0.0).round() as u32,
                    height: (wa.size.height as f64 / scale).max(0.0).round() as u32,
                });
            }
        }
        out
    }

    fn primary_work_area(&self) -> WorkArea {
        let monitor = self
            .app
            .primary_monitor()
            .ok()
            .flatten()
            .or_else(|| self.app.available_monitors().ok().and_then(|v| v.into_iter().next()));
        if let Some(m) = monitor {
            let scale = m.scale_factor();
            let wa = m.work_area();
            WorkArea {
                x: (wa.position.x as f64 / scale).round() as i32,
                y: (wa.position.y as f64 / scale).round() as i32,
                width: (wa.size.width as f64 / scale).max(0.0).round() as u32,
                height: (wa.size.height as f64 / scale).max(0.0).round() as u32,
            }
        } else {
            WorkArea {
                x: 0,
                y: 0,
                width: 1440,
                height: 900,
            }
        }
    }

    fn read_strip_geometry(&self) -> Option<StripGeometry> {
        let conn = self.db.lock().ok()?;
        let value = dao::get_setting(&conn, STRIP_KEY).ok().flatten()?;
        serde_json::from_value::<StripGeometry>(value).ok()
    }

    fn default_strip_geometry(&self) -> StripGeometry {
        let work = self.primary_work_area();
        let x = work.x
            + ((work.width as f64 - STRIP_W as f64) / 2.0).round() as i32;
        StripGeometry {
            x,
            y: work.y,
            w: STRIP_W,
            expanded_h: STRIP_H_EXPANDED,
        }
    }

    fn resolved_strip_geometry(&self) -> StripGeometry {
        let areas = self.current_work_areas();
        match self.read_strip_geometry() {
            Some(g) if !areas.is_empty() && inside_some_display(&g, &areas) => g,
            Some(g) if areas.is_empty() => g,
            _ => self.default_strip_geometry(),
        }
    }

    fn build_strip(&self, geo: &StripGeometry) -> Option<WebviewWindow> {
        let built = WebviewWindowBuilder::new(
            &self.app,
            "strip",
            WebviewUrl::App("index.html".into()),
        )
        .title("Done.")
        .inner_size(clamp_strip_width(geo.w) as f64, STRIP_H_COLLAPSED as f64)
        .position(geo.x as f64, geo.y as f64)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(true)
        .closable(false)
        .minimizable(false)
        .maximizable(false)
        .visible(false)
        .background_color(Color(0x10, 0x14, 0x1b, 255))
        .build();
        match built {
            Ok(win) => Some(win),
            Err(e) => {
                log::error!("创建长条窗口失败: {e}");
                None
            }
        }
    }

    fn collapse_to_strip(&self) {
        let Some(main) = self.window("main") else {
            return;
        };
        if main.is_minimized().unwrap_or(false) {
            let _ = main.unminimize();
        }
        let _ = main.hide();

        if let Some(strip) = self.window("strip") {
            self.set_strip_expanded(false);
            let _ = strip.show();
            let _ = strip.set_focus();
        } else {
            let geo = self.resolved_strip_geometry();
            let Some(strip) = self.build_strip(&geo) else {
                return;
            };
            self.strip_expanded.store(false, Ordering::SeqCst);
            let _ = strip.show();
            let _ = strip.set_focus();
        }
    }

    fn expand_from_strip(&self) {
        if let Some(strip) = self.window("strip") {
            let _ = strip.hide();
        }
        self.set_strip_expanded(false);
        self.show_main(None);
    }

    fn toggle_strip(&self) {
        let logical_h = self
            .window("strip")
            .and_then(|win| {
                let scale = win.scale_factor().ok()?;
                let size = win.inner_size().ok()?;
                Some(size.height as f64 / scale)
            })
            .unwrap_or(STRIP_H_COLLAPSED as f64);
        self.set_strip_expanded(logical_h <= STRIP_H_COLLAPSED as f64 + 4.0);
    }

    fn toggle_strip_shortcut(&self) {
        let visible = self
            .window("strip")
            .map(|win| win.is_visible().unwrap_or(false))
            .unwrap_or(false);
        if visible {
            self.expand_from_strip();
        } else {
            self.collapse_to_strip();
        }
    }

    fn set_strip_expanded(&self, expanded: bool) {
        let Some(strip) = self.window("strip") else {
            return;
        };
        self.strip_expanded.store(expanded, Ordering::SeqCst);
        let saved_h = self
            .read_strip_geometry()
            .map(|g| g.expanded_h)
            .unwrap_or(STRIP_H_EXPANDED);
        let h = if expanded {
            expanded_height(saved_h)
        } else {
            STRIP_H_COLLAPSED
        };
        let scale = strip.scale_factor().unwrap_or(1.0);
        let width = strip
            .inner_size()
            .map(|s| (s.width as f64 / scale).round() as u32)
            .unwrap_or(STRIP_W);
        let _ = strip.set_size(LogicalSize::new(width as f64, h as f64));
        let _ = self
            .app
            .emit_to("strip", "strip:state", StripState { expanded });
    }

    fn schedule_persist_strip(&self) {
        let generation = self.geo_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let weak = self.weak();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            if let Some(inner) = weak.upgrade() {
                if inner.geo_generation.load(Ordering::SeqCst) == generation {
                    inner.persist_strip_geometry();
                }
            }
        });
    }

    fn persist_strip_geometry(&self) {
        let Some(strip) = self.window("strip") else {
            return;
        };
        let scale = strip.scale_factor().unwrap_or(1.0);
        let Ok(pos) = strip.outer_position() else {
            return;
        };
        let Ok(size) = strip.inner_size() else {
            return;
        };
        let x = (pos.x as f64 / scale).round() as i32;
        let y = (pos.y as f64 / scale).round() as i32;
        let w = clamp_strip_width((size.width as f64 / scale).round() as u32);
        let h = (size.height as f64 / scale).round() as u32;
        let prev = self.read_strip_geometry();
        let expanded_h = if h >= STRIP_MIN_EXPANDED_H {
            h
        } else {
            prev.map(|g| g.expanded_h).unwrap_or(STRIP_H_EXPANDED)
        };
        let geo = StripGeometry {
            x,
            y,
            w,
            expanded_h,
        };
        let value = match serde_json::to_value(geo) {
            Ok(v) => v,
            Err(e) => {
                log::warn!("长条几何序列化失败: {e}");
                return;
            }
        };
        if let Ok(conn) = self.db.lock() {
            if let Err(e) = dao::set_setting(&conn, STRIP_KEY, &value) {
                log::warn!("长条几何保存失败: {}", e.message);
            }
        }
    }

    fn handle_window_event(&self, label: &str, event: &WindowEvent) {
        match label {
            "main" => {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    if let Some(win) = self.window("main") {
                        let _ = win.hide();
                    }
                }
            }
            "quickadd" => {
                if let WindowEvent::Focused(false) = event {
                    self.hide_quick_add();
                }
            }
            "strip" => match event {
                WindowEvent::Focused(false) => {
                    if self.strip_expanded.load(Ordering::SeqCst) {
                        self.set_strip_expanded(false);
                    }
                }
                WindowEvent::Resized(size) => {
                    let scale = self
                        .window("strip")
                        .and_then(|w| w.scale_factor().ok())
                        .unwrap_or(1.0);
                    let logical_h = size.height as f64 / scale;
                    let expanded = logical_h > STRIP_H_COLLAPSED as f64 + 4.0;
                    if expanded != self.strip_expanded.load(Ordering::SeqCst) {
                        self.strip_expanded.store(expanded, Ordering::SeqCst);
                        let _ = self
                            .app
                            .emit_to("strip", "strip:state", StripState { expanded });
                    }
                    self.schedule_persist_strip();
                }
                WindowEvent::Moved(_) => self.schedule_persist_strip(),
                _ => {}
            },
            _ => {}
        }
    }

    fn minimize(&self) {
        if let Some(win) = self.window("main") {
            let _ = win.minimize();
        }
    }

    fn maximize_toggle(&self) {
        if let Some(win) = self.window("main") {
            if win.is_maximized().unwrap_or(false) {
                let _ = win.unmaximize();
            } else {
                let _ = win.maximize();
            }
        }
    }

    fn hide_to_tray(&self) {
        if let Some(win) = self.window("main") {
            let _ = win.hide();
        }
        if let Some(strip) = self.window("strip") {
            let _ = strip.hide();
        }
        self.strip_expanded.store(false, Ordering::SeqCst);
    }

    fn hide_window(&self, label: &str) {
        if label == "quickadd" {
            self.hide_quick_add();
        }
    }

    fn focus_todo(&self, todo_id: i64, date: &str) {
        if let Some(strip) = self.window("strip") {
            let _ = strip.hide();
        }
        self.set_strip_expanded(false);
        self.show_main(Some(ShowMainPayload {
            focus_todo: Some(FocusTodo {
                todo_id,
                date: date.to_string(),
            }),
            ..Default::default()
        }));
    }
}

#[allow(dead_code)]
fn _logical_bounds(win: &WebviewWindow) -> Option<(LogicalPosition<f64>, LogicalSize<f64>)> {
    let scale = win.scale_factor().ok()?;
    let pos = win.outer_position().ok()?;
    let size = win.inner_size().ok()?;
    Some((
        LogicalPosition::new(pos.x as f64 / scale, pos.y as f64 / scale),
        LogicalSize::new(size.width as f64 / scale, size.height as f64 / scale),
    ))
}
