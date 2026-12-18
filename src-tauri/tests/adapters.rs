use done_lib::platform::macos::autostart::*;
use done_lib::platform::macos::hotkeys::*;
use std::sync::{Arc, Mutex};

#[test]
fn electron_accelerator_normalization() {
    assert_eq!(
        normalize_electron_accelerator("Alt+Cmd+A").as_deref(),
        Some("Alt+Super+KeyA")
    );
    assert_eq!(
        normalize_electron_accelerator("Ctrl+Shift+1").as_deref(),
        Some("Ctrl+Shift+Digit1")
    );
    assert_eq!(
        normalize_electron_accelerator("Super+Space").as_deref(),
        Some("Super+Space")
    );
    assert_eq!(
        normalize_electron_accelerator("Alt+Cmd+F5").as_deref(),
        Some("Alt+Super+F5")
    );
    assert_eq!(normalize_electron_accelerator(""), None);
    assert_eq!(normalize_electron_accelerator("Alt+"), None);
    assert_eq!(normalize_electron_accelerator("Alt+A+B"), None);
    assert_eq!(normalize_electron_accelerator("Hyper+A"), None);
    // 额外边界：重复修饰键、无修饰普通键、单功能键、标点
    assert_eq!(normalize_electron_accelerator("Alt+Alt+A"), None);
    assert_eq!(normalize_electron_accelerator("A"), None);
    assert_eq!(normalize_electron_accelerator("F5").as_deref(), Some("F5"));
    assert_eq!(
        normalize_electron_accelerator("Cmd+Option+;").as_deref(),
        Some("Alt+Super+Semicolon")
    );
    assert_eq!(
        normalize_electron_accelerator("Shift+Ctrl+Alt+Cmd+Z").as_deref(),
        Some("Alt+Super+Ctrl+Shift+KeyZ")
    );
}

struct FakeRegistrar {
    registered: Mutex<Vec<String>>,
    reject: Vec<String>,
}

impl ShortcutRegistrar for FakeRegistrar {
    fn register(
        &self,
        acc: &str,
        _slot: HotkeySlot,
        _cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), String> {
        if self.reject.iter().any(|r| r == acc) {
            return Err(format!("conflict {acc}"));
        }
        self.registered.lock().unwrap().push(acc.to_string());
        Ok(())
    }
    fn unregister(&self, acc: &str) {
        self.registered.lock().unwrap().retain(|x| x != acc);
    }
}

#[test]
fn hotkey_conflict_keeps_old_registration_and_setting() {
    let reg = Arc::new(FakeRegistrar {
        registered: Mutex::new(vec![]),
        reject: vec!["Alt+Cmd+B".into()],
    });
    let hotkeys = Hotkeys::new(reg.clone());
    let cb: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    hotkeys
        .set(HotkeySlot::QuickAdd, "Alt+Cmd+A", cb.clone())
        .unwrap();
    let err = hotkeys
        .set(HotkeySlot::QuickAdd, "Alt+Cmd+B", cb.clone())
        .unwrap_err();
    assert_eq!(err.code, "HOTKEY_CONFLICT");
    assert_eq!(
        err.message,
        "快捷键注册失败（被占用或格式无效），已保留原设置"
    );
    assert_eq!(
        hotkeys.current(HotkeySlot::QuickAdd).as_deref(),
        Some("Alt+Cmd+A")
    );
    assert_eq!(*reg.registered.lock().unwrap(), vec!["Alt+Cmd+A"]);

    // 成功替换会注销旧注册
    hotkeys
        .set(HotkeySlot::QuickAdd, "Alt+Cmd+C", cb.clone())
        .unwrap();
    assert_eq!(
        hotkeys.current(HotkeySlot::QuickAdd).as_deref(),
        Some("Alt+Cmd+C")
    );
    assert_eq!(*reg.registered.lock().unwrap(), vec!["Alt+Cmd+C"]);

    // 未修改值直接 Ok
    hotkeys.set(HotkeySlot::QuickAdd, "Alt+Cmd+C", cb).unwrap();
    assert_eq!(*reg.registered.lock().unwrap(), vec!["Alt+Cmd+C"]);
}

#[test]
fn hotkey_startup_falls_back_to_default() {
    let reg = Arc::new(FakeRegistrar {
        registered: Mutex::new(vec![]),
        reject: vec!["Bad+Key".into()],
    });
    let hotkeys = Hotkeys::new(reg.clone());
    let cb: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let fallback = hotkeys
        .register_startup(HotkeySlot::QuickAdd, "Bad+Key", "Alt+Cmd+A", cb.clone())
        .unwrap();
    assert_eq!(fallback.as_deref(), Some("Alt+Cmd+A"));
    assert_eq!(
        hotkeys.current(HotkeySlot::QuickAdd).as_deref(),
        Some("Alt+Cmd+A")
    );

    let reg2 = Arc::new(FakeRegistrar {
        registered: Mutex::new(vec![]),
        reject: vec!["Alt+Cmd+B".into()],
    });
    let hk2 = Hotkeys::new(reg2);
    let none = hk2
        .register_startup(HotkeySlot::ShowMain, "Alt+Cmd+W", "Alt+Cmd+B", cb.clone())
        .unwrap();
    assert_eq!(none, None);
    assert_eq!(
        hk2.current(HotkeySlot::ShowMain).as_deref(),
        Some("Alt+Cmd+W")
    );
    assert_eq!(HotkeySlot::QuickAdd.setting_key(), "quickadd_shortcut");
    assert_eq!(HotkeySlot::ShowMain.setting_key(), "show_main_shortcut");
    assert_eq!(HotkeySlot::ToggleStrip.setting_key(), "toggle_strip_shortcut");
    assert_eq!(HotkeySlot::QuickAdd.default_accelerator(), "Alt+Cmd+A");
    assert_eq!(HotkeySlot::ShowMain.default_accelerator(), "Alt+Cmd+W");
    assert_eq!(HotkeySlot::ToggleStrip.default_accelerator(), "Alt+Cmd+S");
}

#[test]
fn hotkey_startup_both_fail_and_unregister_all() {
    let reg = Arc::new(FakeRegistrar {
        registered: Mutex::new(vec![]),
        reject: vec!["Alt+Cmd+A".into(), "Alt+Cmd+B".into()],
    });
    let hotkeys = Hotkeys::new(reg.clone());
    let cb: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    assert!(hotkeys
        .register_startup(HotkeySlot::QuickAdd, "Alt+Cmd+A", "Alt+Cmd+B", cb.clone())
        .is_err());
    hotkeys
        .set(HotkeySlot::QuickAdd, "Alt+Cmd+W", cb.clone())
        .unwrap();
    hotkeys
        .set(HotkeySlot::ShowMain, "Alt+Cmd+X", cb)
        .unwrap();
    assert_eq!(reg.registered.lock().unwrap().len(), 2);
    hotkeys.unregister_all();
    assert!(reg.registered.lock().unwrap().is_empty());
    assert!(hotkeys.current(HotkeySlot::QuickAdd).is_none());
    assert!(hotkeys.current(HotkeySlot::ShowMain).is_none());
}

#[test]
fn launch_agent_plist_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let plist = dir.path().join("LaunchAgents/com.done.todo.plist");
    let bin = std::path::Path::new("/Applications/Done.app/Contents/MacOS/Done");
    assert!(!is_enabled_plist(&plist, bin));
    enable_plist(&plist, bin).unwrap();
    assert!(is_enabled_plist(&plist, bin));
    let xml = std::fs::read_to_string(&plist).unwrap();
    assert!(xml.contains("<string>com.done.todo</string>"));
    assert!(xml.contains("<string>--hidden</string>"));
    assert!(xml.contains("/Applications/Done.app/Contents/MacOS/Done"));
    assert!(xml.contains("<key>RunAtLoad</key>"));
    assert!(xml.contains("<true/>"));
    assert!(!is_enabled_plist(&plist, std::path::Path::new("/Other/Done")));
    disable_plist(&plist).unwrap();
    assert!(!is_enabled_plist(&plist, bin));
    assert!(!plist.exists());
    // 再次 disable 幂等
    disable_plist(&plist).unwrap();
}
