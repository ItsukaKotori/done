use crate::error::{ApiError, AppResult};
use std::path::{Path, PathBuf};

pub const AUTOSTART_LABEL: &str = "com.done.todo";

pub fn default_plist_path() -> AppResult<PathBuf> {
    let home = std::env::var("HOME").map_err(|e| {
        ApiError::new("INTERNAL", format!("无法确定用户主目录: {e}"))
    })?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{AUTOSTART_LABEL}.plist")))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn plist_xml(app_binary: &Path) -> String {
    let bin = xml_escape(&app_binary.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{AUTOSTART_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{bin}</string>
    <string>--hidden</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <false/>
</dict>
</plist>
"#
    )
}

pub fn enable_plist(path: &Path, app_binary: &Path) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(ApiError::internal)?;
    }
    let xml = plist_xml(app_binary);
    let tmp = path.with_extension("plist.tmp");
    std::fs::write(&tmp, xml).map_err(ApiError::internal)?;
    std::fs::rename(&tmp, path).map_err(ApiError::internal)?;
    Ok(())
}

pub fn disable_plist(path: &Path) -> AppResult<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(ApiError::internal(e)),
    }
}

pub fn is_enabled_plist(path: &Path, app_binary: &Path) -> bool {
    let Ok(xml) = std::fs::read_to_string(path) else {
        return false;
    };
    let bin = format!("<string>{}</string>", xml_escape(&app_binary.to_string_lossy()));
    xml.contains(&format!("<string>{AUTOSTART_LABEL}</string>"))
        && xml.contains(&bin)
        && xml.contains("<string>--hidden</string>")
        && xml.contains("<key>RunAtLoad</key>")
        && xml.contains("<true/>")
}
