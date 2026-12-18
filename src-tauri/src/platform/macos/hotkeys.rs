use crate::error::{ApiError, AppResult};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub const HOTKEY_CONFLICT_MSG: &str = "快捷键注册失败（被占用或格式无效），已保留原设置";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeySlot {
    QuickAdd,
    ShowMain,
    ToggleStrip,
}

impl HotkeySlot {
    pub fn setting_key(self) -> &'static str {
        match self {
            HotkeySlot::QuickAdd => "quickadd_shortcut",
            HotkeySlot::ShowMain => "show_main_shortcut",
            HotkeySlot::ToggleStrip => "toggle_strip_shortcut",
        }
    }

    pub fn default_accelerator(self) -> &'static str {
        match self {
            HotkeySlot::QuickAdd => "Alt+Cmd+A",
            HotkeySlot::ShowMain => "Alt+Cmd+W",
            HotkeySlot::ToggleStrip => "Alt+Cmd+S",
        }
    }
}

fn is_function_key(key: &str) -> bool {
    if let Some(rest) = key.strip_prefix('F') {
        if let Ok(n) = rest.parse::<u32>() {
            return (1..=24).contains(&n);
        }
    }
    false
}

fn map_key(raw: &str) -> Option<String> {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() == 1 {
        let c = chars[0];
        if c.is_ascii_alphabetic() {
            return Some(format!("Key{}", c.to_ascii_uppercase()));
        }
        if c.is_ascii_digit() {
            return Some(format!("Digit{c}"));
        }
        return match c {
            ',' => Some("Comma".into()),
            '.' => Some("Period".into()),
            '/' => Some("Slash".into()),
            ';' => Some("Semicolon".into()),
            '\'' => Some("Quote".into()),
            '[' => Some("BracketLeft".into()),
            ']' => Some("BracketRight".into()),
            '\\' => Some("Backslash".into()),
            '`' => Some("Backquote".into()),
            '-' => Some("Minus".into()),
            '=' => Some("Equal".into()),
            _ => None,
        };
    }
    match raw {
        "Space" | "Tab" | "Enter" | "Escape" | "Backspace" | "Delete" | "Insert" | "Home"
        | "End" | "PageUp" | "PageDown" | "ArrowUp" | "ArrowDown" | "ArrowLeft"
        | "ArrowRight" | "Comma" | "Period" | "Slash" | "Semicolon" | "Quote"
        | "BracketLeft" | "BracketRight" | "Backslash" | "Backquote" | "Minus" | "Equal" => {
            Some(raw.to_string())
        }
        _ => {
            if is_function_key(raw) {
                Some(raw.to_string())
            } else {
                None
            }
        }
    }
}

/// 将 Electron 风格 accelerator 转为 Tauri/global-hotkey 名称。
/// 修饰键顺序统一为 `Alt+Super+Ctrl+Shift+Key`。
pub fn normalize_electron_accelerator(acc: &str) -> Option<String> {
    if acc.is_empty() {
        return None;
    }
    let parts: Vec<&str> = acc.split('+').collect();
    if parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    if parts.len() == 1 {
        let key = map_key(parts[0])?;
        return if is_function_key(&key) { Some(key) } else { None };
    }
    let (mod_parts, key_part) = (&parts[..parts.len() - 1], parts[parts.len() - 1]);
    let (mut alt, mut sup, mut ctrl, mut shift) = (false, false, false, false);
    for m in mod_parts {
        match m.to_ascii_lowercase().as_str() {
            "alt" | "option" => {
                if alt {
                    return None;
                }
                alt = true;
            }
            "cmd" | "command" | "super" | "meta" => {
                if sup {
                    return None;
                }
                sup = true;
            }
            "ctrl" | "control" => {
                if ctrl {
                    return None;
                }
                ctrl = true;
            }
            "shift" => {
                if shift {
                    return None;
                }
                shift = true;
            }
            _ => return None,
        }
    }
    let key = map_key(key_part)?;
    let mut out: Vec<String> = Vec::new();
    if alt {
        out.push("Alt".into());
    }
    if sup {
        out.push("Super".into());
    }
    if ctrl {
        out.push("Ctrl".into());
    }
    if shift {
        out.push("Shift".into());
    }
    out.push(key);
    Some(out.join("+"))
}

pub trait ShortcutRegistrar: Send + Sync {
    fn register(
        &self,
        acc: &str,
        slot: HotkeySlot,
        callback: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), String>;
    fn unregister(&self, acc: &str);
}

struct Registered {
    electron: String,
    #[allow(dead_code)]
    callback: Arc<dyn Fn() + Send + Sync>,
}

pub struct Hotkeys {
    registrar: Arc<dyn ShortcutRegistrar>,
    slots: Mutex<HashMap<HotkeySlot, Registered>>,
}

impl Hotkeys {
    pub fn new(registrar: Arc<dyn ShortcutRegistrar>) -> Self {
        Self {
            registrar,
            slots: Mutex::new(HashMap::new()),
        }
    }

    pub fn set(
        &self,
        slot: HotkeySlot,
        acc: &str,
        callback: Arc<dyn Fn() + Send + Sync>,
    ) -> AppResult<()> {
        let mut slots = self.slots.lock().unwrap();
        if let Some(cur) = slots.get(&slot) {
            if cur.electron == acc {
                return Ok(());
            }
        }
        if normalize_electron_accelerator(acc).is_none() {
            return Err(ApiError::new("HOTKEY_CONFLICT", HOTKEY_CONFLICT_MSG));
        }
        self.registrar
            .register(acc, slot, callback.clone())
            .map_err(|_| ApiError::new("HOTKEY_CONFLICT", HOTKEY_CONFLICT_MSG))?;
        if let Some(prev) = slots.remove(&slot) {
            self.registrar.unregister(&prev.electron);
        }
        slots.insert(
            slot,
            Registered {
                electron: acc.to_string(),
                callback,
            },
        );
        Ok(())
    }

    pub fn register_startup(
        &self,
        slot: HotkeySlot,
        desired: &str,
        default: &str,
        callback: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Option<String>, String> {
        if self.set(slot, desired, callback.clone()).is_ok() {
            return Ok(None);
        }
        match self.set(slot, default, callback) {
            Ok(()) => Ok(Some(default.to_string())),
            Err(e) => Err(e.message),
        }
    }

    pub fn current(&self, slot: HotkeySlot) -> Option<String> {
        self.slots
            .lock()
            .unwrap()
            .get(&slot)
            .map(|r| r.electron.clone())
    }

    pub fn unregister_all(&self) {
        let entries: Vec<Registered> = {
            let mut slots = self.slots.lock().unwrap();
            let vals = slots.values().map(|r| Registered {
                electron: r.electron.clone(),
                callback: r.callback.clone(),
            }).collect();
            slots.clear();
            vals
        };
        for r in entries {
            self.registrar.unregister(&r.electron);
        }
    }
}

pub struct TauriShortcutRegistrar {
    app: AppHandle,
}

impl TauriShortcutRegistrar {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl ShortcutRegistrar for TauriShortcutRegistrar {
    fn register(
        &self,
        acc: &str,
        _slot: HotkeySlot,
        callback: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), String> {
        let normalized = normalize_electron_accelerator(acc)
            .ok_or_else(|| format!("invalid accelerator: {acc}"))?;
        let shortcut = Shortcut::from_str(&normalized).map_err(|e| e.to_string())?;
        let cb = callback.clone();
        self.app
            .global_shortcut()
            .on_shortcut(shortcut, move |_app, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    cb();
                }
            })
            .map_err(|e| e.to_string())
    }

    fn unregister(&self, acc: &str) {
        if let Some(normalized) = normalize_electron_accelerator(acc) {
            if let Ok(shortcut) = Shortcut::from_str(&normalized) {
                let _ = self.app.global_shortcut().unregister(shortcut);
            }
        }
    }
}
