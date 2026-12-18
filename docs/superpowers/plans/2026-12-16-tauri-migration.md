# Done. 迁移到 Tauri 2 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用 Tauri 2 + Rust 完整替换 Electron 桌面应用 Done. 的主进程，保留现有 React 界面与全部功能，产出 macOS arm64 的 `.app` / `.dmg`。

**Architecture:** 后端为 `src-tauri/` 单一 Rust crate（`done_lib`），持有 `rusqlite` 数据库、调度器、系统集成（窗口/托盘/菜单/通知/热键/Keychain/自启动/单实例）与全部 `#[tauri::command]`；渲染层经 `src/renderer/src/lib/api.ts` 的类型化 `invoke` 封装直连命令、经 `listen` 订阅事件。迁移分阶段并行搭建 Tauri 脚手架，待 Rust 核心与命令层测试通过后统一切换渲染层，最后删除 Electron 与旧构建链并打包验证。

**Tech Stack:** Tauri 2（2.13.x）、Rust（stable 1.100+）、rusqlite 0.43（bundled）、Tokio、reqwest、chrono、keyring、Tauri dialog/opener/global-shortcut 插件；React 19、TypeScript strict、Vite 8、Tailwind CSS 4、Vitest 5（仅渲染层/共享纯逻辑）。

**Spec:** `docs/superpowers/specs/2026-12-16-tauri-migration-design.md`

## Global Constraints

- 仅实现 macOS arm64；不实现 Windows 打包或 Windows 专属行为，但渲染层现有非 mac 分支保留不删。
- 全新空库：数据库位于 `~/Library/Application Support/com.done.todo/todo.db`，schema 版本 `SCHEMA_VERSION = 4`，表结构与 `src/main/db/schema.ts` 逐字一致；不读取、不迁移、不写入旧目录 `~/Library/Application Support/done/`。
- 删除 Electron 后，前端不得再出现 `window.api` 或 `src/shared/ipc.ts` 的 `R<T>` 信封；所有调用经 `invoke` 直连，错误以 `{ code, message }` reject，前端统一转换为 `ApiError`。
- 错误码与文案按规格 §4.4 保留：`AI_DISABLED`、`AI_NOT_CONFIGURED`、`AI_NO_KEYRING`、`AI_AUTH`、`AI_HTTP`、`AI_BAD_OUTPUT`、`AI_TIMEOUT`、`AI_NETWORK`、`HOTKEY_CONFLICT`、`NOTIFY_UNSUPPORTED`、`OPEN_FOLDER_FAILED`、`INTERNAL`。
- API Key 仅存 macOS Keychain（service `com.done.todo`，account `ai_api_key`）；任何命令返回值、事件、SQLite、导出文件、日志中都不得出现完整 key；`ai_key_hint` 只返回 `…` + 末 4 位。
- 消息/文件默认值与文案保持：`done-<today>.json`、`done-log-<today>.log`、`done-export v1`、`HOTKEY_CONFLICT` 原文、暂停提醒弹框原文；macOS 通知权限不可用文案为 `系统通知不可用，请到系统设置 → 通知 中开启 Done. 的通知权限`。
- 本次实施**不执行 `git commit` / `git push`**（除非用户明确要求）；每个任务以“运行测试/检查通过”为检查点。禁止使用裸 `git stash` / `git stash pop`。
- 所有 Rust 测试使用临时目录或内存 SQLite、假时钟、假 HTTP transport、假 Keychain、假通知器；不访问真实网络、真实用户钥匙串或真实系统通知。
- 测试命令固定为：`cargo test --manifest-path src-tauri/Cargo.toml`、`npm run typecheck`、`npm test`、`npm run build`（清理完成后的最终命令）。

---

## 任务 1：并行加入 Tauri 2 脚手架与标准 Vite 构建

**Files:**
- Create: `vite.config.ts`
- Create: `src/renderer/probe.html`
- Create: `src/renderer/src/probe.tsx`
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/build.rs`
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/lib.rs`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/capabilities/default.json`
- Create: `src-tauri/icons/icon.icns`（从 `build/icon.icns` 复制）、`src-tauri/icons/icon.png`（从 `build/icon.png` 复制）、`src-tauri/icons/trayTemplate.png` 与 `src-tauri/icons/trayTemplate@2x.png`（从 `resources/` 复制）
- Modify: `package.json`（新增 Tauri 依赖与脚本，暂保留 Electron 脚本不动）
- Modify: `.gitignore`（加入 `src-tauri/target/`、`src-tauri/gen/`）

**Interfaces:**
- Produces: `npm run dev:web`（Vite dev server，端口 5173）、`npm run build:web`（renderer 输出到仓库根 `dist/`）、`npm run tauri:dev`（启动 Tauri 2 探针窗）；暂存 probe 命令 `probe_ping() -> String`。

- [ ] **Step 1: 安装 Tauri JS 依赖并保留旧脚本**

```bash
npm install @tauri-apps/api@^2
npm install -D @tauri-apps/cli@^2
```

在 `package.json` 的 `scripts` 中加入（不修改现有 `dev` / `build` / `typecheck` / `test`，保证旧 Electron 入口在切换前仍可用）：

```json
"dev:web": "vite",
"build:web": "vite build",
"tauri:dev": "tauri dev",
"tauri:build": "tauri build"
```

- [ ] **Step 2: 创建标准 Vite 配置**

`vite.config.ts`：

```ts
import { defineConfig, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { resolve } from 'node:path'

const PROD_CSP =
  "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:"

function prodCsp(): Plugin {
  return {
    name: 'done-prod-csp',
    apply: 'build',
    transformIndexHtml: {
      order: 'post',
      handler(html) {
        return [{
          tag: 'meta',
          injectTo: 'head-prepend',
          attrs: { 'http-equiv': 'Content-Security-Policy', content: PROD_CSP },
        }]
      },
    },
  }
}

export default defineConfig({
  root: resolve(__dirname, 'src/renderer'),
  base: './',
  server: { port: 5173, strictPort: true },
  build: {
    outDir: resolve(__dirname, 'dist'),
    emptyOutDir: true,
  },
  resolve: {
    alias: {
      '@': resolve(__dirname, 'src/renderer/src'),
      '@shared': resolve(__dirname, 'src/shared'),
    },
  },
  plugins: [react(), tailwindcss(), prodCsp()],
})
```

- [ ] **Step 3: 创建临时探针页面与入口**

`src/renderer/probe.html`：

```html
<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Done. Tauri Probe</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/probe.tsx"></script>
  </body>
</html>
```

`src/renderer/src/probe.tsx`：

```tsx
import { createRoot } from 'react-dom/client'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'

function Probe() {
  return (
    <main style={{ padding: 24, fontFamily: 'system-ui' }}>
      <h1>Done. Tauri Probe</h1>
      <p>window label: {getCurrentWindow().label}</p>
      <button onClick={() => void invoke('probe_ping').then((v) => alert(String(v)))}>
        Ping
      </button>
    </main>
  )
}

createRoot(document.getElementById('root')!).render(<Probe />)
```

- [ ] **Step 4: 创建 Rust 脚手架与最小 Tauri 配置**

`src-tauri/Cargo.toml`（依赖一次列全，后续任务直接使用；`objc2` 系列版本由 `cargo add` 解析并锁定在 `Cargo.lock`）：

```toml
[package]
name = "done"
version = "0.1.0"
description = "Done. local-first todo app"
authors = ["itsuka"]
edition = "2021"

[lib]
name = "done_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["tray-icon", "image-png"] }
tauri-plugin-dialog = "2"
tauri-plugin-opener = "2"
tauri-plugin-global-shortcut = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
rusqlite = { version = "0.43", features = ["bundled"] }
chrono = { version = "0.4", features = ["clock"] }
tokio = { version = "1", features = ["sync", "time", "rt", "macros"] }
reqwest = { version = "0.12", default-features = false, features = ["json", "rustls-tls"] }
keyring = { version = "3", features = ["apple-native"] }
async-trait = "0.1"
log = "0.4"
libc = "0.2"
objc2 = "0.6"
block2 = "0.6"

[dev-dependencies]
tempfile = "3"
```

执行 `cargo add --manifest-path src-tauri/Cargo.toml -p done objc2-foundation objc2-user-notifications`（若该命令因包名/版本不可用，改用 `objc2-foundation` 与 `objc2-user-notifications` 的当前可用版本写入 `Cargo.toml` 并锁定）——这三个 crate 仅用于 macOS 通知/窗口原生适配。

`src-tauri/build.rs`：

```rust
fn main() {
    tauri_build::build()
}
```

`src-tauri/src/main.rs`：

```rust
fn main() {
    done_lib::run();
}
```

`src-tauri/src/lib.rs`：

```rust
#[tauri::command]
fn probe_ping() -> String {
    "pong".into()
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![probe_ping])
        .run(tauri::generate_context!())
        .expect("error while running Done.");
}
```

`src-tauri/tauri.conf.json`：

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "Done.",
  "version": "0.1.0",
  "identifier": "com.done.todo",
  "build": {
    "beforeDevCommand": "npm run dev:web",
    "devUrl": "http://localhost:5173",
    "beforeBuildCommand": "npm run build:web",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "label": "probe",
        "url": "probe.html",
        "width": 760,
        "height": 560,
        "title": "Done. Tauri Probe"
      }
    ],
    "security": { "csp": null }
  },
  "bundle": {
    "active": true,
    "targets": ["app", "dmg"],
    "icon": ["icons/icon.icns"],
    "macOS": {
      "category": "public.app-category.productivity",
      "signingIdentity": "-",
      "hardenedRuntime": false
    }
  }
}
```

`src-tauri/capabilities/default.json`：

```json
{
  "identifier": "default",
  "description": "Minimal renderer capabilities",
  "windows": ["main", "quickadd", "strip", "probe"],
  "permissions": ["core:event:default", "core:window:allow-start-dragging"]
}
```

复制图标：

```bash
mkdir -p src-tauri/icons
cp build/icon.icns src-tauri/icons/icon.icns
cp build/icon.png src-tauri/icons/icon.png
cp resources/trayTemplate.png src-tauri/icons/trayTemplate.png
cp 'resources/trayTemplate@2x.png' 'src-tauri/icons/trayTemplate@2x.png'
```

- [ ] **Step 5: 验证 scaffold 构建与运行**

Run: `npm run build:web`
Expected: `dist/index.html` 生成，命令退出码 0。

Run: `cargo check --manifest-path src-tauri/Cargo.toml`
Expected: 编译通过（首次会下载/编译依赖）。

Run: `npm run tauri:dev`
Expected: 弹出 760×560 探针窗，显示 `window label: probe`；点击 Ping 弹出 `pong`。验证后关闭窗口。

---

## 任务 2：macOS 高风险能力探针（通知点击、标题栏/拖拽、托盘、热键、Keychain、LaunchAgent）

**Files:**
- Create: `src-tauri/src/probe.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/renderer/src/probe.tsx`
- Modify: `src-tauri/tauri.conf.json`（probe 窗口启用 Overlay 标题栏、`hiddenTitle`、最小尺寸与 `inner_size` 等）

**Interfaces:**
- Produces: 已验证的适配器选型：原生 `UNUserNotificationCenter` delegate（若插件不满足点击回调）、Tauri 托盘 API、`tauri-plugin-global-shortcut`、`keyring`、LaunchAgent plist；临时 probe 命令 `probe_notify`、`probe_keychain`、`probe_hotkey`、`probe_autostart`、`probe_tray`、`probe_notify_clicked` 事件（在任务 11 / 15 移除）。

- [ ] **Step 1: 扩展探针页面**

在 `probe.tsx` 中追加按钮并订阅事件（`@tauri-apps/api/event` 的 `listen`）：

```tsx
import { listen } from '@tauri-apps/api/event'
import { useEffect, useState } from 'react'

// 在组件内：
const [log, setLog] = useState<string[]>([])
useEffect(() => {
  let off: (() => void) | undefined
  void listen<string>('probe:notify-clicked', (e) => {
    setLog((l) => [`notify clicked: ${e.payload}`, ...l])
  }).then((fn) => { off = fn })
  return () => off?.()
}, [])

// 页面增加按钮：
<button onClick={() => void invoke('probe_notify', { title: 'Done.', body: '探针通知' })}>
  发送通知
</button>
<button onClick={() => void invoke<string>('probe_keychain').then((v) => setLog((l) => [v, ...l]))}>
  Keychain 往返
</button>
<button onClick={() => void invoke('probe_hotkey', { acc: 'Alt+Cmd+A' }).then(() => setLog((l) => ['hotkey registered', ...l]))}>
  注册全局热键
</button>
<button onClick={() => void invoke<boolean>('probe_autostart', { enabled: true }).then((v) => setLog((l) => [`autostart=${v}`, ...l]))}>
  开启自启
</button>
<button onClick={() => void invoke<boolean>('probe_autostart', { enabled: false }).then((v) => setLog((l) => [`autostart=${v}`, ...l]))}>
  关闭自启
</button>
<button onClick={() => void invoke('probe_tray')}>创建托盘</button>
```

页面头部元素加 `data-tauri-drag-region`，用于验证拖拽。

- [ ] **Step 2: 写入探针命令（临时实现）**

`src-tauri/src/probe.rs` 提供以下命令签名（内部使用最终将落入 `platform/macos` 的 API；探针阶段允许最小实现）：

```rust
use tauri::AppHandle;

#[tauri::command]
pub fn probe_notify(app: AppHandle, title: String, body: String) -> Result<(), String>;
// 点通知后：app.emit_to("probe", "probe:notify-clicked", "ok")

#[tauri::command]
pub fn probe_keychain() -> Result<String, String>;
// keyring Entry::new("com.done.todo", "probe_key").set_password("ok") 后 get_password 返回 "ok"

#[tauri::command]
pub fn probe_hotkey(app: AppHandle, acc: String) -> Result<(), String>;
// 通过 tauri-plugin-global-shortcut 注册，再次调用同键应能先注销再注册

#[tauri::command]
pub fn probe_autostart(enabled: bool) -> Result<bool, String>;
// 写入/删除 ~/Library/LaunchAgents/com.done.todo.plist（带 --hidden），返回当前是否存在

#[tauri::command]
pub fn probe_tray(app: AppHandle) -> Result<(), String>;
// 创建模板托盘图标（icons/trayTemplate.png，icon_as_template(true)）与右键菜单
```

在 `lib.rs` 使用 `tauri_plugin_dialog::init()`, `tauri_plugin_opener::init()`, `tauri_plugin_global_shortcut::Builder::new().build()` 挂载插件并注册以上命令。探针用 `tauri.conf.json` 的 probe 窗口改用程序化创建或配置 `titleBarStyle: "Overlay"`, `hiddenTitle: true`（同时去掉原生标题栏区域），验证红绿灯位置与拖拽区。

> 说明：通知若用 `tauri-plugin-notification` 无法拿到点击回调，立即改为 `UNUserNotificationCenter` 原生 delegate 封装：应用启动时设置 `UNUserNotificationCenter.currentNotificationCenter().delegate`，在 `userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:` 中读取 `userInfo` 并调用 Rust 回调（探针中即发送 `probe:notify-clicked`）。

- [ ] **Step 3: 手动执行探针验收**

Run: `npm run tauri:dev`

依次验证并记录结果（不通过则先修复/换适配器，再进入任务 3）：

1. 标题栏：红绿灯可见且与 36px 头部垂直对齐；拖拽头部可移动窗口；点击按钮不触发拖拽。
2. 通知：首次触发出现系统授权弹窗；允许后（应用保持运行）通知出现在通知中心；点击通知后探针页面日志出现 `notify clicked: ok`。
3. 托盘：出现模板图标，随系统深浅色反色；右键弹出菜单；左键回调可触发。
4. 全局热键：注册 `Alt+Cmd+A` 成功；重复注册同一键不崩溃；模拟占用/非法格式返回错误。
5. Keychain：往返成功返回 `ok`（若出现系统钥匙串访问提示，允许并记录 ad-hoc 构建的提示行为）。
6. 自启动：开启后 `~/Library/LaunchAgents/com.done.todo.plist` 存在且含 `--hidden`；关闭后文件移除。

Run: `cargo check --manifest-path src-tauri/Cargo.toml`
Expected: 通过。

---

## 任务 3：错误模型、文件日志与数据库基础

**Files:**
- Create: `src-tauri/src/error.rs`
- Create: `src-tauri/src/logging.rs`
- Create: `src-tauri/src/db/mod.rs`
- Create: `src-tauri/src/db/schema.rs`
- Create: `src-tauri/tests/common/mod.rs`
- Create: `src-tauri/tests/db.rs`
- Modify: `src-tauri/src/lib.rs`（声明模块 `pub mod error; pub mod logging; pub mod db;`）

**Interfaces:**
- Produces:
  - `pub struct ApiError { pub code: String, pub message: String }`，实现 `Serialize`（camelCase 两个字段）、`Display`、`Error`；`pub type AppResult<T> = Result<T, ApiError>`；`ApiError::new(code, message)`、`ApiError::internal(impl Display)`、`From<rusqlite::Error>`、`From<serde_json::Error>`。
  - `logging::init(log_dir: &Path) -> AppResult<()>`；`logging::log_file_path(log_dir: &Path) -> PathBuf`。
  - `db::open_db(data_dir: &Path) -> AppResult<DbHandle>`，`pub struct DbHandle { pub conn: Connection, pub corrupt_file: Option<String> }`（损坏时 `corrupt_file = Some("todo.db.corrupt.<ts>".to_string())`，否则 `None`）；`db::migrate(conn: &mut Connection) -> AppResult<()>`；`db::integrity_ok(file: &Path) -> bool`；`db::now_ms() -> i64`。
  - 测试辅助 `tests/common/mod.rs`：`pub fn test_db() -> (tempfile::TempDir, rusqlite::Connection)`（创建临时目录调用 `open_db` 并返回其连接）。

- [ ] **Step 1: 写数据库失败测试**

`src-tauri/tests/db.rs`：

```rust
mod common;

use done_lib::db::{integrity_ok, migrate, open_db};
use rusqlite::Connection;

#[test]
fn fresh_db_migrates_to_schema_v4_with_tables() {
    let dir = tempfile::tempdir().unwrap();
    let handle = open_db(dir.path()).unwrap();
    assert!(handle.corrupt_file.is_none());
    let ver: i64 = handle.conn
        .pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
    assert_eq!(ver, 4);
    let tables: Vec<String> = handle.conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0)).unwrap()
        .map(Result::unwrap).collect();
    assert_eq!(tables, vec![
        "occurrence_states", "reminders", "settings", "task_timers", "todos",
    ]);
    let fk: i64 = handle.conn
        .pragma_query_value(None, "foreign_keys", |r| r.get(0)).unwrap();
    assert_eq!(fk, 1);
}

#[test]
fn corrupt_db_is_renamed_and_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("todo.db");
    std::fs::write(&file, b"not a sqlite database").unwrap();
    assert!(!integrity_ok(&file));
    let handle = open_db(dir.path()).unwrap();
    assert!(handle.corrupt_file.as_deref().is_some_and(|n| n.starts_with("todo.db.corrupt.")));
    assert!(integrity_ok(&file));
    let corrupt: Vec<_> = std::fs::read_dir(dir.path()).unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("todo.db.corrupt."))
        .collect();
    assert_eq!(corrupt.len(), 1);
}

#[test]
fn healthy_db_reopens_without_recovery_and_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut h = open_db(dir.path()).unwrap();
        h.conn.execute(
            "INSERT INTO settings (key, value) VALUES ('theme', '\"dark\"')",
            [],
        ).unwrap();
        migrate(&mut h.conn).unwrap();
    }
    let h = open_db(dir.path()).unwrap();
    assert!(h.corrupt_file.is_none());
    let v: String = h.conn
        .query_row("SELECT value FROM settings WHERE key='theme'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, "\"dark\"");
}
```

- [ ] **Step 2: 运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test db`
Expected: 编译失败，提示 `done_lib::db` / `open_db` 不存在。

- [ ] **Step 3: 实现错误模型与日志**

`error.rs`：

```rust
use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

pub type AppResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into() }
    }
    pub fn internal(e: impl fmt::Display) -> Self {
        Self::new("INTERNAL", e.to_string())
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for ApiError {}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self { Self::internal(e) }
}
impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self { Self::internal(e) }
}
```

`logging.rs`：实现一个最小 `log::Log`（`OnceLock<Mutex<File>>` 或初始化时打开文件；每次写入前检查大小，超过 5MB 将 `done.log` 重命名为 `done.log.1` 并重新创建；写入时间戳、级别、目标、消息）；`init(log_dir)` 创建目录、打开 `done.log`、安装 logger；`log_file_path(dir) = dir.join("done.log")`。测试位于 `logging.rs` 的 `#[cfg(test)]`：写入超过阈值的小阈值版本可测轮转（抽出 `rotate_if_needed(path, max_bytes)` 以便测试）。

- [ ] **Step 4: 实现 schema 与 open_db**

`db/schema.rs`：将 `src/main/db/schema.ts` 的 4 个版本 SQL 原样转为：

```rust
pub const SCHEMA_VERSION: i64 = 4;

pub fn migrations(version: i64) -> Option<&'static [&'static str]> {
    match version {
        1 => Some(&[
            r#"CREATE TABLE todos (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              title TEXT NOT NULL,
              notes TEXT,
              priority INTEGER NOT NULL DEFAULT 1,
              due_date TEXT,
              time_of_day TEXT,
              repeat_type TEXT NOT NULL DEFAULT 'none',
              repeat_interval INTEGER,
              repeat_weekdays TEXT,
              monthly_mode TEXT,
              monthly_day INTEGER,
              monthly_weekday INTEGER,
              monthly_which INTEGER,
              start_date TEXT,
              completed_at INTEGER,
              created_at INTEGER NOT NULL,
              updated_at INTEGER NOT NULL)"#,
            "CREATE INDEX idx_todos_due ON todos(due_date)",
            r#"CREATE TABLE occurrence_states (
              todo_id INTEGER NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
              occurrence_date TEXT NOT NULL,
              status TEXT NOT NULL,
              PRIMARY KEY (todo_id, occurrence_date))"#,
            r#"CREATE TABLE reminders (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              todo_id INTEGER NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
              occurrence_date TEXT NOT NULL,
              fire_at INTEGER NOT NULL,
              status TEXT NOT NULL DEFAULT 'pending',
              snoozed_until INTEGER,
              created_at INTEGER NOT NULL)"#,
            "CREATE INDEX idx_reminders_due ON reminders(status, fire_at)",
            "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        ]),
        2 => Some(&[
            r#"CREATE TABLE task_timers (
              todo_id INTEGER NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
              occurrence_date TEXT NOT NULL,
              accumulated_ms INTEGER NOT NULL DEFAULT 0,
              running_since INTEGER,
              total_ms INTEGER,
              PRIMARY KEY (todo_id, occurrence_date))"#,
            "CREATE INDEX idx_task_timers_running ON task_timers(running_since)",
        ]),
        3 => Some(&["ALTER TABLE todos ADD COLUMN tags TEXT"]),
        4 => Some(&["ALTER TABLE occurrence_states ADD COLUMN completed_at INTEGER"]),
        _ => None,
    }
}
```

`db/mod.rs`：

```rust
pub mod schema;

use crate::error::{ApiError, AppResult};
use rusqlite::Connection;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct DbHandle {
    pub conn: Connection,
    pub corrupt_file: Option<String>,
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

pub fn integrity_ok(file: &Path) -> bool {
    let Ok(conn) = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return false;
    };
    matches!(conn.pragma_query_value(None, "integrity_check", |r| r.get::<_, String>(0)), Ok(v) if v == "ok")
}

pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    let ver: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let tx = conn.transaction()?;
    for v in (ver + 1)..=schema::SCHEMA_VERSION {
        if let Some(stmts) = schema::migrations(v) {
            for sql in stmts { tx.execute_batch(sql)?; }
        }
    }
    tx.pragma_update(None, "user_version", schema::SCHEMA_VERSION)?;
    tx.commit()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

pub fn open_db(data_dir: &Path) -> AppResult<DbHandle> {
    std::fs::create_dir_all(data_dir).map_err(ApiError::internal)?;
    let file = data_dir.join("todo.db");
    let mut corrupt_file = None;
    if file.exists() && !integrity_ok(&file) {
        let name = format!("todo.db.corrupt.{}", now_ms());
        std::fs::rename(&file, data_dir.join(&name)).map_err(ApiError::internal)?;
        corrupt_file = Some(name);
    }
    let mut conn = Connection::open(&file)?;
    migrate(&mut conn)?;
    Ok(DbHandle { conn, corrupt_file })
}
```

`tests/common/mod.rs`：

```rust
use done_lib::db::open_db;
use rusqlite::Connection;

pub fn test_db() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let handle = open_db(dir.path()).unwrap();
    (dir, handle.conn)
}
```

- [ ] **Step 5: 运行测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test db`
Expected: 3 tests PASS；另运行 `cargo test --manifest-path src-tauri/Cargo.toml logging` 验证日志轮转（若写成模块内单测）。

---

## 任务 4：领域类型、重复展开、标签与 DAO

**Files:**
- Create: `src-tauri/src/domain/mod.rs`
- Create: `src-tauri/src/domain/types.rs`
- Create: `src-tauri/src/domain/recurrence.rs`
- Create: `src-tauri/src/domain/tags.rs`
- Create: `src-tauri/src/db/dao.rs`
- Create: `src-tauri/src/db/models.rs`
- Create: `src-tauri/tests/recurrence.rs`
- Create: `src-tauri/tests/dao.rs`
- Modify: `src-tauri/src/db/mod.rs`（`pub mod dao; pub mod models;`）
- Modify: `src-tauri/src/lib.rs`（`pub mod domain;`）

**Interfaces:**
- Produces:
  - `domain::types`: `Priority` 用 `i64`（0/1/2）；枚举 `RepeatType { None, Daily, Weekly, Monthly, Custom }`（serde `snake_case`）、`MonthlyMode { ByDate, ByWeekday }`（serde `snake_case`）、`OccurrenceStatus { Active, Done, Skipped }`（serde `lowercase`）；结构体 `RecurrenceSpec`、`Todo`、`TodoDraft`、`TodoPatch`、`OccurrenceItem`、`TimerState`、`OccurrenceQuery`、`OccurrenceHistory`、`OccurrenceHistoryItem`、`StatsSummary`、`StatsDailyPoint`、`Export*` 全部 `#[serde(rename_all = "camelCase")]`；`TodoPatch` 使用 double-option 自定义反序列化区分“缺失”与 `null`（字段：title、notes、priority、dueDate、timeOfDay、repeatType、repeatInterval、repeatWeekdays、monthlyMode、monthlyDay、monthlyWeekday、monthlyWhich、startDate、completedAt、tags）；`TodoPatch::apply_to(&self, cur: &Todo) -> Todo`。
  - `domain::recurrence`: `date_to_num(&str) -> i64`、`format_date(i32,u32,u32) -> String`、`weekday_of(&str) -> u32`、`add_days(&str, i64) -> String`、`today_str(i64) -> String`、`date_to_local_ms(&str,&str) -> i64`、`occurs_on(&RecurrenceSpec,&str,&str) -> bool`、`occurrences_in_range(&RecurrenceSpec,&str,&str,&str) -> Vec<String>`、`next_occurrences(&RecurrenceSpec,&str,&str,usize,&std::collections::HashSet<String>) -> Vec<String>`。
  - `domain::tags::normalize_tags(Vec<String>) -> Vec<String>`。
  - `db::dao` 自由函数（全部接收 `&Connection`，写操作带显式时间戳参数）：
    - `create_todo(conn, &TodoDraft, now: i64) -> AppResult<Todo>`、`get_todo(conn, id) -> AppResult<Option<Todo>>`、`update_todo(conn, id, &Todo, updated_at: i64) -> AppResult<Option<Todo>>`、`delete_todo(conn, id) -> AppResult<()>`、`list_todos(conn, ListStatus) -> AppResult<Vec<Todo>>`、`list_active_todos(conn) -> AppResult<Vec<Todo>>`、`set_todo_completed(conn, id, at: i64) -> AppResult<()>`（`ListStatus { All, Open, Done }`）。
    - `set_occurrence_state(conn, todo_id, date, status, completed_at: Option<i64>)`、`delete_occurrence_state`、`get_occurrence_state -> Option<OccurrenceStatus>`、`get_occurrences_by_todo -> HashMap<String, OccurrenceStatus>`、`get_occurrence_details_by_todo -> HashMap<String, (OccurrenceStatus, Option<i64>)>`、`list_all_occurrence_states -> Vec<OccurrenceStateExport>`。
    - `insert_pending_reminder(conn, todo_id, date, fire_at, created_at)`、`insert_snoozed_reminder(...)`、`dismiss_reminders_for(conn, todo_id)`、`next_pending_reminder(conn, now) -> Option<Reminder>`、`list_expired_reminders(conn, now) -> Vec<Reminder>`、`mark_reminders_fired(conn, ids: &[i64])`。
    - `get_setting(conn, key) -> AppResult<Option<Value>>`、`set_setting(conn, key, &Value) -> AppResult<()>`、`all_settings(conn) -> AppResult<serde_json::Map<String, Value>>`。
    - `get_timer(conn, todo_id, date) -> AppResult<Option<TimerState>>`、`get_timers_by_todo(conn, todo_id) -> AppResult<HashMap<String, TimerState>>`、`upsert_timer(conn, todo_id, date, &TimerState) -> AppResult<()>`、`pause_all_running_timers(conn, now)`、`pause_timer(conn, todo_id, date, now)`、`settle_timer(conn, todo_id, date, now)`、`reset_completed_timer(conn, todo_id, date)`、`list_all_timers(conn) -> AppResult<Vec<ExportTimer>>`。

- [ ] **Step 1: 写重复引擎与标签测试**

`src-tauri/tests/recurrence.rs` 覆盖 `tests/unit/recurrence.test.ts` 的全部用例（同名/同断言移植为 `#[test]`）。至少包含：

```rust
use done_lib::domain::recurrence::*;
use done_lib::domain::tags::normalize_tags;
use done_lib::domain::types::{MonthlyMode, RecurrenceSpec, RepeatType};
use std::collections::HashSet;

fn base(repeat_type: RepeatType) -> RecurrenceSpec {
    RecurrenceSpec {
        repeat_type, repeat_interval: None, repeat_weekdays: None,
        monthly_mode: None, monthly_day: None, monthly_weekday: None, monthly_which: None,
    }
}

#[test]
fn monthly_by_date_31_skips_february_and_hits_march() {
    let spec = RecurrenceSpec {
        monthly_mode: Some(MonthlyMode::ByDate), monthly_day: Some(31), ..base(RepeatType::Monthly)
    };
    assert!(occurs_on(&spec, "2026-01-31", "2026-01-31"));
    assert!(!occurs_on(&spec, "2026-01-31", "2026-02-28"));
    assert!(occurs_on(&spec, "2026-01-31", "2026-03-31"));
}

#[test]
fn weekly_in_range_and_next_excludes_done_dates() {
    let spec = RecurrenceSpec {
        repeat_weekdays: Some(vec![1, 4]), ..base(RepeatType::Weekly)
    };
    let dates = occurrences_in_range(&spec, "2026-10-01", "2026-10-01", "2026-10-15");
    assert_eq!(dates, vec!["2026-10-01", "2026-10-05", "2026-10-08", "2026-10-12", "2026-10-15"]);
    let exclude: HashSet<String> = ["2026-10-05".to_string()].into();
    assert_eq!(next_occurrences(&spec, "2026-10-01", "2026-10-04", 2, &exclude),
        vec!["2026-10-08", "2026-10-12"]);
}

#[test]
fn next_occurrences_has_730_day_safety_valve() {
    let spec = RecurrenceSpec { monthly_day: Some(31), monthly_mode: Some(MonthlyMode::ByDate), ..base(RepeatType::Monthly) };
    // 永不出现的规则示例：weekly 空集合
    let never = base(RepeatType::Weekly);
    assert!(next_occurrences(&never, "2026-01-01", "2026-01-01", 1, &HashSet::new()).is_empty());
    let _ = spec;
}

#[test]
fn tags_trim_dedupe_drop_empty() {
    assert_eq!(normalize_tags(vec![" a ".into(), "".into(), "a".into(), "b".into()]), vec!["a", "b"]);
}
```

其余断言按 `tests/unit/recurrence.test.ts` 逐条移植：`none/daily/weekly/custom`、月度 `which=5` 最后一个、区间早于 start、`none` 未来/过去、长寿命任务锚点在三年前不被 730 天安全阀截断、`dateToLocalMs` 往返、DST 单调不减（可用 `chrono::Local` 对应 2026-03-08 / 2026-11-01 美国时区日期；若机器时区非 DST 时区，该测试断言仅验证往返与 `add_days` 跨月跨年，避免依赖运行机时区）、`add_days` 跨月跨年。

实现细节（`recurrence.rs`）：使用 `chrono::{Local, NaiveDate, Datelike, TimeZone, Duration}`；`weekday_of` 返回 `num_days_from_sunday()`；`date_to_local_ms` 将 `NaiveDate` + `NaiveTime` 解析为本地时间；`Local.from_local_datetime(...)`：`Single` 取该时刻，`Ambiguous` 取较早偏移，`None`（DST 缺口）从该本地时间起逐分钟向前找到首个有效本地时刻，以匹配 JS `Date` 归一行为；`next_occurrences` 的扫描上限为 `scan_from + 730 天`。

- [ ] **Step 2: 运行测试确认失败再实现通过**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test recurrence`
Expected: 初次编译失败；实现 `recurrence.rs`、`tags.rs`、`types.rs` 后全部 PASS。

- [ ] **Step 3: 写 DAO 测试**

`src-tauri/tests/dao.rs` 移植以下 Vitest 场景并全部使用 `common::test_db()`：

- `TodoDao`：create/get 往返、update 合成与 createdAt 保留、delete 级联清理 occurrence_states 与 reminders、setCompleted 与 list 过滤、tags 默认空/归一化/替换/读回/其他字段更新时保持。
- `OccurrenceDao`：setState upsert、deleteState 恢复 active、listAll 带 completedAt、空库返回空。
- `ReminderDao`：insertPending 幂等、nextPending 取最小 fireAt、`>` 与 `<=` 边界互补、dismissFor、markFired、insertSnoozed 可被 nextPending 查到。
- `SettingsDao`：JSON 往返覆盖、`all()` 解析全部并保留无法解析的原始字符串值。
- `TimerDao`：get null、upsert 合并、pauseAllRunning、pause 指定单元、settle 冻结、settle 无记录空操作、resetCompleted 保留 accumulated、getByTodo、listAll、空库返回空。

示例测试：

```rust
mod common;

use done_lib::db::dao::*;
use done_lib::domain::types::*;
use serde_json::json;

fn draft(title: &str) -> TodoDraft {
    TodoDraft {
        title: title.into(), notes: None, priority: 1, due_date: Some("2026-10-27".into()),
        time_of_day: Some("10:00".into()), repeat_type: RepeatType::None,
        repeat_interval: None, repeat_weekdays: None, monthly_mode: None,
        monthly_day: None, monthly_weekday: None, monthly_which: None,
        start_date: Some("2026-10-27".into()), completed_at: None, tags: None,
    }
}

#[test]
fn create_get_roundtrip_and_cascade_delete() {
    let (_dir, conn) = common::test_db();
    let t = create_todo(&conn, &draft("写报告"), 1_000).unwrap();
    assert_eq!(t.title, "写报告");
    assert_eq!(get_todo(&conn, t.id).unwrap().unwrap().time_of_day.as_deref(), Some("10:00"));
    set_occurrence_state(&conn, t.id, "2026-10-27", OccurrenceStatus::Done, Some(2_000)).unwrap();
    insert_pending_reminder(&conn, t.id, "2026-10-27", 3_000, 1_000).unwrap();
    delete_todo(&conn, t.id).unwrap();
    assert!(get_todo(&conn, t.id).unwrap().is_none());
    let occ: i64 = conn.query_row("SELECT COUNT(*) FROM occurrence_states", [], |r| r.get(0)).unwrap();
    let rem: i64 = conn.query_row("SELECT COUNT(*) FROM reminders", [], |r| r.get(0)).unwrap();
    assert_eq!((occ, rem), (0, 0));
}

#[test]
fn settings_json_roundtrip_and_all() {
    let (_dir, conn) = common::test_db();
    set_setting(&conn, "strip_geometry", &json!({"x":1,"y":2,"w":600,"expandedH":380})).unwrap();
    assert_eq!(get_setting(&conn, "strip_geometry").unwrap().unwrap()["w"], 600);
    assert_eq!(all_settings(&conn).unwrap()["strip_geometry"]["expandedH"], 380);
}
```

- [ ] **Step 4: 实现 DAO 并运行测试**

`db/models.rs` 负责行结构（可用 `#[derive(FromRow)]` 或手动 `row.get`）与 camelCase 转换；`db/dao.rs` 实现上述函数，`update_todo` 用传入的完整 `Todo` 覆盖可编辑列且保留 `created_at`；`SettingsDao::all` 对无法 `serde_json::from_str` 的 value 存为 `Value::String(raw)`。所有多语句写入使用 `conn.unchecked_transaction()?` 并在结束时 `commit()`。

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test dao`
Expected: 全部 PASS。

## 任务 5：TodoService（CRUD、展开、逐期状态、计时、历史）

**Files:**
- Create: `src-tauri/src/services/mod.rs`
- Create: `src-tauri/src/services/todo.rs`
- Create: `src-tauri/tests/todo_service.rs`
- Modify: `src-tauri/src/lib.rs`（`pub mod services;`）

**Interfaces:**
- Produces（全部接收 `&Connection`，时间戳由调用方传入以便测试）：
  - `services::todo::create(conn, draft: &TodoDraft, now: i64) -> AppResult<Todo>`
  - `services::todo::update(conn, id: i64, patch: &TodoPatch, now: i64) -> AppResult<Option<Todo>>`
  - `services::todo::delete(conn, id: i64) -> AppResult<()>`
  - `services::todo::list(conn, from: &str, to: &str, now: i64) -> AppResult<Vec<OccurrenceItem>>`
  - `services::todo::list_all(conn, status: ListStatus) -> AppResult<Vec<Todo>>`
  - `services::todo::complete(conn, todo_id: i64, date: Option<&str>, now: i64) -> AppResult<()>`
  - `services::todo::set_status(conn, todo_id: i64, date: &str, status: OccurrenceStatus, now: i64) -> AppResult<()>`
  - `services::todo::start_timer(conn, todo_id: i64, date: Option<&str>, now: i64) -> AppResult<()>`
  - `services::todo::pause_timer(conn, todo_id: i64, date: Option<&str>, now: i64) -> AppResult<()>`
  - `services::todo::preview(conn, draft: &TodoDraft, count: usize, todo_id: Option<i64>, now: i64) -> AppResult<Vec<String>>`
  - `services::todo::history(conn, todo_id: i64, limit: usize, now: i64) -> AppResult<OccurrenceHistory>`

- [ ] **Step 1: 写 TodoService 行为测试**

`src-tauri/tests/todo_service.rs` 使用 `common::test_db()`，覆盖 `tests/integration/todo-service.test.ts`、`timer-service.test.ts`、`history.test.ts`、`tags-dao.test.ts` 中服务层场景。测试常量时间：

```rust
mod common;

use done_lib::db::dao::ListStatus;
use done_lib::domain::types::*;
use done_lib::services::todo;
use serde_json::json;

const NOW: i64 = 1_793_062_800_000; // 2026-10-27 09:00 本地附近，仅用于相对断言时用 today_str 计算

fn daily_draft() -> TodoDraft {
    TodoDraft {
        title: "喝水".into(), notes: None, priority: 1,
        due_date: Some("2026-10-20".into()), time_of_day: Some("10:00".into()),
        repeat_type: RepeatType::Daily, repeat_interval: None, repeat_weekdays: None,
        monthly_mode: None, monthly_day: None, monthly_weekday: None, monthly_which: None,
        start_date: Some("2026-10-20".into()), completed_at: None, tags: None,
    }
}

#[test]
fn create_fills_start_date_and_update_reanchors_rules() {
    let (_dir, conn) = common::test_db();
    let mut d = daily_draft();
    d.due_date = Some("2026-10-25".into()); d.start_date = None;
    let t = todo::create(&conn, &d, NOW).unwrap();
    assert_eq!(t.start_date.as_deref(), Some("2026-10-25"));

    // 改期同步锚点：只传 dueDate 与旧 startDate
    let patch: TodoPatch = serde_json::from_value(json!({
        "dueDate": "2026-10-26", "startDate": "2026-10-25"
    })).unwrap();
    let t2 = todo::update(&conn, t.id, &patch, NOW + 1).unwrap().unwrap();
    assert_eq!(t2.start_date.as_deref(), Some("2026-10-26"));

    // 显式改动 startDate 时不被覆写
    let patch2: TodoPatch = serde_json::from_value(json!({
        "dueDate": "2026-10-27", "startDate": "2026-10-22"
    })).unwrap();
    let t3 = todo::update(&conn, t.id, &patch2, NOW + 2).unwrap().unwrap();
    assert_eq!(t3.start_date.as_deref(), Some("2026-10-22"));
}

#[test]
fn repeating_daily_expands_and_complete_only_marks_that_day() {
    let (_dir, conn) = common::test_db();
    let t = todo::create(&conn, &daily_draft(), NOW).unwrap();
    let items = todo::list(&conn, "2026-10-20", "2026-10-31", NOW).unwrap();
    assert_eq!(items.len(), 12);
    todo::complete(&conn, t.id, Some("2026-10-20"), NOW + 1000).unwrap();
    let items = todo::list(&conn, "2026-10-20", "2026-10-21", NOW + 1000).unwrap();
    assert_eq!(items[0].state, OccurrenceStatus::Done);
    assert_eq!(items[1].state, OccurrenceStatus::Active);
}

#[test]
fn update_patch_distinguishes_absent_and_null() {
    let (_dir, conn) = common::test_db();
    let t = todo::create(&conn, &daily_draft(), NOW).unwrap();
    let patch: TodoPatch = serde_json::from_value(json!({"completedAt": null})).unwrap();
    let updated = todo::update(&conn, t.id, &patch, NOW + 1).unwrap().unwrap();
    assert!(updated.notes.is_none());
    assert_eq!(updated.title, "喝水"); // 未提供字段保持原值
    let patch2: TodoPatch = serde_json::from_value(json!({"title": "多喝水"})).unwrap();
    let updated2 = todo::update(&conn, t.id, &patch2, NOW + 2).unwrap().unwrap();
    assert_eq!(updated2.title, "多喝水");
    assert_eq!(updated2.start_date, t.start_date);
}

#[test]
fn timer_single_running_constraint_and_settle_on_complete() {
    let (_dir, conn) = common::test_db();
    let today = done_lib::domain::recurrence::today_str(NOW);
    let once = |title: &str| TodoDraft {
        title: title.into(), notes: None, priority: 1, due_date: Some(today.clone()),
        time_of_day: None, repeat_type: RepeatType::None, repeat_interval: None,
        repeat_weekdays: None, monthly_mode: None, monthly_day: None,
        monthly_weekday: None, monthly_which: None, start_date: Some(today.clone()),
        completed_at: None, tags: None,
    };
    let a = todo::create(&conn, &once("A"), NOW).unwrap();
    let b = todo::create(&conn, &once("B"), NOW).unwrap();

    todo::start_timer(&conn, a.id, None, NOW + 1_000).unwrap();
    todo::start_timer(&conn, b.id, None, NOW + 5_000).unwrap();
    let items = todo::list(&conn, &today, &today, NOW + 5_000).unwrap();
    let ta = items.iter().find(|i| i.todo_id == a.id).unwrap().timer.as_ref().unwrap();
    let tb = items.iter().find(|i| i.todo_id == b.id).unwrap().timer.as_ref().unwrap();
    assert!(ta.running_since.is_none());
    assert_eq!(ta.accumulated_ms, 4_000);
    assert_eq!(tb.running_since, Some(NOW + 5_000));

    todo::complete(&conn, b.id, None, NOW + 8_000).unwrap();
    let items = todo::list(&conn, &today, &today, NOW + 8_000).unwrap();
    let tb = items.iter().find(|i| i.todo_id == b.id).unwrap().timer.as_ref().unwrap();
    assert_eq!(tb.total_ms, Some(3_000));
    assert!(tb.running_since.is_none());
}
```

额外测试（逐条按原 Vitest 断言移植）：

- 展开/逾期：一次性过去日期 `overdue=true`；今天 `timeOfDay` 已过 `overdue=true`、未到 `false`；`list` 按日期升序、同日按 `todoId` 稳定排序；重复区间展开。
- 状态：`complete` 一次性写 `completed_at`；重复写指定日 `done`；`setStatus skipped` 保留条目、`active` 恢复删行；一次性 `done→完成`、`active→取消完成`、`skipped` 忽略；取消完成后保留累计计时并清 `totalMs`、`runningSince`。
- 计时：一次性 start→pause→start 累计；开始 B 自动暂停 A（单任务约束）；complete 冻结 `totalMs`；重复任务按发生日独立计时；`list` 与 `list_all` 关联 timer（一次性有、重复 `null`）。
- 预览：从今天起 5 个发生日；编辑态传 `todoId` 排除已 done/skipped；一次性今天及未来返回该项、过去返回空。
- 历史：起点到今天汇总 done/skipped/total/rate 与倒序 items；`limit` 只截断列表、不影响汇总；一次性返回空汇总。
- 删除：`delete` 后条目从 `list` 消失。
- 标签：create 归一化标签；update 可替换标签；更新其他字段时标签保持不变（由 `TodoPatch` 未提供 tags 体现）。

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test todo_service`
Expected: 编译失败（`services::todo` 不存在）。

- [ ] **Step 3: 实现 TodoService**

逐函数对照 `src/main/services/todo-service.ts` 移植：

- `create`：若 `draft.start_date` 为空则设为 `draft.due_date`，调用 `dao::create_todo`。
- `update`：先读当前 Todo；不存在返回 `None`；用 `patch.apply_to(&cur)` 合并；若 patch 的 `dueDate` 存在且（`startDate` 未提供或提供值等于当前 `startDate`），重算 `start_date = due_date`（与现有“终审严重-1”逻辑一致）；写入 `dao::update_todo`。
- `complete`：读任务；`timer_key = 一次性 ? "" : date.unwrap_or("")`；`settle_timer(todo_id, key, now)`；一次性 `set_todo_completed(now)`，否则有 date 时 `set_occurrence_state(done, completed_at = Some(now))`。跨表写入使用 `conn.unchecked_transaction()`。
- `set_status`：完全按现有一次性/重复分支；重复 `active` 时 `reset_completed_timer + delete_occurrence_state`，`done` settle + setState(Some(now))，`skipped` setState(None)。
- `list`：遍历全部 todo；忽略无锚点；一次性在区间内生成一条（state = completedAt ? done : active）；重复用 `occurrences_in_range` 展开并叠加 occurrence states；计时 map 叠加 `timer`；`overdue` 判定与现有 `item()` 一致；按 `(date, todo_id)` 排序。
- `list_all`：DAO 列表上叠加一次性计时状态，重复任务 `timer: None`。
- `start_timer`/`pause_timer`：先 `get_todo`，不存在直接返回 Ok；计时键同上；`start_timer` 先 `pause_all_running_timers(now)` 再 upsert `{ running_since: Some(now), total_ms: None }`；`pause_timer` 调 `pause_timer`。
- `preview`：完全对照 `TodoService.preview`（一次性过去返回空；重复先判断今天命中，再用 `next_occurrences` 补足 `count`，编辑态排除已有 done/skipped）。
- `history`：对照 `occurrenceHistory`（一次性/无锚点/锚点晚于今天返回空；`rate = round(done/total*100)` 使用整数 `(done * 100 + total/2) / total` 匹配 JS `Math.round` 对非负数的行为；items 倒序截断 `max(1, limit)`）。

`services/mod.rs` 先 `pub mod todo;`（任务 6/7/8 追加）。

- [ ] **Step 4: 运行测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test todo_service`
Expected: 全部 PASS。

---

## 任务 6：统计与导出快照

**Files:**
- Create: `src-tauri/src/services/stats.rs`
- Create: `src-tauri/src/services/exporter.rs`
- Create: `src-tauri/tests/stats_export.rs`
- Modify: `src-tauri/src/domain/types.rs`（若有未定义的 `StatsSummary` / `ExportPayload` 等补齐）
- Modify: `src-tauri/src/services/mod.rs`

**Interfaces:**
- Produces:
  - `services::stats::summary(conn: &Connection, now: i64) -> AppResult<StatsSummary>`
  - `services::exporter::build(conn: &Connection, app_version: &str, now: i64) -> AppResult<ExportPayload>`
  - `ExportPayload` JSON 字段：`format: "done-export"`、`version: 1`、`schemaVersion: 4`、`exportedAt`、`appVersion`、`data: { todos, occurrenceStates, timers, settings }`。

- [ ] **Step 1: 写统计/导出测试**

`src-tauri/tests/stats_export.rs`：

```rust
mod common;

use done_lib::services::{exporter, stats, todo};
use done_lib::domain::types::*;
use serde_json::json;

#[test]
fn empty_db_stats_are_zero_and_export_is_empty() {
    let (_dir, conn) = common::test_db();
    let s = stats::summary(&conn, 1_793_062_800_000).unwrap();
    assert_eq!(s.today_done, 0);
    assert_eq!(s.week_done, 0);
    assert_eq!(s.total_focus_ms, 0);
    assert_eq!(s.overdue_active, 0);
    assert_eq!(s.daily.len(), 14);
    assert!(s.daily.iter().all(|d| d.done == 0));

    let payload = exporter::build(&conn, "0.1.0", 1234).unwrap();
    let v = serde_json::to_value(&payload).unwrap();
    assert_eq!(v["format"], "done-export");
    assert_eq!(v["version"], 1);
    assert_eq!(v["schemaVersion"], 4);
    assert_eq!(v["exportedAt"], 1234);
    assert_eq!(v["appVersion"], "0.1.0");
    assert_eq!(v["data"]["todos"], json!([]));
    assert_eq!(v["data"]["occurrenceStates"], json!([]));
    assert_eq!(v["data"]["timers"], json!([]));
    assert_eq!(v["data"]["settings"], json!({}));
    assert!(v["data"].get("reminders").is_none());
}
```

另写一个非空场景测试，固定 `now` 并构造当天完成的一次性任务、重复任务 done、计时器、逾期任务，断言 `todayDone/weekDone/totalFocusMs/overdueActive/daily` 与导出内容（对照 `tests/integration/stats.test.ts` 与 `exporter.test.ts` 的断言）。测试需使用 `domain::recurrence::today_str(now)` 推导今天日期，不要写死依赖本地时区的北京时间。

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test stats_export`
Expected: 编译失败。

- [ ] **Step 3: 实现 stats 与 exporter**

`stats.rs` 逐行对照 `src/main/services/stats.ts`：
- 汇总一次性 `completed_at != null` 的本地日期计数与所有 `occurrence_states.status == done` 的日期计数。
- 生成今天往前 13 天到今天的 14 条 `daily`（日期升序）。
- 本周从周一起算：`weekday_of(today)` 0=周日；`monday_offset = (dow + 6) % 7`；累加今天往前 `0..=monday_offset` 天的计数。
- `total_focus_ms` 为所有 timer 行 `total_ms.unwrap_or(0)` 之和。
- 逾期去重数：`todo::list(conn, "2020-01-01", &today, now)` 中 `state == Active && overdue` 的 `todo_id` 去重计数。

`exporter.rs`：调用 DAO 读取全部 todos（含 timer 字段为 null/值，沿用 `list_todos(All)` 输出）、occurrence states、timers、settings 映射，组装 `ExportPayload`；`SCHEMA_VERSION` 来自 `db::schema`。`get_setting` 的 settings 使用 `all_settings`。

- [ ] **Step 4: 运行测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test stats_export`
Expected: 全部 PASS。

---

## 任务 7：AI 提供方、严格校验、Keychain 与配置装配

**Files:**
- Create: `src-tauri/src/services/ai_providers.rs`
- Create: `src-tauri/src/services/ai_parser.rs`
- Create: `src-tauri/src/services/ai_key_store.rs`
- Create: `src-tauri/src/services/ai_settings.rs`
- Create: `src-tauri/src/platform/mod.rs`
- Create: `src-tauri/src/platform/macos/mod.rs`
- Create: `src-tauri/src/platform/macos/keychain.rs`
- Create: `src-tauri/tests/ai.rs`
- Modify: `src-tauri/src/domain/types.rs`（增加 `ParsedTask` 与 `ParsedRepeat` / 复用 `RecurrenceSpec`）
- Modify: `src-tauri/src/services/mod.rs`（`pub mod ai_providers; pub mod ai_parser; pub mod ai_key_store; pub mod ai_settings;`）
- Modify: `src-tauri/src/lib.rs`（`pub mod platform;`）

**Interfaces:**
- Produces:
  - `ai_providers`: `pub struct AiProviderPreset { pub id: &'static str, pub label: &'static str, pub base_url: &'static str, pub default_model: &'static str }`；`pub const AI_PROVIDERS: &[AiProviderPreset]`（deepseek/qwen/glm/kimi/custom，值与 `src/shared/ai-providers.ts` 完全一致）；`resolve_endpoint(&str) -> String`；`system_prompt(today: &str) -> String`；`build_chat_body(input: &str, today: &str, model: &str) -> String`（保持 JSON 字段与现有顺序/内容，仅比较解析后 JSON 结构一致即可）。
  - `ai_key_store`: `pub trait KeyStore: Send + Sync { fn save(&self, key: &str) -> AppResult<()>; fn load(&self) -> AppResult<Option<String>>; fn delete(&self) -> AppResult<()>; }`；`pub fn set_ai_key(keys: &dyn KeyStore, key: &str) -> AppResult<()>`（trim 空 → `delete`）；`pub fn ai_key_hint(keys: &dyn KeyStore) -> AppResult<Option<String>>`（`…` + 末 4 字符）；`platform::macos::keychain::MacKeyStore`（service `com.done.todo`, account `ai_api_key`，错误映射 `AI_NO_KEYRING`，带 `pub fn new() -> Self`）。
  - `ai_settings`: `pub struct AiConfig { pub base_url: String, pub model: String, pub api_key: String }`；`load_ai_config(conn: &Connection, keys: &dyn KeyStore) -> AppResult<AiConfig>`。
  - `ai_parser`: `validate_parsed(raw: &Value, today: &str) -> Option<ParsedTask>`；`#[async_trait] pub trait AiTransport: Send + Sync { async fn post(&self, url: &str, body: String, api_key: &str, minimal: bool) -> AppResult<ExchangeResponse>; }`；`pub struct ExchangeResponse { pub status: u16, pub ok: bool, pub content: Option<String> }`；`pub struct AiParser`；`AiParser::new(transport: Arc<dyn AiTransport>) -> Self`；`AiParser::with_clock_and_timeout(transport, clock: Arc<dyn Fn() -> i64 + Send + Sync>, timeout_ms: u64) -> Self`；`async fn parse(&self, input, today, cfg: &AiConfig) -> AppResult<ParsedTask>`；`async fn test_connection(&self, cfg: &AiConfig) -> AppResult<()>`；`pub struct ReqwestTransport;` 带 `pub fn new() -> Self` 并实现 `AiTransport`（`impl Default for ReqwestTransport`）。
  - `ParsedTask` 序列化：`title`、`dueDate`、`timeOfDay`、`priority`、`tags`、`repeat`、`source`（`"ai"`），可选 `startDate` 不序列化当为 None（`#[serde(skip_serializing_if = "Option::is_none")]`）。

- [ ] **Step 1: 写 AI/Keychain 测试**

`src-tauri/tests/ai.rs` 包含 fake KeyStore 与 fake Transport（捕获请求、可配置延迟与响应）：

```rust
use async_trait::async_trait;
use done_lib::domain::types::ParsedTask;
use done_lib::error::{ApiError, AppResult};
use done_lib::services::ai_key_store::{ai_key_hint, set_ai_key, KeyStore};
use done_lib::services::ai_parser::{validate_parsed, AiParser, AiTransport, ExchangeResponse};
use done_lib::services::ai_providers::{build_chat_body, resolve_endpoint};
use serde_json::json;
use std::sync::{Arc, Mutex};

struct MemKeyStore { inner: Mutex<Option<String>>, unavailable: bool }
impl KeyStore for MemKeyStore {
    fn save(&self, key: &str) -> AppResult<()> {
        if self.unavailable { return Err(ApiError::new("AI_NO_KEYRING", "系统安全存储不可用，无法保存 API Key")); }
        *self.inner.lock().unwrap() = Some(key.into()); Ok(())
    }
    fn load(&self) -> AppResult<Option<String>> {
        if self.unavailable { return Err(ApiError::new("AI_NO_KEYRING", "系统安全存储不可用，无法读取 API Key")); }
        Ok(self.inner.lock().unwrap().clone())
    }
    fn delete(&self) -> AppResult<()> { *self.inner.lock().unwrap() = None; Ok(()) }
}

struct FakeTransport { responses: Mutex<Vec<ExchangeResponse>>, calls: Mutex<Vec<(String, String, bool)>> }
#[async_trait]
impl AiTransport for FakeTransport {
    async fn post(&self, url: &str, body: String, _key: &str, minimal: bool) -> AppResult<ExchangeResponse> {
        self.calls.lock().unwrap().push((url.into(), body, minimal));
        Ok(self.responses.lock().unwrap().remove(0))
    }
}

fn ok_content() -> String {
    json!({"title":"开周会","dueDate":"2026-11-18","timeOfDay":"15:00","priority":1,"tags":["工作"],
      "repeat":{"repeatType":"weekly","repeatInterval":null,"repeatWeekdays":[3,5],"monthlyMode":null,
      "monthlyDay":null,"monthlyWeekday":null,"monthlyWhich":null}}).to_string()
}

#[test]
fn validate_rejects_bad_date_and_cleans_fields() {
    assert!(validate_parsed(&json!({"title": ""}), "2026-11-14").is_none());
    assert!(validate_parsed(&json!({"title":"x","dueDate":"2026/11/20"}), "2026-11-14").is_none());
    let p = validate_parsed(&json!({"title":" x ","priority":9,"tags":["#工作","#工作",""],"repeat":{"repeatType":"weekly","repeatWeekdays":[9,3]}}), "2026-11-14").unwrap();
    assert_eq!(p.title, "x");
    assert_eq!(p.priority, 1);
    assert_eq!(p.tags, vec!["工作"]);
    assert_eq!(p.repeat.repeat_weekdays, Some(vec![3]));
}

#[tokio::test]
async fn parser_returns_task_and_uses_cache_lru() {
    let responses = (0..25).map(|_| ExchangeResponse { status: 200, ok: true, content: Some(ok_content()) }).collect();
    let transport = Arc::new(FakeTransport { responses: Mutex::new(responses), calls: Mutex::new(vec![]) });
    let parser = AiParser::new(transport.clone());
    let cfg = done_lib::services::ai_settings::AiConfig {
        base_url: "https://api.test/v1".into(), model: "m".into(), api_key: "sk-test".into() };
    let p = parser.parse("每周三五", "2026-11-14", &cfg).await.unwrap();
    assert_eq!(p.title, "开周会");
    assert_eq!(transport.calls.lock().unwrap()[0].0, "https://api.test/v1/chat/completions");
    parser.parse("每周三五", "2026-11-14", &cfg).await.unwrap();
    assert_eq!(transport.calls.lock().unwrap().len(), 1);
}

#[test]
fn key_hint_never_returns_full_key_and_empty_clears() {
    let store = MemKeyStore { inner: Mutex::new(None), unavailable: false };
    set_ai_key(&store, " sk-12345678 ").unwrap();
    assert_eq!(ai_key_hint(&store).unwrap().as_deref(), Some("…5678"));
    set_ai_key(&store, "   ").unwrap();
    assert_eq!(ai_key_hint(&store).unwrap(), None);
    let broken = MemKeyStore { inner: Mutex::new(None), unavailable: true };
    assert_eq!(set_ai_key(&broken, "x").unwrap_err().code, "AI_NO_KEYRING");
}
```

其余测试覆盖：`ai_providers` 预设表、`resolve_endpoint`、`build_chat_body` 结构；`load_ai_config` 的 disabled / 未配置 / 空 key / happy path（使用 `common::test_db()` 写 `ai_enabled`、`ai_provider`、`ai_model`、`ai_base_url`）；`validate_parsed` 的 timeOfDay 非法降级 null、weekly 无有效 weekdays 降级 none、custom 间隔 clamp 2、monthly 字段规则；parser 的 401/403 → `AI_AUTH`、500 → `AI_HTTP`（含状态码文案）、非法 JSON/结构 → `AI_BAD_OUTPUT`、transport 返回自定义错误原样传递；超时（`with_clock_and_timeout` 用 20ms 超时 + fake transport `tokio::time::sleep(100ms)`）→ `AI_TIMEOUT`；缓存 LRU（20 条容量，命中第 0 条后再插入新条目，第 0 条仍命中）、TTL（可注入 clock，推进 60_001ms 后重新请求）、仅缓存成功结果；`test_connection` 成功（minimal=true）与 401。

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai`
Expected: 编译失败。

- [ ] **Step 3: 实现 AI 模块与 Keychain**

- `ai_providers.rs`：从 `src/shared/ai-providers.ts` 原样复制四家预设与 custom 的 id/label/baseUrl/defaultModel；`system_prompt` 复制完整中文提示词（包含 today 插值、三条示例与末尾注意事项）；`build_chat_body` 用 `serde_json::json!` 序列化（字段 model/messages/temperature/max_tokens/response_format）；`resolve_endpoint` 去除尾 `/` 后追加 `/chat/completions`。
- `validate_parsed`：逐条件对照 `src/main/services/ai-parser.ts`：
  - 非对象或 null → None；title trim 后为空 → None。
  - `dueDate` 存在且非 null 但不是匹配 `^\d{4}-\d{2}-\d{2}$` 的字符串 → None；合法则保留，否则 None。
  - `timeOfDay` 匹配 `^([01]\d|2[0-3]):[0-5]\d$` 则保留，否则 None（降级）。
  - `priority` 仅整数值 0 或 2，其他为 1。
  - tags 仅字符串、trim、去前导 `#+`、去空、按首次出现去重。
  - repeat 对象（非对象按空对象）：`repeatType` 只接受五枚举否则 none；`repeatWeekdays` 仅整数值 0..=6，去重升序；weekly 且无有效 weekday → none；`repeatInterval` 仅 custom 时 `max(2, 整数 or 2)`，其他 null；`repeatWeekdays` 仅 weekly 时保留，否则 null；`monthlyMode` 只接受 by_date/by_weekday；`monthlyDay` 仅 monthly 且为整数；`monthlyWeekday`、`monthlyWhich` 整数（或 null）。
  - 返回 `ParsedTask { title, due_date, time_of_day, priority, tags, start_date: None, repeat, source: "ai" }`。
- `AiParser`：
  - 缓存 `Mutex<Vec<CacheEntry>>`，每项 `key: String, at: i64, task: ParsedTask`；键：`format!("{}\0{}\0{}\0{}", cfg.model, cfg.base_url, input, today)`；命中（`now - at < 60_000`）则删除并从尾部插入（LRU）；过期则移除。
  - `parse`：缓存命中直接返回；否则 `tokio::time::timeout(Duration::from_millis(self.timeout_ms), self.transport.post(resolve_endpoint(&cfg.base_url), build_chat_body(input, today, &cfg.model), &cfg.api_key, false))`；`Err(_)` → `AI_TIMEOUT / 模型服务响应超时`；transport 返回 Err 若 code 已存在（例如 `AI_BAD_OUTPUT`）直接返回，否则 map 到 `AI_NETWORK / 无法连接模型服务`；响应 401/403 → `AI_AUTH / API Key 无效或无权限`；非 ok → `AI_HTTP / 模型服务返回 HTTP {status}`；`content` 解析 JSON 失败或 `validate_parsed` 返回 None → `AI_BAD_OUTPUT / 模型返回内容不符合约定结构`（若响应正文 JSON 本身不可解析则 `模型返回格式无法解析` 同样 `AI_BAD_OUTPUT`，与现有测试只断言 code 兼容）；成功写入缓存，超过 20 条时移除最久未用（数组首项）；返回 task。
  - `test_connection`：使用 `minimal = true`，请求体 `{"model":cfg.model,"messages":[{"role":"user","content":"ping"}],"max_tokens":8,"response_format":{"type":"json_object"}}`，超时与状态码分类同上；成功返回 Ok。
  - `ReqwestTransport::post`：用 `reqwest::Client::new()` POST url，headers `content-type: application/json`、`authorization: Bearer {api_key}`，body 为传入字符串；若 `minimal` 或 `!status.is_success()` 返回 `content: None`；否则读取 `text` 并解析 `choices[0].message.content`（类型不符合视作 `AI_BAD_OUTPUT / 模型返回格式无法解析`）；网络/发送错误返回 `AI_NETWORK`。日志不得打印 body/api_key。
- `ai_key_store.rs`：`MacKeyStore` 在 `platform/macos/keychain.rs` 或 `ai_key_store.rs` 内实现（使用 `keyring::Entry::new("com.done.todo", "ai_api_key")`）。`save` 遇 `NoEntry` 先创建/设置；其他 keyring 错误映射 `AI_NO_KEYRING`（保存文案与读取文案按规格）。`delete` 遇 `NoEntry` 视为成功。`ai_key_hint` 读取 key，为空或 None → Ok(None)，否则 `format!("…{}", key.chars().rev().take(4).collect::<String>().chars().rev().collect::<String>())`（或等价实现取末 4 字符）。`set_ai_key` 对输入 trim，空则 `delete()`，否则 `save(trimmed)`。
- `ai_settings.rs`：按 `src/main/services/ai-settings.ts` 使用 `db::dao::get_setting`：
  - `ai_enabled` 读 bool，非 true → `AI_DISABLED / 智能快添未启用`。
  - `ai_provider` 读 string，找不到预置则回落 `AI_PROVIDERS[0]`；custom 用 `ai_base_url`，否则预置 base_url；`ai_model` 空/缺失则预置 default_model。
  - base_url/model 为空或 Keychain 无 key/空 key → `AI_NOT_CONFIGURED / 请先在设置中完成模型配置`；最后返回 `AiConfig`。

- [ ] **Step 4: 运行测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai`
Expected: 全部 PASS。

---

## 任务 8：调度器核心与运行时

**Files:**
- Create: `src-tauri/src/services/scheduler.rs`
- Create: `src-tauri/tests/scheduler.rs`
- Modify: `src-tauri/src/services/mod.rs`

**Interfaces:**
- Produces:
  - `#[derive(Debug, Clone, serde::Serialize)] #[serde(rename_all = "camelCase")] pub struct NotifyItem { pub todo_id: i64, pub occurrence_date: String, pub title: String, pub time_of_day: Option<String>, pub overdue: bool }`（JSON 字段为 `todoId`/`occurrenceDate`/`timeOfDay`）
  - `pub trait Notifier: Send + Sync { fn notify(&self, items: &[NotifyItem], with_sound: bool); }`
  - `pub struct SchedulerCore`：
    - `new(conn: Arc<Mutex<Connection>>, notifier: Arc<dyn Notifier>) -> Self`
    - `sync_all(&self, now: i64)`、`sync_for(&self, todo: &Todo, now: i64)`、`snooze(&self, todo_id, date: &str, minutes: i64, now: i64)`、`pause(&self, ms: i64, now: i64)`、`start(&self, now: i64)`、`tick(&self, now: i64)`、`next_fire_delay_ms(&self, now: i64) -> Option<u64>`
  - `pub struct SchedulerHandle`（`Clone`）：`spawn(conn, notifier, clock: Arc<dyn Fn() -> i64 + Send + Sync>, on_periodic: Option<Arc<dyn Fn() + Send + Sync>>) -> Self`；方法 `sync_all(&self)`、`sync_for(&self, todo: &Todo)`、`snooze(&self, todo_id, date: &str, minutes: i64)`、`pause(&self, ms: i64)`、`start(&self)`、`wake(&self)`、`stop(&self)`。

- [ ] **Step 1: 写调度器测试**

`src-tauri/tests/scheduler.rs`：用 `common::test_db()` + 固定本地时间（用 `date_to_local_ms("2026-10-27", "09:00")` 计算 `now`），`FakeNotifier` 记录每次调用 `(items, sound)`，覆盖 `tests/unit/scheduler.test.ts` 全部场景：

```rust
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use done_lib::domain::recurrence::date_to_local_ms;
use done_lib::domain::types::*;
use done_lib::services::scheduler::{Notifier, NotifyItem, SchedulerCore};
use done_lib::services::todo;

struct FakeNotifier { calls: Mutex<Vec<(Vec<NotifyItem>, bool)>> }
impl Notifier for FakeNotifier {
    fn notify(&self, items: &[NotifyItem], sound: bool) {
        self.calls.lock().unwrap().push((items.to_vec(), sound));
    }
}

fn at(date: &str, hhmm: &str) -> i64 { date_to_local_ms(date, hhmm) }

#[test]
fn sync_all_enqueues_today_future_and_skips_completed_or_no_time() {
    let (_dir, conn) = common::test_db();
    let mut d = todo_draft("喝水", "2026-10-27", Some("10:00"));
    d.repeat_type = RepeatType::Daily; d.start_date = Some("2026-10-27".into());
    todo::create(&conn, &d, at("2026-10-27", "09:00")).unwrap();
    let mut no_time = todo_draft("无时刻", "2026-10-27", None);
    no_time.time_of_day = None;
    todo::create(&conn, &no_time, at("2026-10-27", "09:00")).unwrap();
    let conn = Arc::new(Mutex::new(conn));
    let fake = Arc::new(FakeNotifier { calls: Mutex::new(vec![]) });
    let core = SchedulerCore::new(conn.clone(), fake.clone());
    core.sync_all(at("2026-10-27", "09:00"));
    core.start(at("2026-10-27", "09:00"));
    // 只排了一个未来 pending，tick 不会通知
    assert!(fake.calls.lock().unwrap().is_empty());
    assert_eq!(core.next_fire_delay_ms(at("2026-10-27", "09:00")), Some(3_600_000));
}

#[test]
fn tick_delivers_marks_fired_and_rolls_to_next_day() {
    let (_dir, conn) = common::test_db();
    let mut d = todo_draft("喝水", "2026-10-27", Some("10:00"));
    d.repeat_type = RepeatType::Daily; d.start_date = Some("2026-10-27".into());
    let t = todo::create(&conn, &d, at("2026-10-27", "09:00")).unwrap();
    let conn = Arc::new(Mutex::new(conn));
    let fake = Arc::new(FakeNotifier { calls: Mutex::new(vec![]) });
    let core = SchedulerCore::new(conn.clone(), fake.clone());
    core.sync_all(at("2026-10-27", "09:00"));
    core.tick(at("2026-10-27", "10:00"));
    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0[0].todo_id, t.id);
    assert!(!calls[0].0[0].overdue);
    drop(calls);
    let next = done_lib::db::dao::next_pending_reminder(&conn.lock().unwrap(), at("2026-10-27", "10:00")).unwrap().unwrap();
    assert_eq!(next.fire_at, at("2026-10-28", "10:00"));
}

fn todo_draft(title: &str, date: &str, time: Option<&str>) -> TodoDraft {
    TodoDraft {
        title: title.into(), notes: None, priority: 1, due_date: Some(date.into()),
        time_of_day: time.map(Into::into), repeat_type: RepeatType::None,
        repeat_interval: None, repeat_weekdays: None, monthly_mode: None,
        monthly_day: None, monthly_weekday: None, monthly_which: None,
        start_date: Some(date.into()), completed_at: None, tags: None,
    }
}
```

其余移植场景：`arm` 只排最近一项；完成/跳过今天后下一期（创建后手动 `set_occurrence_state(done/skipped)` 再 `sync_all`）；远期延迟钳制 `<= 2_147_000_000`；`start` 补发过期并标 `overdue=true`；多条过期合并为一次 `notify` 调用；`pause` 期间 `tick` 静默消费（`fired` 但不 notify）且之后不补发；`sync_for` 编辑时刻 dismiss 旧 pending 重排；`snooze` 在 `now + minutes*60_000` 触发；一次性任务过点后不重排；`notify_sound=false` 传给 notifier 的 `with_sound=false`（默认 true）。

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test scheduler`
Expected: 编译失败。

- [ ] **Step 3: 实现 SchedulerCore 与运行时**

逐条对照 `src/main/services/scheduler.ts`：

- `enqueue_for(conn, todo, now)`（私有辅助，可 `pub(crate)`）：
  - `time_of_day` 为 None 或 `todo.completed_at` 为 Some → 返回。
  - `today = today_str(now)`；`anchor = todo.start_date.as_deref().or(todo.due_date.as_deref())`；无锚点返回。
  - 一次性：锚点日期数值 `< today` 不排，否则 `fire_date = anchor`。
  - 重复：`exclude = non_active_dates(conn, todo.id)`（遍历 `occurrence_states` 中非 active 的日期，即 done/skipped）；判断今天是否发生且今天时刻对应的 `date_to_local_ms(today, time) > now`：先算 `occurs_today = date_to_num(anchor) <= date_to_num(&today) && next_occurrences(spec, anchor, &add_days(&today, -1), 1, &empty)[0] == today`；若是且时刻未过 → `today`，否则 `next_occurrences(spec, anchor, &today, 1, &exclude)[0]`。
  - `fire_at = date_to_local_ms(fire_date, time)`；若 `fire_at <= now` 返回；`insert_pending_reminder(conn, todo.id, fire_date, fire_at, now)`。
- `deliver_expired_and_roll(conn, now, paused_until, notifier) -> usize`：
  - `list_expired_reminders(conn, now)`；空则返回 0。
  - `unchecked_transaction`：`mark_reminders_fired(ids)`；从 `list_active_todos` 映射 id→Todo（注意标题/时刻读取）；构建 `items`（title 缺省 `"任务"`，`overdue = occurrence_date < today || date_to_local_ms(occurrence_date, time_of_day.unwrap_or("00:00")) < now`）；计算 `with_sound = get_setting("notify_sound").as_bool().unwrap_or(true)`；对 expired 中出现的每个 todo_id 调用 `enqueue_for` 滚动下一期；commit。
  - 释放锁后，仅当 `now >= paused_until && !items.is_empty()` 时 `notifier.notify(&items, with_sound)`；暂停时仍消费并滚动，但不通知。
- `tick`/`start` 调用上述流程一次；`sync_all` 遍历 active todos `enqueue_for`；`sync_for` 先 `dismiss_reminders_for(todo.id)` 再 `enqueue_for`；`snooze` 调用 `insert_snoozed_reminder(conn, todo_id, date, now + minutes*60_000, now)`；`pause(ms, now)` 设置 `paused_until = now + ms`（`AtomicI64`）。
- `next_fire_delay_ms(now)`：`next_pending_reminder(conn, now)`，`Some(fire_at)` 时返回 `Some((fire_at - now).max(1000).min(2_147_000_000) as u64)`；无则 None。
- `SchedulerHandle`：`spawn` 创建 `Arc<SchedulerCore>`、`Arc<Notify>`、`stop` 标志；后台 `tokio::spawn` 循环：
  ```rust
  loop {
      tokio::select! {
          _ = wake.notified() => {}
          _ = tokio::time::sleep(Duration::from_millis(wait_ms)) => {}
      }
      if stopped.load(Ordering::SeqCst) { break; }
      core.tick(clock());
      if let Some(cb) = &on_periodic { cb(); }
      wait_ms = core.next_fire_delay_ms(clock()).unwrap_or(60_000).min(60_000);
  }
  ```
  初始 `wait_ms = 60_000`；handle 的方法先调用 core 对应方法再 `wake.notify_one()`；`stop()` 设置 stopped 并 notify。命令/系统事件后续用 `wake()` 触发立即重算。

- [ ] **Step 4: 运行测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test scheduler`
Expected: 全部 PASS。

## 任务 9：全局热键、LaunchAgent 自启动与单实例适配

**Files:**
- Create: `src-tauri/src/platform/macos/hotkeys.rs`
- Create: `src-tauri/src/platform/macos/autostart.rs`
- Create: `src-tauri/src/singleton.rs`
- Create: `src-tauri/tests/adapters.rs`
- Create: `src-tauri/tests/singleton.rs`
- Modify: `src-tauri/src/platform/macos/mod.rs`
- Modify: `src-tauri/src/lib.rs`（`pub mod singleton;`）

**Interfaces:**
- Produces:
  - `hotkeys`:
    - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub enum HotkeySlot { QuickAdd, ShowMain, ToggleStrip }`；`setting_key()` 返回 `quickadd_shortcut` / `show_main_shortcut` / `toggle_strip_shortcut`；`default_accelerator()` 返回 `Alt+Cmd+A` / `Alt+Cmd+W` / `Alt+Cmd+S`。
    - `pub fn normalize_electron_accelerator(acc: &str) -> Option<String>`：将 Electron 风格字符串（`Alt+Cmd+A`、`Ctrl+Shift+1`、`Super+Space` 等）转为 Tauri/global-hotkey 风格（`Alt+Super+KeyA`、`Ctrl+Shift+Digit1`、`Super+Space`）。非法返回 None。
    - `pub trait ShortcutRegistrar: Send + Sync { fn register(&self, acc: &str, slot: HotkeySlot, callback: Arc<dyn Fn() + Send + Sync>) -> Result<(), String>; fn unregister(&self, acc: &str); }`
    - `pub struct Hotkeys`：`new(registrar: Arc<dyn ShortcutRegistrar>) -> Self`；`set(&self, slot, acc: &str, callback: Arc<dyn Fn() + Send + Sync>) -> AppResult<()>`（失败返回 `HOTKEY_CONFLICT` 原文，保留旧注册）；`register_startup(&self, slot, desired: &str, default: &str, callback) -> Result<Option<String>, String>`（`Ok(None)` 用 desired，`Ok(Some(default))` 回落默认，`Err` 两者均失败）；`current(&self, slot) -> Option<String>`；`unregister_all(&self)`。
    - `pub struct TauriShortcutRegistrar { app: AppHandle }`，带 `pub fn new(app: AppHandle) -> Self`，实现 `ShortcutRegistrar`（用 `tauri_plugin_global_shortcut::GlobalShortcutExt` 的 `on_shortcut` / `unregister`；内部先把 Electron 字符串经 `normalize_electron_accelerator` 转换）。
  - `autostart`:
    - `pub const AUTOSTART_LABEL: &str = "com.done.todo";`
    - `pub fn default_plist_path() -> AppResult<PathBuf>`（`$HOME/Library/LaunchAgents/com.done.todo.plist`）
    - `pub fn plist_xml(app_binary: &Path) -> String`
    - `pub fn enable_plist(path: &Path, app_binary: &Path) -> AppResult<()>`
    - `pub fn disable_plist(path: &Path) -> AppResult<()>`
    - `pub fn is_enabled_plist(path: &Path, app_binary: &Path) -> bool`
  - `singleton`:
    - `pub enum InstanceRole { Primary(InstanceGuard), Secondary }`
    - `pub fn acquire(data_dir: &Path) -> AppResult<InstanceRole>`
    - `InstanceGuard::set_show_handler(&self, cb: Arc<dyn Fn() + Send + Sync>)`（可多次替换）；`Drop` 清理 socket 与锁。

- [ ] **Step 1: 写热键/自启动/单实例测试**

`src-tauri/tests/adapters.rs`：

```rust
use done_lib::platform::macos::autostart::*;
use done_lib::platform::macos::hotkeys::*;
use std::sync::{Arc, Mutex};

#[test]
fn electron_accelerator_normalization() {
    assert_eq!(normalize_electron_accelerator("Alt+Cmd+A").as_deref(), Some("Alt+Super+KeyA"));
    assert_eq!(normalize_electron_accelerator("Ctrl+Shift+1").as_deref(), Some("Ctrl+Shift+Digit1"));
    assert_eq!(normalize_electron_accelerator("Super+Space").as_deref(), Some("Super+Space"));
    assert_eq!(normalize_electron_accelerator("Alt+Cmd+F5").as_deref(), Some("Alt+Super+F5"));
    assert_eq!(normalize_electron_accelerator(""), None);
    assert_eq!(normalize_electron_accelerator("Alt+"), None);
    assert_eq!(normalize_electron_accelerator("Alt+A+B"), None);
    assert_eq!(normalize_electron_accelerator("Hyper+A"), None);
}

struct FakeRegistrar { registered: Mutex<Vec<String>>, reject: Vec<String> }
impl ShortcutRegistrar for FakeRegistrar {
    fn register(&self, acc: &str, _slot: HotkeySlot, _cb: Arc<dyn Fn() + Send + Sync>) -> Result<(), String> {
        if self.reject.iter().any(|r| r == acc) { return Err(format!("conflict {acc}")); }
        self.registered.lock().unwrap().push(acc.to_string()); Ok(())
    }
    fn unregister(&self, acc: &str) { self.registered.lock().unwrap().retain(|x| x != acc); }
}

#[test]
fn hotkey_conflict_keeps_old_registration_and_setting() {
    let reg = Arc::new(FakeRegistrar { registered: Mutex::new(vec![]), reject: vec!["Alt+Cmd+B".into()] });
    let hotkeys = Hotkeys::new(reg.clone());
    let cb: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    hotkeys.set(HotkeySlot::QuickAdd, "Alt+Cmd+A", cb.clone()).unwrap();
    let err = hotkeys.set(HotkeySlot::QuickAdd, "Alt+Cmd+B", cb.clone()).unwrap_err();
    assert_eq!(err.code, "HOTKEY_CONFLICT");
    assert_eq!(err.message, "快捷键注册失败（被占用或格式无效），已保留原设置");
    assert_eq!(hotkeys.current(HotkeySlot::QuickAdd).as_deref(), Some("Alt+Cmd+A"));
    assert_eq!(*reg.registered.lock().unwrap(), vec!["Alt+Cmd+A"]);
}

#[test]
fn hotkey_startup_falls_back_to_default() {
    let reg = Arc::new(FakeRegistrar { registered: Mutex::new(vec![]), reject: vec!["Bad+Key".into()] });
    let hotkeys = Hotkeys::new(reg.clone());
    let cb: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let fallback = hotkeys.register_startup(HotkeySlot::QuickAdd, "Bad+Key", "Alt+Cmd+A", cb).unwrap();
    assert_eq!(fallback.as_deref(), Some("Alt+Cmd+A"));
    assert_eq!(hotkeys.current(HotkeySlot::QuickAdd).as_deref(), Some("Alt+Cmd+A"));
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
    disable_plist(&plist).unwrap();
    assert!(!is_enabled_plist(&plist, bin));
    assert!(!plist.exists());
}
```

`src-tauri/tests/singleton.rs`：

```rust
use done_lib::singleton::{acquire, InstanceRole};
use std::sync::{mpsc, Arc};
use std::time::Duration;

#[test]
fn second_instance_signals_primary_show_main() {
    let dir = tempfile::tempdir().unwrap();
    let primary = match acquire(dir.path()).unwrap() {
        InstanceRole::Primary(g) => g,
        InstanceRole::Secondary => panic!("first must be primary"),
    };
    let (tx, rx) = mpsc::channel::<()>();
    let tx = Arc::new(std::sync::Mutex::new(tx));
    primary.set_show_handler(Arc::new(move || { let _ = tx.lock().unwrap().send(()); }));
    assert!(matches!(acquire(dir.path()).unwrap(), InstanceRole::Secondary));
    rx.recv_timeout(Duration::from_secs(2)).expect("show-main signal");
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --tests`
Expected: 编译失败（模块不存在）。

- [ ] **Step 3: 实现适配器**

- `hotkeys.rs`：
  - 归一化实现：按 `+` 分割，第一段开始最多一段为 key，其余必须全是已知 modifier（`Alt`/`Option` → `Alt`，`Cmd`/`Command`/`Super`/`Meta` → `Super`，`Ctrl`/`Control` → `Ctrl`，`Shift` → `Shift`）；重复 modifier 拒绝；key 映射：单字母 `A-Z` → `Key{A-Z}`（大写），数字 `0-9` → `Digit{n}`，`Space/Tab/Enter/Escape/Backspace/Delete/Insert/Home/End/PageUp/PageDown/ArrowUp/ArrowDown/ArrowLeft/ArrowRight` 保留名称，`F1..=F24` 保留，标点按 global-hotkey `Code` 名称映射（`Comma`, `Period`, `Slash`, `Semicolon`, `Quote`, `BracketLeft`, `BracketRight`, `Backslash`, `Backquote`, `Minus`, `Equal`）；无法识别返回 None；至少需要一个 modifier 或功能键？保持与现有 HotkeyRecorder 一致，允许单键仅当为 F1..F24 或带修饰键，其他拒绝。输出 modifier 顺序统一为 `Alt+Super+Ctrl+Shift+Key`（仅包含出现的）。
  - `Hotkeys` 内部 `Mutex<HashMap<HotkeySlot, Registered>>`，`Registered { electron: String, callback }`；`set` 若新值与当前相同直接 Ok；否则经 `normalize_electron_accelerator` 校验（失败 → `HOTKEY_CONFLICT`），调用 `registrar.register(&electron, slot, cb)`；失败 → `HOTKEY_CONFLICT` 原文；成功后若旧值存在 `registrar.unregister(&old)`；更新表。`register_startup` 先尝试 desired（同样先注册新），失败后尝试 default；若成功记录并返回 `Ok(Some(default))`；两者失败返回 Err。真实 `TauriShortcutRegistrar`：把 electron 字符串归一化后用 `Shortcut::from_str` 解析，再 `app.global_shortcut().on_shortcut(shortcut, move |_app, _shortcut, event| { if event.state() == ShortcutState::Pressed { callback(); } })`；注销用同一 Shortcut `app.global_shortcut().unregister(shortcut)`，失败转 Err(String)。回调保存在插件内部，传入 `Arc<dyn Fn>` 包装。
- `autostart.rs`：生成标准 XML plist（`<?xml version="1.0" encoding="UTF-8"?> ... <key>Label</key><string>com.done.todo</string><key>ProgramArguments</key><array><string>{escaped_bin}</string><string>--hidden</string></array><key>RunAtLoad</key><true/><key>KeepAlive</key><false/>`）；`enable_plist` 创建父目录并写入（可先写同目录 `.tmp` 再 `rename`）；`disable_plist` 不存在返回 Ok，存在则 `remove_file`；`is_enabled_plist` 读取文件并要求包含 `<string>{escaped_bin}</string>`、`<string>--hidden</string>` 与 `<key>RunAtLoad</key>` 后的 `<true/>`（用简单字符串判断即可，测试覆盖）。`default_plist_path` 使用 `HOME` 环境变量，缺失返回 `INTERNAL` 错误。
- `singleton.rs`：`acquire` 创建 data_dir，打开/创建 `instance.lock`，用 `libc::flock(fd, LOCK_EX | LOCK_NB)`；成功则为 Primary：移除陈旧 `instance.sock`、`UnixListener::bind`，设权限 0600，创建共享 handler `Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>`，spawn 接受线程（每次 accept 读取一行，等于 `show-main` 时调用 handler；`.read_timeout` 避免永久阻塞；drop 时 stop flag + connect 自唤醒或直接不等待线程退出并清理 socket）；失败（EWOULDBLOCK/EAGAIN）则尝试连接 `instance.sock` 写入 `show-main\n`（连接失败也返回 Secondary），不创建监听。`InstanceGuard` 持有 `File`、socket path、stop flag；Drop 设 stop、移除 socket、释放文件锁（关闭文件）。测试中确保先 `acquire` primary → `set_show_handler` → 第二次 `acquire`；若连接失败重试 10 次 × 20ms 防止首次绑定/线程启动竞态（`bind` 在 acquire 内同步完成后即可连接，无需重试，但保守处理）。

- [ ] **Step 4: 运行测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test adapters --test singleton`
Expected: 全部 PASS。

---

## 任务 10：窗口编排、事件、托盘、应用菜单与通知

**Files:**
- Create: `src-tauri/src/platform/macos/windows.rs`
- Create: `src-tauri/src/platform/macos/tray.rs`
- Create: `src-tauri/src/platform/macos/menu.rs`
- Create: `src-tauri/src/platform/macos/notify.rs`
- Create: `src-tauri/tests/macos_pure.rs`
- Modify: `src-tauri/src/domain/types.rs`（增加 `FocusTodo`、`QuickAddDraftPayload`、`ShowMainPayload`、`StripState`、`PreviewRequest`、`ExportResult`）
- Modify: `src-tauri/src/platform/macos/mod.rs`
- Modify: `src-tauri/src/services/mod.rs`（如尚未启用 scheduler）

**Interfaces:**
- Produces:
  - `windows`:
    - `#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)] #[serde(rename_all="camelCase")] pub struct StripGeometry { pub x: i32, pub y: i32, pub w: u32, pub expanded_h: u32 }`
    - `pub struct WorkArea { pub x: i32, pub y: i32, pub width: u32, pub height: u32 }`
    - `pub fn inside_some_display(g: &StripGeometry, areas: &[WorkArea]) -> bool`、`pub fn clamp_strip_width(w: u32) -> u32`、`pub fn expanded_height(saved: u32) -> u32`。
    - `pub struct WindowManager`：
      - `pub fn new(app: AppHandle, db: Arc<Mutex<Connection>>, hidden: bool, corrupt_file: Option<String>) -> Self`
      - `pub fn app_handle(&self) -> AppHandle`（返回内部 `AppHandle` 克隆）
      - `pub fn create_main(&self)`（创建隐藏主窗并挂载页面；不阻塞）
      - `pub fn handle_window_event(&self, label: &str, event: &tauri::WindowEvent)`（CloseRequested 主窗 prevent_close + hide；quickadd 失焦 hide；strip Resized/Moved/失焦处理）
      - `pub fn show_main(&self, payload: Option<ShowMainPayload>)`
      - `pub fn on_main_ready(&self)`（置 ready、首次非隐藏启动显示主窗、冲刷 pending payload、按需弹损坏警告）
      - `pub fn on_reopen(&self)`（`--hidden` 首次激活抑制一次；否则 show_main(None)）
      - `pub fn show_quick_add(&self)`、`hide_quick_add(&self)`、`open_editor_from_quick_add(&self, draft: QuickAddDraftPayload)`
      - `pub fn collapse_to_strip(&self)`、`expand_from_strip(&self)`、`toggle_strip(&self)`、`toggle_strip_shortcut(&self)`、`strip_expanded(&self) -> bool`
      - `pub fn minimize(&self)`、`maximize_toggle(&self)`、`hide_to_tray(&self)`、`hide_window(&self, label: &str)`
      - `pub fn broadcast_changed(&self)`（向 `main`、`strip` emit `event:data-changed`）、`pub fn broadcast_theme(&self)`（向 `main`、`strip`、`quickadd` emit `event:data-changed`，供主题跨窗口同步）、`pub fn focus_todo(&self, todo_id: i64, date: &str)`
      - `pub fn corrupt_file(&self) -> Option<String>`（供就绪时对话框文案）
      - 所有 Tauri 窗口调用在需要时以 `app.run_on_main_thread` 或直接 Tauri API 调度；事件用 `emit_to`。
  - `tray`:
    - `pub fn build_tray(app: &AppHandle, wm: Arc<WindowManager>, scheduler: SchedulerHandle, db: Arc<Mutex<Connection>>) -> AppResult<TrayIcon>`
    - `pub fn refresh_tray_count(tray: &TrayIcon, app: &AppHandle, wm: &Arc<WindowManager>, scheduler: &SchedulerHandle, db: &Arc<Mutex<Connection>>, now: i64) -> AppResult<()>`（内部：锁 db 计算今日 active 数后释放，再用 `app/wm/scheduler` 重建菜单并 `tray.set_menu`）
    - `pub fn pause_with_dialog(app: &AppHandle, scheduler: &SchedulerHandle)`
  - `menu`: `pub fn build_app_menu(app: &AppHandle, wm: Arc<WindowManager>) -> AppResult<tauri::menu::Menu<tauri::Wry>>`
  - `notify`:
    - `pub fn plan_notifications(items: &[NotifyItem], with_sound: bool) -> Option<NotificationPlan>`；`NotificationPlan { title: String, body: String, focus: NotifyItem, with_sound: bool }`
    - `pub struct MacNotifier` 实现 `Notifier`；`new(app: AppHandle, wm: Arc<WindowManager>) -> Arc<Self>`；`pub fn request_authorization(&self)`；`pub async fn is_supported(&self) -> bool`；`pub fn send_test(&self) -> AppResult<()>`；`on_notification_response(todo_id, date)` 内部通过 `wm.show_main(Some(ShowMainPayload { focus_todo: Some(FocusTodo { todo_id, date }), ..Default::default() }))` 处理点击。
  - `ShowMainPayload`、`QuickAddDraftPayload`、`StripState` 等 TypeScript 对应结构已在 `domain/types.rs` 定义（字段 camelCase；`ShowMainPayload` 的空字段使用 `#[serde(skip_serializing_if = "Option::is_none")]`）。

- [ ] **Step 1: 写纯逻辑测试**

`src-tauri/tests/macos_pure.rs`：

```rust
use done_lib::platform::macos::notify::plan_notifications;
use done_lib::platform::macos::windows::*;
use done_lib::services::scheduler::NotifyItem;

fn item(id: i64, title: &str, overdue: bool) -> NotifyItem {
    NotifyItem { todo_id: id, occurrence_date: "2026-10-27".into(), title: title.into(),
        time_of_day: Some("10:00".into()), overdue }
}

#[test]
fn single_notification_and_overdue_prefix() {
    let p = plan_notifications(&[item(1, "喝水", false)], true).unwrap();
    assert_eq!(p.title, "喝水");
    assert_eq!(p.body, "提醒时间 10:00");
    assert!(p.with_sound);
    let p2 = plan_notifications(&[item(1, "喝水", true)], false).unwrap();
    assert_eq!(p2.title, "⚠ 已过期 · 喝水");
    assert!(!p2.with_sound);
    assert_eq!(p2.focus.todo_id, 1);
    let mut no_time = item(2, "提醒", false); no_time.time_of_day = None;
    assert_eq!(plan_notifications(&[no_time], true).unwrap().body, "定时提醒");
}

#[test]
fn multiple_notifications_merge_and_truncate_120_chars() {
    let items = vec![item(1, &"甲".repeat(80), false), item(2, &"乙".repeat(80), true)];
    let p = plan_notifications(&items, true).unwrap();
    assert_eq!(p.title, "⚠ 1 条任务已过期");
    assert_eq!(p.body.chars().count(), 120);
    assert_eq!(p.focus.todo_id, 1);
    let clean = vec![item(1, "a", false), item(2, "b", false)];
    assert_eq!(plan_notifications(&clean, true).unwrap().title, "2 条提醒");
    assert!(plan_notifications(&[], true).is_none());
}

#[test]
fn strip_geometry_helpers() {
    let areas = vec![WorkArea { x: 0, y: 0, width: 1440, height: 900 }];
    let g = StripGeometry { x: -500, y: 0, w: 600, expanded_h: 380 };
    assert!(!inside_some_display(&g, &areas));
    let g2 = StripGeometry { x: 400, y: 0, w: 600, expanded_h: 380 };
    assert!(inside_some_display(&g2, &areas));
    assert_eq!(clamp_strip_width(100), 320);
    assert_eq!(clamp_strip_width(900), 900);
    assert_eq!(expanded_height(100), 240);
    assert_eq!(expanded_height(420), 420);
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test macos_pure`
Expected: 编译失败。

- [ ] **Step 3: 实现 WindowManager**

要点（逐条对照 `src/main/windows.ts` 与规格 §7）：

- 窗口创建：
  - 主窗：label `main`，`WebviewUrl::App("index.html".into())`，inner 1200×750、min 960×600、标题 `Done.`、`.visible(false)`，macOS `.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true)`；背景 `#0b0b0d`；若 Overlay 红绿灯未对齐，加 `align_traffic_lights(&window)` 原生微调（由任务 2 验证的方式实现）。
  - 快速添加窗：label `quickadd`，inner 560×160，`.decorations(false).always_on_top(true).skip_taskbar(true).resizable(false).maximizable(false).minimizable(false).visible(false)`；创建后挂载 `on_window_event` 或由全局事件处理隐藏。用 `app.cursor_position()` 或等价 API 取光标位置，`monitor_from_point` 找到显示器 `bounds`（物理/逻辑统一换算），设置居中位置后 show + set_focus + `emit_to("quickadd", "event:quickadd-focus-input", ())`。
  - 长条窗：label `strip`，width=max(320, g.w)，height=32 收起；`.decorations(false).always_on_top(true).skip_taskbar(true).resizable(true).visible(false)`；背景 `#10141b`；位置取保存几何（若 `inside_some_display` 为假则用主显示器工作区顶部居中：x = work.x + (work.width - 600)/2，y = work.y，w=600，expandedH=380）；事件 Resized 时若 height > 32+4 且 `strip_expanded` 为 false → true 并 emit `strip:state { expanded:true }`，反之亦然；Moved/Resized 后 300ms 防抖持久化 `strip_geometry`（`w = clamp_strip_width`, `expanded_h = height >= 240 ? height : 上次 expanded_h 或 380`，坐标用物理或逻辑一致单位）。实现防抖可用 `tokio::spawn` + 递增 generation，或保存最新几何并 spawn sleep 300ms 后比对后再写库（避免用到 `tokio` 的 timer 之外依赖）。
  - `set_strip_expanded(expanded)`：目标高度 = expanded ? expanded_height(saved) : 32；调整窗口大小；更新 `strip_expanded`；emit `strip:state { expanded }`。
- 事件/显示：
  - `show_main(payload)`：主窗不存在则先 `create_main()`；还原最小化（`unminimize`）、show、set_focus；payload：若 `main_ready` 为 false 则 push 到 `pending_show`；否则 `emit_to("main", "event:show-main", payload)`。
  - `on_main_ready()`：`main_ready = true`；若 `!hidden && !shown` 则 show+focus 并记录 `shown`；取出 pending 逐条 emit；若 `corrupt_file` 存在且未提示 → 原生 warning 对话框（标题 `数据库已修复`，正文 `原数据库已损坏，已改名为 {file} 并新建空数据库。`），然后标记已提示。
  - 主窗页面加载开始（`on_page_load` Started / 等价钩子）时将 `main_ready = false`；`--hidden` 下不显示主窗直到用户触发 show_main/reopen。
  - `handle_window_event`：
    - `main` + `CloseRequested { api }` → `api.prevent_close(); main.hide();`
    - `main` + `Destroyed` → 无需特殊处理（窗口不销毁）
    - `quickadd` + `Focused(false)` → hide
    - `strip` + `Focused(false)` 且 `strip_expanded` → `set_strip_expanded(false)`
    - `strip` + `Resized`/`Moved` → 调用 strip 处理逻辑
  - `on_reopen`：若 `suppress_first_reopen` 为 true（`--hidden` 启动）则清除并返回；否则 `show_main(None)`。
  - `broadcast_changed`：`emit_to("main", "event:data-changed", ())`；`emit_to("strip", "event:data-changed", ())`（窗口未创建则跳过；使用 `app.get_webview_window` 判断）。调用方负责刷新托盘计数。`broadcast_theme`：对 `main`、`strip`、`quickadd` 三个窗口（存在则）同样 `emit_to(..., "event:data-changed", ())`。
  - `collapse_to_strip`：若主窗最小化 restore；隐藏主窗；若 strip 不存在则创建并按几何显示（收起态），否则 `set_strip_expanded(false)` 后 show+focus。`expand_from_strip`：隐藏 strip，`strip_expanded=false`，`show_main(None)`。`toggle_strip`：读取 strip 真实高度，`<= 36` 则收起→展开，否则展开→收起。`toggle_strip_shortcut`：strip 存在且 visible → `expand_from_strip()`，否则 `collapse_to_strip()`。`focus_todo`：隐藏 strip、`strip_expanded=false`、`show_main(Some(ShowMainPayload{ focus_todo: Some(...), ..Default }))`。
  - `minimize` → 主窗 minimize；`maximize_toggle` → is_maximized ? unmaximize : maximize；`hide_to_tray` → 主窗与 strip hide；`hide_window(label)` → 仅 `quickadd` 时 hide。
  - `open_editor_from_quick_add(draft)`：`show_main(Some(ShowMainPayload { quick_add_draft: Some(draft), ..Default::default() }))` 然后 hide quickadd。
- 所有数据库读取（strip 几何、设置）用 `self.db.lock()` 短临界区；emit/窗口操作不持锁。

- [ ] **Step 4: 实现托盘、菜单与通知**

- `tray.rs`：
  - 图标：`include_bytes!("../../../icons/trayTemplate.png")` → `tauri::image::Image::from_bytes`，`.icon_as_template(true)`，tooltip `Done.`，`show_menu_on_left_click(false)`。
  - 菜单构建：`Menu::with_items` 包含 `MenuItem::with_id(app, "open", "打开主窗口", true, None::<&str>)`、禁用项 `today-count` 文案 `今日待办：{n} 条`、分隔符、`pause`（`暂停所有提醒 1 小时`）、分隔符、`quit`（`退出 Done.`）。`on_menu_event`：`open` → wm.show_main(None)；`pause` → scheduler.pause(3_600_000) + 弹信息框（标题 `提醒已暂停`、正文 `1 小时内的提醒将静默处理，过期项在恢复后补发。`）；`quit` → `app.exit(0)`。左键 click（button Left, state Up）→ wm.show_main(None)。右键菜单由系统弹出（设置菜单并 `show_menu_on_left_click(false)`）；`refresh_tray_count` 重新读今天 `todo::list(today,today,now)` 的 active 计数并 `tray.set_menu(Some(build_menu(app, &wm, &scheduler, count)?))`（`app` 直接使用传入的 `&AppHandle`；每次重建菜单的 `on_menu_event` 闭包持有传入的 `Arc<WindowManager>` 与 `SchedulerHandle` 克隆）。
  - `refresh_tray_count` 锁库计算后释放，再更新菜单；`now` 由调用方传 `now_ms()` 或调度器时钟。`build_tray` 创建托盘时用 `count = 0` 调 `build_menu` 并注册托盘事件；`refresh_tray_count` 传入的 `wm`/`scheduler` 与 `build_tray` 使用同一对实例。
- `menu.rs`：构建 `Menu`：应用子菜单含 `设置…`（`Cmd+,`，`MenuItem::with_id` accelerator 用 `"CmdOrCtrl+,"`，若解析失败尝试 `"CmdOrCtrl+Comma"` 并保留可用者）→ `wm.show_main(Some(ShowMainPayload { open_settings: Some(true), ..Default::default() }))`，以及关于/隐藏/隐藏其他/全部显示/退出等 `PredefinedMenuItem`；编辑子菜单用标准 Undo/Redo/Cut/Copy/Paste/SelectAll 预定义项；窗口子菜单用 Minimize/Zoom/CloseWindow 预定义项。返回菜单，由 `lib.rs` 调 `app.set_menu(menu)`。
- `notify.rs`：
  - `plan_notifications` 按规格 §7.8；`items.len()==1` 与多条规则；`body` 多条用 `、` 连接后 `chars().take(120)`；`focus` 取第一条。
  - `MacNotifier`：在 `new` 中初始化 `UNUserNotificationCenter` delegate（Rust 原生封装；delegate 收到点击响应时解析 `userInfo` 的 `todoId`、`occurrenceDate` 调 `wm.show_main(Some(...focus_todo...))`）；`request_authorization` 调 `requestAuthorizationWithOptions`（alert|sound）并记录是否可用；`is_supported().await` 读取授权状态（若尚未请求可异步请求后再判断），**`tauri dev` 裸二进制无法获取 bundle 时返回 false 不崩溃**；`send_test` 发送标题 `Done.`、正文 `这是一条测试通知`，若 `!is_supported().await` 返回 `NOTIFY_UNSUPPORTED` 原文 `系统通知不可用，请到系统设置 → 通知 中开启 Done. 的通知权限`。
  - `Notifier::notify`：`plan_notifications` 为 None 则返回；用唯一 identifier（如 `done-{timestamp}-{n}`）发送，`userInfo` 带 `todoId`/`occurrenceDate`，`with_sound=false` 时不设 sound；若系统不可用直接忽略（提醒已 fired）。
  - 记录实现细节：使用 `objc2-user-notifications` / `objc2-foundation`；delegate 对象需要保持强引用存放于 `MacNotifier` 内，回调通过 `Arc`/静态保存的 `wm` 执行（不捕获裸指针）；通知回调线程切换到主线程/使用 Tauri API 调度显示窗口。

- [ ] **Step 5: 运行纯逻辑测试与编译**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test macos_pure`
Expected: PASS。

Run: `cargo check --manifest-path src-tauri/Cargo.toml`
Expected: 通过（探针代码仍在时一并编译）。

---

## 任务 11：命令层、AppState 与启动/退出生命周期

**Files:**
- Create: `src-tauri/src/state.rs`
- Create: `src-tauri/src/commands/mod.rs`
- Create: `src-tauri/src/commands/todos.rs`
- Create: `src-tauri/src/commands/stats.rs`
- Create: `src-tauri/src/commands/settings.rs`
- Create: `src-tauri/src/commands/ai.rs`
- Create: `src-tauri/src/commands/autostart.rs`
- Create: `src-tauri/src/commands/hotkeys.rs`
- Create: `src-tauri/src/commands/notify.rs`
- Create: `src-tauri/src/commands/window.rs`
- Create: `src-tauri/src/platform/macos/open.rs`
- Modify: `src-tauri/src/lib.rs`（完整 setup、事件循环、命令注册；删除 `pub mod probe;`、`probe_ping` 与任务 2 的 probe 命令注册，移除 probe 窗口配置）
- Modify: `src-tauri/tauri.conf.json`（`app.windows` 改为 `[]`）
- Modify: `src-tauri/src/platform/macos/mod.rs`（`pub mod open;`）
- Delete: `src-tauri/src/probe.rs` 中的探针命令注册引用（文件本身留待任务 15 删除）；`probe.html`/`probe.tsx` 留待任务 15 清理

**Interfaces:**
- Produces `pub struct AppState`（`Send + Sync`，`manage` 到 Tauri）：
  ```rust
  pub struct AppState {
      pub db: Arc<Mutex<Connection>>,
      pub windows: Arc<WindowManager>,
      pub scheduler: SchedulerHandle,
      pub hotkeys: Arc<Hotkeys>,
      pub notifier: Arc<MacNotifier>,
      pub key_store: Arc<dyn KeyStore>,
      pub ai: Arc<AiParser>,
      pub data_dir: PathBuf,
      pub log_dir: PathBuf,
      pub app_version: String,
      pub tray: Mutex<Option<TrayIcon>>,
      pub singleton: Mutex<Option<InstanceGuard>>,
  }
  ```
- Produces 全部命令：函数名与 §4.2 表一致为 Rust snake_case（`todos_list`、`todos_list_all`、`todos_create`、`todos_update`、`todos_delete`、`todos_complete`、`todos_set_status`、`todos_snooze`、`todos_preview`、`todos_start_timer`、`todos_pause_timer`、`todos_history`、`stats_summary`、`settings_get`、`settings_set`、`settings_db_path`、`settings_open_db_folder`、`settings_export_data`、`settings_export_logs`、`autostart_get`、`autostart_set`、`hotkey_set`、`hotkey_set_show_main`、`hotkey_set_toggle_strip`、`notify_test`、`notify_is_supported`、`notify_open_settings`、`win_minimize`、`win_maximize_toggle`、`win_hide`、`win_self_hide`、`win_close_quickadd`、`win_open_editor`、`win_collapse_strip`、`win_strip_toggle`、`win_expand_main`、`win_main_ready`、`ai_parse`、`ai_set_key`、`ai_key_hint`、`ai_test_connection`）。

- [ ] **Step 1: 实现 AppState 与命令模块**

命令签名约定（全部 `async fn`，返回 `AppResult<T>`；`State<'_, AppState>` 借用；窗口操作需 `app: AppHandle` 时由 Tauri 注入）：

```rust
#[tauri::command]
pub async fn todos_create(state: State<'_, AppState>, draft: TodoDraft) -> AppResult<Todo> {
    let now = db::now_ms();
    let todo = {
        let conn = lock_db(&state.db)?;
        services::todo::create(&conn, &draft, now)?
    };
    state.scheduler.sync_for(&todo);
    after_data_changed(&state, now)?;
    Ok(todo)
}
```

`lock_db(db) -> AppResult<MutexGuard<Connection>>` 把 `PoisonError` 映射为 `ApiError::internal`。`after_data_changed(state, now)`：`state.windows.broadcast_changed();` 然后锁 `state.tray`（若 `Some(tray)`）调用 `tray::refresh_tray_count(tray, &state.windows.app_handle(), &state.windows, &state.scheduler, &state.db, now)`；`refresh_tray_count` 内部先锁 db 计算 count 并释放，再设置托盘菜单，调用方不持 DB 锁。约定所有命令/回调先释放 DB 锁再调用 tray 刷新，禁止持 DB 锁时再取 `state.tray` 锁。

逐个实现：

- **todos.rs**：按 §4.2 行为；`todos_update` 参数 `patch: TodoPatch`；`todos_complete` 参数 `todo_id: i64, date: Option<String>` 等。`todos_delete` 调 `scheduler.sync_all()`；`todos_set_status`/`todos_complete` 完成后通过 `get_todo` 取最新 todo 再 `scheduler.sync_for`（若存在）；`todos_snooze` 调用 `state.scheduler.snooze(todo_id, &date, minutes)`，不广播 data-changed；`todos_start_timer`/`pause_timer` 调 service 后广播；`todos_list` 参数 `query: OccurrenceQuery`；`todos_list_all` 参数 `status: String` 映射 `ListStatus`；`todos_preview` 参数 `request: PreviewRequest` 调 `preview(&conn, &request.draft, 5, request.todo_id, now)`；`todos_history` 参数 `todo_id: i64, limit: Option<usize>` 默认 60。
- **stats.rs**：`stats_summary(state) -> StatsSummary` 调 `services::stats::summary(conn, now_ms())`。
- **settings.rs**：
  - `settings_get(state, key: String) -> AppResult<Value>`：`get_setting(...).map(|v| v.unwrap_or(Value::Null))`。
  - `settings_set(state, key: String, value: Value) -> AppResult<()>`：`set_setting`；若 `key == "theme"` 释放 DB 锁后调用 `state.windows.broadcast_theme()`（主题跨窗口同步）。
  - `settings_db_path(state) -> String`：`state.data_dir.to_string_lossy().into_owned()`。
  - `settings_open_db_folder(state) -> AppResult<()>`：调用 `platform::macos::open::open_path(&state.windows.app_handle(), &state.data_dir)`，失败映射 `OPEN_FOLDER_FAILED`（message 原错误描述）。
  - `settings_export_data(app, state) -> AppResult<ExportResult>`：先锁库构建 `exporter::build(&conn, &state.app_version, now_ms())` 并 `serde_json::to_string_pretty`，释放锁；调用 dialog 插件 save_file（标题 `导出任务数据`，文件名 `done-{today}.json`，filter `JSON` + `json`）；取消 → `ExportResult { saved:false, path:None }`；写入文件 → `{saved:true, path:Some(path)}`。
  - `settings_export_logs(app, state) -> AppResult<ExportResult>`：对话框标题 `导出日志`、默认名 `done-log-{today}.log`、filter `Log` + `log`；取消返回 saved false；否则 `std::fs::copy(logging::log_file_path(&state.log_dir), path)`；成功返回 saved true + path。`today = today_str(now_ms())` 使用 `recurrence::today_str`。
- **autostart.rs**：
  - `autostart_get(state) -> AppResult<bool>`：使用 `default_plist_path` 与 `std::env::current_exe` 调 `is_enabled_plist`（不回读 settings）。
  - `autostart_set(state, enabled: bool) -> AppResult<()>`：`current_exe`；enabled → `enable_plist(&path, &exe)`，否则 `disable_plist(&path)`；成功后 `set_setting(&conn, "autostart", &json!(enabled))`；失败不写设置并返回错误。
- **hotkeys.rs**：
  - 公共辅助 `apply_hotkey(state, slot, acc) -> AppResult<()>`：根据 slot 取 callback（`wm` Arc clone：`move || wm.show_quick_add()` / `move || wm.show_main(None)` / `move || wm.toggle_strip_shortcut()`）；调用 `state.hotkeys.set(slot, &acc, cb)?`；成功后 `set_setting(conn, slot.setting_key(), &json!(acc))`。失败直接返回 `HOTKEY_CONFLICT`（Hotkeys::set 生成），设置不变。
  - 三个命令 `hotkey_set`、`hotkey_set_show_main`、`hotkey_set_toggle_strip` 调 `apply_hotkey`。
- **notify.rs**：
  - `notify_test(state) -> AppResult<()>`：`if !state.notifier.is_supported().await { return Err(ApiError::new("NOTIFY_UNSUPPORTED", "系统通知不可用，请到系统设置 → 通知 中开启 Done. 的通知权限")); }`；`state.notifier.send_test()`。
  - `notify_is_supported(state) -> bool`：`state.notifier.is_supported().await`。
  - `notify_open_settings() -> AppResult<()>`：`platform::macos::open::open_notification_settings()`（先 `x-apple.systempreferences:com.apple.Notifications-Settings.extension`，失败尝试 `x-apple.systempreferences:com.apple.preference.notifications`，均失败 `ApiError::internal`）。
- **ai.rs**：
  - `ai_parse(state, input: String, today: String) -> AppResult<ParsedTask>`：在短锁内 `load_ai_config(&conn, state.key_store.as_ref())?` 释放锁；`state.ai.parse(&input, &today, &cfg).await`。
  - `ai_set_key(state, key: String) -> AppResult<()>`：`set_ai_key(state.key_store.as_ref(), &key)`。
  - `ai_key_hint(state) -> AppResult<Option<String>>`：`ai_key_hint(state.key_store.as_ref())`。
  - `ai_test_connection(state) -> AppResult<()>`：加载配置后 `state.ai.test_connection(&cfg).await`。
- **window.rs**：所有 `win_*` 命令直接转调 `state.windows`；`win_open_editor(draft: QuickAddDraftPayload)` → `wm.open_editor_from_quick_add(draft)`；`win_self_hide(window: WebviewWindow, state)` → `wm.hide_window(window.label())`；`win_main_ready(state)` → `state.windows.on_main_ready()`。`win_hide` → `hide_to_tray()`；`win_close_quickadd` → `hide_quick_add()` 等。
- **open.rs**：
  - `open_path(app: &AppHandle, path: &Path) -> AppResult<()>`：使用 `tauri_plugin_opener::OpenerExt` 的 `app.opener().open_path(path, None::<&str>)`；错误转为 `OPEN_FOLDER_FAILED`（message 为错误字符串）。
  - `open_notification_settings() -> AppResult<()>`：用 `std::process::Command::new("open").arg(url).status()` 依次尝试两个 URL scheme；任一 exit success 返回 Ok，否则最后返回 INTERNAL。

- [ ] **Step 2: 实现 setup、RunEvent 与命令注册**

`state.rs` 提供 `AppState` 与 `lock_db`。`lib.rs` 的 `run()`：

```rust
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

            let periodic_handle = handle.clone();
            let on_periodic: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                if let Some(state) = periodic_handle.try_state::<AppState>() {
                    if let Ok(tray_guard) = state.tray.lock() {
                        if let Some(tray) = tray_guard.as_ref() {
                            let _ = tray::refresh_tray_count(tray, &periodic_handle, &state.windows, &state.scheduler, &state.db, db::now_ms());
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
                data_dir: data_dir.clone(),
                log_dir: log_dir.clone(),
                app_version: app.package_info().version.to_string(),
                tray: Mutex::new(tray_icon),
                singleton: Mutex::new(Some(guard)),
            };
            app.manage(state);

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
                if let Some(state) = app.try_state::<AppState>() { state.windows.on_reopen(); }
            }
            tauri::RunEvent::Exit => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.hotkeys.unregister_all();
                    state.scheduler.stop();
                    log::logger().flush();
                }
            }
            _ => {}
        });
}
```

细节：
- `data_dir` 用 `app.path().app_data_dir()`；`log_dir` 用 `app.path().app_log_dir()`；路径解析失败转 `Box<dyn Error>` 让 setup 返回错误（Tauri 会用日志/退出）。
- 单实例 Secondary 启动时不打开 DB、不建窗口；`let _ = app.handle().exit(0); return Ok(());`。
- 调度器 `on_periodic` 回调：捕获 `AppHandle`，在回调里 `if let Some(state) = app.try_state::<AppState>()` 计算今日 active 数并调用 `refresh_tray_count`（同样先释放 DB 锁再更新 tray）；也处理跨日计数。
- 托盘 pause 弹框、损坏库警告使用 `tauri_plugin_dialog` Rust API（`app.dialog().message(...).title(...).kind(...).blocking_show()` 或在阻塞线程执行）；日志记录 `corrupt_file` 路径。
- 启动热键：对每个 slot，从 settings 读取字符串或默认值，`register_startup(slot, desired, default, cb)`；`Ok(Some(default_used))` → `set_setting(slot.setting_key(), &json!(default))`；`Err(e)` → `log::warn!` 继续。
- 自启动对齐使用 `db::dao::get_setting("autostart")` 与 `autostart_get` 同逻辑；写失败只记日志（与原 Electron 对齐失败不崩一致）。
- 命令注册列表逐个核对规格 §4.2，共 41 个（12 todos + 1 stats + 6 settings + 2 autostart + 3 hotkey + 3 notify + 10 window + 4 ai = 41；其中 `win_main_ready` 计入 window 10 个）。

- [ ] **Step 3: 编译与测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: 所有已有 Rust 测试 PASS（编译全部命令与窗口/通知模块）。

Run: `cargo check --manifest-path src-tauri/Cargo.toml`
Expected: 通过。

- [ ] **Step 4: 临时用探针/空窗口验证启动（可选）**

在 renderer 尚未迁移前，用任务 2 的 probe 页面或临时 `npm run tauri:dev` 验证：启动不崩、二级启动立即退出、日志创建于 `~/Library/Logs/com.done.todo/done.log`；真实窗口交互在任务 14 完成后统一验收。测完删除 tasks 期间产生的测试数据目录 `~/Library/Application Support/com.done.todo` 与日志以保持全新空库验收。

## 任务 12：渲染层 API、错误与事件基础设施

**Files:**
- Create: `src/shared/api-types.ts`
- Create: `src/renderer/src/lib/errors.ts`
- Create: `src/renderer/src/lib/events.ts`
- Create: `src/renderer/src/lib/api.ts`
- Create: `tests/unit/api-errors.test.ts`

**Interfaces:**
- Produces:
  - `src/shared/api-types.ts`（type-only，从 `types.ts`/`parse.ts` 导入）：`PreviewRequest { draft: TodoDraft; todoId?: number }`、`QuickAddDraftPayload { title: string; parsed: ParsedTask | null }`、`ShowMainPayload { focusTodo?: { todoId: number; date: string }; quickAddDraft?: QuickAddDraftPayload; openSettings?: boolean }`、`StripState { expanded: boolean }`、`ExportResult { saved: boolean; path?: string }`。
  - `lib/errors.ts`：`export class ApiError extends Error { readonly code: string }`；`export function toApiError(e: unknown): ApiError`。判定规则：`ApiError` 原样返回；对象且 `typeof code === 'string'` 时使用 `code` 与 `typeof message === 'string' ? message : String(message ?? '')`；字符串错误 → `ApiError('INTERNAL', e)`；其他 → `ApiError('INTERNAL', String((e as { message?: unknown })?.message ?? e))`。`name = 'ApiError'`。
  - `lib/events.ts`：`export async function listenEvent<T>(event: string, cb: (payload: T) => void): Promise<() => void>`（内部 `listen<T>(event, (e) => cb(e.payload))`，直接返回 Tauri 的 unlisten 函数）。
  - `lib/api.ts`：`async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T>`（`try { return await invoke<T>(cmd, args) } catch (e) { throw toApiError(e) }`），并导出 `api` 对象（形状与旧 `Api` 相同，另加 `win.mainReady()`；事件方法返回 `Promise<() => void>`）：
    - `api.todos`: `list(range)`→`todos_list { query: range }`；`listAll(status)`→`todos_list_all { status }`；`create(draft)`→`todos_create { draft }`；`update(id, patch)`→`todos_update { id, patch }`；`remove(id)`→`todos_delete { id }`；`complete(todoId, date?)`→`todos_complete { todoId, date: date ?? null }`；`setStatus(todoId, date, status)`→`todos_set_status { todoId, date, status }`；`snooze(todoId, date, minutes)`→`todos_snooze { todoId, date, minutes }`；`preview(req)`→`todos_preview { request: req }`；`startTimer(todoId, date?)`→`todos_start_timer { todoId, date: date ?? null }`；`pauseTimer(todoId, date?)`→`todos_pause_timer { todoId, date: date ?? null }`；`history(todoId, limit?)`→`todos_history { todoId, limit: limit ?? null }`。
    - `api.settings`: `get<T>(key)`→`settings_get { key }`；`set<T>(key, value)`→`settings_set { key, value }`。
    - `api.autostart`: `get`→`autostart_get`；`set(enabled)`→`autostart_set { enabled }`。
    - `api.hotkey`: `set(accelerator)`→`hotkey_set { acc: accelerator }`；`setShowMain(accelerator)`→`hotkey_set_show_main { acc: accelerator }`；`setToggleStrip(accelerator)`→`hotkey_set_toggle_strip { acc: accelerator }`。
    - `api.notifyTest()`→`notify_test`；`api.notifySupported()`→`notify_is_supported`；`api.openNotifySettings()`→`notify_open_settings`；`api.dbPath()`→`settings_db_path`；`api.openDbFolder()`→`settings_open_db_folder`；`api.exportData()`→`settings_export_data`；`api.exportLogs()`→`settings_export_logs`。
    - `api.win`: `minimize`→`win_minimize`；`maximizeToggle`→`win_maximize_toggle`；`hideToTray`→`win_hide`；`selfHide`→`win_self_hide`；`closeQuickAdd`→`win_close_quickadd`；`openEditor(draft)`→`win_open_editor { draft }`；`collapseStrip`→`win_collapse_strip`；`stripToggle`→`win_strip_toggle`；`expandMain`→`win_expand_main`；`mainReady`→`win_main_ready`。
    - `api.ai`: `parse(input, today)`→`ai_parse { input, today }`；`setKey(key)`→`ai_set_key { key }`；`keyHint()`→`ai_key_hint`；`testConnection()`→`ai_test_connection`。
    - `api.stats.summary()`→`stats_summary`。
    - 事件方法（全部内部调用 `listenEvent`）：`onDataChanged(cb)`→`event:data-changed`；`onShowMain(cb)`→`event:show-main`；`onQuickAddFocusInput(cb)`→`event:quickadd-focus-input`；`onStripState(cb)`→`strip:state`。

- [ ] **Step 1: 写错误归一测试**

`tests/unit/api-errors.test.ts`：

```ts
import { describe, it, expect } from 'vitest';
import { ApiError, toApiError } from '@/lib/errors';

describe('toApiError', () => {
  it('保留结构化 code/message', () => {
    const e = toApiError({ code: 'AI_DISABLED', message: '智能快添未启用' });
    expect(e).toBeInstanceOf(ApiError);
    expect(e.code).toBe('AI_DISABLED');
    expect(e.message).toBe('智能快添未启用');
    expect(e.name).toBe('ApiError');
  });

  it('ApiError 原样返回', () => {
    const orig = new ApiError('HOTKEY_CONFLICT', '占用');
    expect(toApiError(orig)).toBe(orig);
  });

  it('字符串与未知错误归为 INTERNAL', () => {
    expect(toApiError('boom').code).toBe('INTERNAL');
    expect(toApiError('boom').message).toBe('boom');
    expect(toApiError(new Error('x')).code).toBe('INTERNAL');
    expect(toApiError({ foo: 1 }).code).toBe('INTERNAL');
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `npm test -- tests/unit/api-errors.test.ts`
Expected: FAIL（找不到 `@/lib/errors`）。

- [ ] **Step 3: 实现共享 payload 类型、errors、events 与 api**

创建 `src/shared/api-types.ts`：

```ts
import type { TodoDraft } from './types';
import type { ParsedTask } from './parse';

export interface PreviewRequest { draft: TodoDraft; todoId?: number }
export interface QuickAddDraftPayload { title: string; parsed: ParsedTask | null }
export interface ShowMainPayload {
  focusTodo?: { todoId: number; date: string };
  quickAddDraft?: QuickAddDraftPayload;
  openSettings?: boolean;
}
export interface StripState { expanded: boolean }
export interface ExportResult { saved: boolean; path?: string }
```

创建 `lib/errors.ts` 与 `lib/events.ts`（按 Interfaces 实现），再创建 `lib/api.ts`（完整覆盖上面列出的每个方法与调用参数，类型导入自 `@shared/types`、`@shared/api-types`、`@shared/parse`、`@shared/stats`、`@shared/history`）。

- [ ] **Step 4: 运行测试与类型检查**

Run: `npm test -- tests/unit/api-errors.test.ts`
Expected: PASS。

Run: `npx tsc --noEmit -p tsconfig.web.json`
Expected: 通过（`window.api` 声明仍在 env.d.ts，现有代码尚未改，不影响）。

---

## 任务 13：切换核心壳（App 路由、标题栏拖拽、MainShell、QuickAdd、Strip 与 hooks）

**Files:**
- Modify: `src/renderer/src/App.tsx`
- Modify: `src/renderer/src/components/Titlebar.tsx`
- Modify: `src/renderer/src/views/MainShell.tsx`
- Modify: `src/renderer/src/views/QuickAddView.tsx`
- Modify: `src/renderer/src/views/StripView.tsx`
- Modify: `src/renderer/src/hooks/useDataVersion.ts`
- Modify: `src/renderer/src/hooks/useSettings.ts`
- Modify: `src/renderer/src/hooks/useTodos.ts`
- Modify: `src/renderer/src/lib/platform.ts`（新增 `defaultHotkeysFor(mac: boolean)`）
- Delete: `src/renderer/src/env.d.ts`
- Create: `tests/unit/settings-defaults.test.ts`

**Interfaces:**
- Consumes: 任务 12 的 `api`、`ApiError`、`listenEvent`；`@shared/api-types` 的 `ShowMainPayload`、`StripState`、`QuickAddDraftPayload`、`PreviewRequest`。
- Produces: 核心窗口不再引用 `window.api` 或 `@shared/ipc`；`defaultHotkeysFor(false)` = `{ quickadd:'Ctrl+Alt+A', showMain:'Ctrl+Alt+W', toggleStrip:'Ctrl+Alt+S' }`，`defaultHotkeysFor(true)` = `{ quickadd:'Alt+Cmd+A', showMain:'Alt+Cmd+W', toggleStrip:'Alt+Cmd+S' }`。

- [ ] **Step 1: 写默认快捷键测试**

`tests/unit/settings-defaults.test.ts`：

```ts
import { describe, it, expect } from 'vitest';
import { defaultHotkeysFor } from '@/lib/platform';

describe('defaultHotkeysFor', () => {
  it('macOS 默认 Alt+Cmd 系', () => {
    expect(defaultHotkeysFor(true)).toEqual({
      quickadd: 'Alt+Cmd+A', showMain: 'Alt+Cmd+W', toggleStrip: 'Alt+Cmd+S',
    });
  });
  it('非 mac 保留既有默认', () => {
    expect(defaultHotkeysFor(false)).toEqual({
      quickadd: 'Ctrl+Alt+A', showMain: 'Ctrl+Alt+W', toggleStrip: 'Ctrl+Alt+S',
    });
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `npm test -- tests/unit/settings-defaults.test.ts`
Expected: FAIL（`defaultHotkeysFor` 未导出）。

- [ ] **Step 3: 迁移核心壳与 hooks**

`lib/platform.ts` 追加：

```ts
export function defaultHotkeysFor(mac: boolean) {
  return mac
    ? { quickadd: 'Alt+Cmd+A', showMain: 'Alt+Cmd+W', toggleStrip: 'Alt+Cmd+S' }
    : { quickadd: 'Ctrl+Alt+A', showMain: 'Ctrl+Alt+W', toggleStrip: 'Ctrl+Alt+S' };
}
```

`App.tsx`：
- 导入 `api`、`getCurrentWindow`；主题 effect 改为读取设置并按事件/系统变化重放：
  ```ts
  function useAppTheme() {
    useEffect(() => {
      let cancelled = false;
      let off: (() => void) | undefined;
      const load = () => {
        void api.settings.get<string>('theme').then((v) => {
          if (!cancelled) applyTheme(isThemeMode(v) ? v : 'system');
        });
      };
      load();
      void api.onDataChanged(load).then((fn) => {
        if (cancelled) fn(); else off = fn;
      });
      const mq = window.matchMedia('(prefers-color-scheme: dark)');
      const onMq = () => {
        void api.settings.get<string>('theme').then((v) => {
          if ((v ?? 'system') === 'system') applyTheme('system');
        });
      };
      mq.addEventListener('change', onMq);
      return () => {
        cancelled = true;
        off?.();
        mq.removeEventListener('change', onMq);
      };
    }, []);
  }
  ```
- `const label = getCurrentWindow().label; if (label === 'quickadd') return <QuickAddView />; if (label === 'strip') return <StripView />; return <MainShell />;` 删除 `URLSearchParams` 路由。

`hooks`：
- `useDataVersion.ts`：
  ```ts
  export function useDataVersion(): number {
    const [v, setV] = useState(0);
    useEffect(() => {
      let off: (() => void) | undefined;
      let cancelled = false;
      void api.onDataChanged(() => setV((x) => x + 1)).then((fn) => {
        if (cancelled) fn(); else off = fn;
      });
      return () => { cancelled = true; off?.(); };
    }, []);
    return v;
  }
  ```
- `useSettings.ts`：`api.settings.get<K>(key)` / `api.settings.set(key, v)`。
- `useTodos.ts`：`api.todos.list({ from, to })`。

`MainShell.tsx`：
- 导入 `api`、`ShowMainPayload` from `@shared/api-types`。
- 订阅 `event:show-main` 并等待订阅建立后再调用 `api.win.mainReady()`：
  ```ts
  useEffect(() => {
    let cancelled = false;
    let off: (() => void) | undefined;
    void api.onShowMain((p) => {
      if (p.quickAddDraft) {
        setNav('today');
        setEditor({
          open: true,
          draftTitle: p.quickAddDraft.title,
          parsed: p.quickAddDraft.parsed ?? undefined,
        });
      } else if (p.focusTodo) {
        setNav('today');
        setEditor({
          open: false,
          focusTodoId: p.focusTodo.todoId,
          focusDate: p.focusTodo.date,
        });
        toast.info('已定位到提醒任务', { description: p.focusTodo.date });
      } else if (p.openSettings) {
        setNav('settings');
      }
    }).then((fn) => {
      if (cancelled) { fn(); return; }
      off = fn;
      void api.win.mainReady();
    });
    return () => { cancelled = true; off?.(); };
  }, []);
  ```
  保留原有三分支内的 `setNav`/`setEditor`/`toast` 代码逐字不变。全局 unhandledrejection 处理里把 `name === 'IpcError'` 改为 `name === 'ApiError'`（仍保留 `code` 判断）。

`Titlebar.tsx`：
- 导入 `api`；替换 4 处 `window.api.win.*` 为 `api.win.*`。
- `<header>` 移除 `style={dragRegion}`，添加 `data-tauri-drag-region`；其内部纯展示子元素（品牌文字/标题文字及其容器）也加 `data-tauri-drag-region`（Tauri 只检查事件 target 自身是否带属性）；交互按钮不加，保留 `WebkitAppRegion` 的 `noDragRegion` 样式或删除均可，确保按钮可点击。
- 删除不再使用的 `dragRegion` 常量。

`QuickAddView.tsx`：
- 导入 `api`、`ApiError`；两处 `window.api.*` 全改为 `api.*`；两处 `onQuickAddFocusInput` effect 改为异步订阅 + cancelled 清理（每个 effect 独立保存 `off`，首次订阅完成后再继续；不要阻塞第一次渲染）。
- AI 错误分类：`const code = e instanceof ApiError ? e.code : (e as { code?: string } | undefined)?.code;` 其余逻辑不变。
- `close` 调用 `api.win.closeQuickAdd()`；`openEditor`/`todos.create` 改 `api`。
- 头部 `<header>` 添加 `data-tauri-drag-region`，纯展示子元素同样添加该属性，移除 `style={dragRegion}` 与 `dragRegion` 常量；保持原生标题栏无边框窗可拖动。

`StripView.tsx`：
- `StripState` 改为 `import type { StripState } from '@shared/api-types'`；导入 `api`；将 `window.api.*` 全部替换为 `api.*`；`onStripState` effect 改为异步订阅 + cancelled 清理。
- 32px 条容器添加 `data-tauri-drag-region`，纯展示子元素同样添加该属性，移除 `style={dragRegion}`；`noDragRegion` 可保留在交互按钮上或删除；确保展开面板和按钮可点击/滚动。

删除 `src/renderer/src/env.d.ts`。

- [ ] **Step 4: 运行测试与类型检查**

Run: `npm test -- tests/unit/settings-defaults.test.ts`
Expected: PASS。

Run: `npx tsc --noEmit -p tsconfig.web.json 2>&1 | head -40`
Expected: 剩余错误只来自尚未迁移的视图/组件（任务 14）与已删除的 `@shared/ipc` 引用；核心壳文件无错误。

---

## 任务 14：迁移剩余视图与对话框，清除渲染层 `window.api`

**Files:**
- Modify: `src/renderer/src/views/SettingsView.tsx`
- Modify: `src/renderer/src/views/TodayView.tsx`
- Modify: `src/renderer/src/views/AllTasksView.tsx`
- Modify: `src/renderer/src/views/CalendarView.tsx`
- Modify: `src/renderer/src/views/StatsView.tsx`
- Modify: `src/renderer/src/components/TaskEditDialog.tsx`
- Modify: `src/renderer/src/components/TaskTimer.tsx`
- Modify: `src/renderer/src/components/OccurrenceHistoryDialog.tsx`
- Modify: `src/renderer/src/components/calendar/DayPanel.tsx`
- 删除: `src/renderer/src/lib/ipc-error.ts`（确认无引用后）

**Interfaces:**
- Consumes: `api`、`ApiError`、`@shared/api-types`（`PreviewRequest`、`ExportResult` 等）。
- Produces: `rg -n "window\\.api|@shared/ipc" src/renderer/src src/shared` 无匹配（`src/shared/ipc.ts` 仍在但无渲染层引用）。

- [ ] **Step 1: 机械替换各文件**

对上述 9 个文件：

1. 在文件顶部加入 `import { api } from '@/lib/api';`（按项目排序风格放置）。
2. 把全部 `window.api.` 替换为 `api.`。
3. 如文件从 `@shared/ipc` 导入类型，改为从 `@shared/api-types` 导入（如新增 `ExportResult` 类型引用）。
4. 事件/回调中不存在需要异步订阅清理的残留（这些文件没有事件订阅；若有 `catch` 显示 `(e as Error)?.message` 保持可用，因为 `ApiError extends Error`）。

`SettingsView.tsx` 额外修改：
- 导入 `isMac` 与 `defaultHotkeysFor`（`@/lib/platform`）。
- 快捷键初始 state 改为：
  ```ts
  const [hotkeys, setHotkeys] = useState(() => defaultHotkeysFor(isMac));
  ```
- 其余 20 处调用（autostart、settings、notifySupported、notifyTest、openNotifySettings、dbPath、openDbFolder、exportData、exportLogs、ai.*、hotkey.*）直接替换为 `api.*`；保持“打开系统通知设置”按钮调用 `api.openNotifySettings()`。
- `saveKey` 成功后 toast 文案 `API Key 已加密保存` 保持不变。

`TaskEditDialog.tsx` 中 `api.todos.preview({ draft, todoId: state.todo?.id })` 和 `api.todos.update/create` 参数形状与旧 API 一致，无需改逻辑。

- [ ] **Step 2: 全量扫描与类型检查**

Run: `rg -n "window\\.api|@shared/ipc" src/renderer/src src/shared`
Expected: `src/shared/ipc.ts` 自身之外无匹配（该文件在任务 15 删除）。

Run: `npm run typecheck`
Expected: `typecheck:web` 与 `typecheck:node` 均通过（旧 Electron 代码尚未删除，仍可编译）。

Run: `npm test`
Expected: 现有 Vitest 全部通过（新增的 api-errors、settings-defaults 也通过）。

---

## 任务 15：清理 Electron 与切换包/构建工具链

**Files:**
- Modify: `package.json`
- Modify: `vitest.config.ts`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `src-tauri/capabilities/default.json`
- Modify: `.gitignore`
- Delete: `src/main/`（整个目录）
- Delete: `src/preload/`（整个目录）
- Delete: `src/shared/ipc.ts`
- Delete: `src/renderer/probe.html`、`src/renderer/src/probe.tsx`
- Delete: `src-tauri/src/probe.rs`
- Delete: `electron.vite.config.ts`、`electron-builder.yml`、`tsconfig.node.json`、`.npmrc`
- Delete: `scripts/`（`make-icon.mjs`、`make-mac-icons.mjs`）
- Delete: `build/`、`resources/`（图标已复制进 `src-tauri/icons/`：`icon.icns`、`icon.png`、`trayTemplate.png`、`trayTemplate@2x.png`）
- Delete: `tests/integration/` 整个目录
- Delete: `tests/unit/ai-key-store.test.ts`、`tests/unit/ai-settings.test.ts`、`tests/unit/ipc-envelope.test.ts`、`tests/unit/migrate-data-dir.test.ts`、`tests/unit/scheduler.test.ts`、`tests/unit/platform.test.ts`
- Modify: `tests/unit/ai-providers.test.ts`（import 从 `@main/services/ai-providers` 改为 `@shared/ai-providers`）

**Interfaces:**
- Produces 最终脚本与依赖：
  ```json
  "scripts": {
    "dev": "tauri dev",
    "dev:web": "vite",
    "build": "tauri build",
    "build:web": "vite build",
    "typecheck": "tsc --noEmit -p tsconfig.web.json",
    "test": "vitest run",
    "test:unit": "vitest run tests/unit"
  }
  ```
  `dependencies` 保留 `@fontsource-variable/ibm-plex-sans`、`@fontsource/ibm-plex-mono`、`@tauri-apps/api`、`class-variance-authority`、`clsx`、`cn`、`date-fns`、`lucide-react`、`radix-ui`、`react`、`react-day-picker`、`react-dom`、`sonner`、`tailwind-merge`。`devDependencies` 保留 `@tailwindcss/vite`、`@tauri-apps/cli`、`@types/node`、`@types/react`、`@types/react-dom`、`@vitejs/plugin-react`、`tailwindcss`、`tw-animate-css`、`typescript`、`vite`、`vitest`。删除 `better-sqlite3`、`electron`、`electron-builder`、`electron-log`、`electron-vite`、`@electron/rebuild`、`@types/better-sqlite3`、`png-to-ico`、`next-themes`（如无引用）与整块 `allowScripts`、`main` 字段（Tauri 不需要）、`postinstall`，以及 `typecheck:node`、`db:*`、`make-icon`、`icons:mac`、`build:win`、`build:mac`、`preview` 等旧脚本（仅保留上面 Interfaces 列出的 7 个脚本）。

- [ ] **Step 1: 确认图标已就位（任务 1 已复制）**

```bash
ls -l src-tauri/icons/icon.icns src-tauri/icons/icon.png \
      src-tauri/icons/trayTemplate.png 'src-tauri/icons/trayTemplate@2x.png'
```

四个文件都应存在；确认 `src-tauri/src/platform/macos/tray.rs` 中 `include_bytes!` 路径为 `../../../icons/trayTemplate.png`（从该文件目录上溯三级到 `src-tauri/`）且编译可用。

- [ ] **Step 2: 更新配置文件**

`package.json` 按 Interfaces 修改；`description` 改为 `"Done. - local-first todo app for macOS"`；`version` 改为 `"0.2.0"`，并同步修改 `src-tauri/Cargo.toml` 与 `src-tauri/tauri.conf.json` 的 `version` 为 `"0.2.0"`；删除 `.npmrc`、`postinstall`、`allowScripts`、`main` 与 Electron 专用脚本；运行 `npm install` 刷新 `package-lock.json`（不执行 git commit）。

`tsconfig.web.json` 保持 `include: ["src/renderer/src/**/*.ts", "src/renderer/src/**/*.tsx", "src/shared/**/*.ts"]`；`tsconfig.json` 可保留最小 paths 配置；删除 `tsconfig.node.json`。

`vitest.config.ts` 删除 `@main` alias，保留 `@shared`（`src/shared`）与 `@`（`src/renderer/src`）与现有 include。

`src-tauri/tauri.conf.json` 最终为：
- `app.windows: []`（不再有 `probe`）
- `app.security.csp: null`（CSP 由 Vite 生产构建 meta 注入）
- `build` 字段保持任务 1
- `bundle` 字段保持任务 1（`icon: ["icons/icon.icns"]`、macOS ad-hoc 配置）
- `version: "0.2.0"` 与 `package.json`、`src-tauri/Cargo.toml` 一致

`src-tauri/capabilities/default.json`：`windows` 只保留 `["main", "quickadd", "strip"]`，`permissions: ["core:event:default", "core:window:allow-start-dragging"]`。

`.gitignore` 增加 `src-tauri/target/`、`src-tauri/gen/`；保留 `node_modules/`、`dist/`、`out/`（可留作历史忽略，无影响）。

- [ ] **Step 3: 删除 Electron 与旧测试文件**

执行删除清单（使用 `rm -rf` 对具体路径，逐项核对不误删 `src/renderer` 与 `src/shared` 其余文件）：

```bash
rm -rf src/main src/preload scripts build resources tests/integration
rm -f src/shared/ipc.ts src/renderer/probe.html src/renderer/src/probe.tsx \
      src-tauri/src/probe.rs electron.vite.config.ts electron-builder.yml \
      tsconfig.node.json .npmrc \
      tests/unit/ai-key-store.test.ts tests/unit/ai-settings.test.ts \
      tests/unit/ipc-envelope.test.ts tests/unit/migrate-data-dir.test.ts \
      tests/unit/scheduler.test.ts tests/unit/platform.test.ts
```

修改 `tests/unit/ai-providers.test.ts` 的 import 为 `import { AI_PROVIDERS, resolveEndpoint, buildChatBody, SYSTEM_PROMPT } from '@shared/ai-providers';`。

确认 `tests/unit/renderer-platform.test.ts`、`duration`、`keyboard-nav`、`nlp-rules`、`parse-draft`、`recurrence`、`search`、`tags`、`api-errors`、`settings-defaults` 保留。

- [ ] **Step 4: 运行全套静态与单元验证**

Run: `npm install`
Expected: lockfile 更新成功，无 Electron 依赖。

Run: `npm run typecheck`
Expected: PASS（单一渲染层 tsconfig）。

Run: `npm test`
Expected: 保留的 Vitest 全部 PASS（无 integration 测试引用旧主进程）。

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: 全部 Rust 测试 PASS（无窗口/通知真实运行）。

Run: `npm run build:web`
Expected: 生成 `dist/index.html` 且带生产 CSP meta；无 probe 产物。

Run: `rg -n "window\\.api|@shared/ipc|electron|better-sqlite3" src package.json vitest.config.ts tsconfig.web.json`
Expected: 仅可能命中文档/注释/`package-lock` 历史字符串；`src/` 与运行配置中无 Electron 代码或依赖引用（逐条检查并清理误留）。

---

## 任务 16：CI、文档、打包与手动验收

**Files:**
- Modify: `.github/workflows/release.yml`
- Create: `README.md`（仓库当前无 README）
- Modify: `CHANGELOG.md`（在 `## v0.1.0 - 2026-12-06` 上方新增 `## v0.2.0 - 2026-12-16` 小节；不删除已有历史条目）
- Create/Modify: `docs/superpowers/plans/2026-12-16-tauri-migration-acceptance.md`（记录 §12.3 手动验收矩阵每项结果、命令输出摘要与已知限制；仅记录事实，不写占位）

**Interfaces:**
- Produces: macOS arm64 的 `src-tauri/target/release/bundle/macos/Done.app` 与 `.../dmg/Done_0.2.0_aarch64.dmg`，通过 `codesign --verify --deep --strict` 与 `lipo -archs` 检查。

- [ ] **Step 1: 重写发布工作流为仅 macOS arm64**

`.github/workflows/release.yml` 完整内容：

```yaml
name: Release

on:
  push:
    tags: ['v*']

permissions:
  contents: read

concurrency:
  group: release-${{ github.ref }}
  cancel-in-progress: false

jobs:
  build-mac:
    name: Build macOS (arm64)
    runs-on: macos-15
    timeout-minutes: 45
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: npm
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: aarch64-apple-darwin
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: "src-tauri -> target"
      - run: npm ci
      - run: npm run typecheck
      - run: npm test
      - run: cargo test --manifest-path src-tauri/Cargo.toml
      - run: npm run build -- --target aarch64-apple-darwin
      - name: Verify arm64 and ad-hoc signature
        run: |
          APP="src-tauri/target/aarch64-apple-darwin/release/bundle/macos/Done.app"
          test "$(lipo -archs "$APP/Contents/MacOS/Done")" = "arm64"
          codesign --verify --deep --strict "$APP"
      - uses: actions/upload-artifact@v4
        with:
          name: dmg
          path: src-tauri/target/aarch64-apple-darwin/release/bundle/dmg/*.dmg
          if-no-files-found: error

  release:
    name: Publish release
    needs: [build-mac]
    runs-on: ubuntu-latest
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: actions/download-artifact@v4
        with:
          path: dist
          merge-multiple: true
      - name: Create release
        env:
          GH_TOKEN: ${{ github.token }}
          TAG: ${{ github.ref_name }}
        run: |
          NOTES=$(awk -v tag="$TAG" '
            BEGIN { found = 0 }
            !found && index($0, "## " tag) == 1 { found = 1 }
            found && $0 ~ /^## / && index($0, "## " tag) != 1 { exit }
            found { print }
          ' CHANGELOG.md)
          if [ -z "$NOTES" ]; then
            echo "::error::CHANGELOG.md 里没有 $TAG 的小节"
            exit 1
          fi
          gh release create "$TAG" dist/* --title "Done. $TAG" --notes "$NOTES" --verify-tag
```

- [ ] **Step 2: 更新文档**

`README.md` 包含以下小节与事实（内容与实现保持一致）：

- 项目简介与功能列表（沿用现有产品描述，平台改为 macOS arm64，注明全新空数据库、不再兼容 Electron 旧数据目录）。
- 开发前置：macOS（Apple Silicon）、Node.js ≥ 22.12、Rust stable、Xcode Command Line Tools；`npm install`、`npm run dev`（Tauri dev）、`npm run dev:web`、`npm run typecheck`、`npm test`、`cargo test --manifest-path src-tauri/Cargo.toml`。
- 数据与日志位置：数据库 `~/Library/Application Support/com.done.todo/todo.db`；日志 `~/Library/Logs/com.done.todo/done.log`；旧 Electron 目录 `~/Library/Application Support/done/` 不再使用。
- API Key 安全说明：只存 macOS 钥匙串（service `com.done.todo`, account `ai_api_key`），不写入数据库/导出/日志；日志导出复制当前日志。
- 构建与签名：`npm run build` 产出 `.app` 与 `.dmg`，ad-hoc 签名，无公证，首次打开右键 → 打开；仅 macOS arm64。
- 提醒与系统权限：首次启动请求通知授权；权限被拒时设置页显示告警并可跳转系统设置。

`CHANGELOG.md` 在 `## v0.1.0 - 2026-12-06` 上方新增：

```markdown
## v0.2.0 - 2026-12-16

桌面端从 Electron 迁移到 Tauri 2，界面与功能保持不变。

### 变更

- **架构**：桌面端从 Electron 迁移到 Tauri 2，Rust 后端接管数据库、调度、通知、窗口、托盘、热键、自启动与 Keychain。
- **平台**：仅提供 macOS（Apple Silicon）构建，不再提供 Windows 安装包。
- **数据**：全新空数据库路径 `~/Library/Application Support/com.done.todo/todo.db`；不自动迁移 Electron 旧数据。
- **安全**：AI API Key 仅保存在 macOS Keychain，不写入数据库、导出或日志。
```

- [ ] **Step 3: 本地打包与签名校验**

Run: `npm run build`
Expected: 产出 `src-tauri/target/release/bundle/macos/Done.app` 与 `src-tauri/target/release/bundle/dmg/Done_0.2.0_aarch64.dmg`。

Run: `lipo -archs src-tauri/target/release/bundle/macos/Done.app/Contents/MacOS/Done`
Expected: 输出 `arm64`。

Run: `codesign --verify --deep --strict src-tauri/target/release/bundle/macos/Done.app`
Expected: 退出码 0。

Run: `hdiutil attach -nobrowse -readonly src-tauri/target/release/bundle/dmg/Done_0.2.0_aarch64.dmg`
Expected: 挂载卷内存在 `Done.app`。

Run: `codesign --verify --deep --strict "$(find /Volumes -maxdepth 2 -name 'Done.app' -path '*Done*' 2>/dev/null | head -1)"`
Expected: 退出码 0（验证挂载卷中的 `.app`）；随后 `hdiutil detach` 对应挂载卷。把 `.app` 复制到 `/Applications` 或临时目录后由 Finder 启动一次，确认 Gatekeeper 仅提示“无法验证开发者”而非“已损坏”，验收记录中写明结果。

- [ ] **Step 4: 执行手动验收矩阵（规格 §12.3）**

在启动验收前先检查 `~/Library/Application Support/com.done.todo`：若不存在则直接开始（全新空库）；若已存在用户测试数据，先将其备份移动到 `/tmp/done-acceptance-backup-<timestamp>` 再开始，验收结束后不覆盖用户真实数据。

逐项执行规格 §12.3 的 13 条矩阵，并记录到 `docs/superpowers/plans/2026-12-16-tauri-migration-acceptance.md`：

1. 首启创建新库（user_version=4）、旧目录未被读写、主窗视觉与红绿灯/拖拽正常。
2. 任务 CRUD、标签、重复、日期时间、优先级、今日/日历/全部任务/统计/历史、主题跨窗口同步。
3. 快添热键唤起、光标屏居中、IME、规则预览、Enter 创建、Cmd+Enter 预填编辑、Esc/失焦隐藏、AI 开关/Keychain 保存/尾 4 位/连接测试。
4. 长条收起/展开、拖拽/缩放、失焦收起、热键切换、重启几何恢复、屏外回落默认。
5. 托盘模板图标明暗、左键主窗、右键实时计数、暂停 1 小时弹框与静默、退出；Cmd+, 打开设置；Dock 点击恢复。
6. 三个默认全局热键可切换、设置修改立即生效、冲突提示且旧热键有效、重启保留。
7. 红按钮/Cmd+W 隐藏驻留、提醒继续、托盘/Dock/热键恢复、Cmd+Q 与托盘退出完全退出。
8. 1 分钟后提醒准点通知、多条过期汇总标题计数、点击通知显示主窗并定位、静音开关、拒绝通知权限时设置页告警与“打开系统通知设置”可用。
9. 开机自启开启/关闭真实 LaunchAgent 状态（含 `--hidden`）、重新登录后台静默启动、设置页回显一致。
10. 打开数据目录、导出 JSON（无 reminders/无 key）、导出日志、取消保存均正常。
11. 破坏 `todo.db` 后启动：警告对话框、`.corrupt.<ts>` 保留、新空库可用。
12. 单实例：已运行 `.app` 再次打开只唤起主窗。
13. 本地四条验证命令 + 打包校验全部通过；挂载 `.dmg` 校验内部 `.app` 的 `lipo` 与 `codesign`，从 `.dmg` 复制出的 `.app` 能启动，记录结果。

每项记录 `通过 / 发现的问题 / 修复后复验`。发现缺陷时先回到对应任务修复并重新运行相关 Rust/Vitest 测试与受影响验收项；全部通过后结束任务。

- [ ] **Step 5: 最终验证命令汇总**

Run: `npm run typecheck && npm test && cargo test --manifest-path src-tauri/Cargo.toml && npm run build`
Expected: 全部 PASS，生成最终 `.app` / `.dmg`。

Run: `git status --short`
Expected: 工作区仅包含本次迁移与既有 UI 重设计的文件变更；无构建产物被意外加入版本控制（`dist/`、`src-tauri/target/`、`src-tauri/gen/` 被忽略）。

