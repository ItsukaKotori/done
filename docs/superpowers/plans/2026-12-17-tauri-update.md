# Done. 版本更新能力实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 为 Done. 增加与 ItsukaComic 一致的半自动更新能力：检查 GitHub 最新 Release、应用内更新说明/更新日志、下载并 SHA-256 校验 dmg、Finder 中显示，手动替换安装。

**Architecture:** Rust `src-tauri/src/update/` 模块负责版本解析、`update-state.json` 持久化、GitHub Release 检查与流式下载校验；`commands/update.rs` 暴露 7 个命令并广播 `event:update-changed`。渲染层新增共享纯函数、`useUpdateStatus` hook、设置页「更新与关于」通栏卡片、侧栏设置提示点与 `ReleaseNotesDialog`。发布工作流改为产出固定名 `Done-mac-arm64.dmg` 与 `.sha256`。

**Tech Stack:** Tauri 2 + Rust（reqwest/rustls、sha2、chrono、tokio）、React 19 + TypeScript + Tailwind 4 + Radix Dialog、Vitest 5。

**Spec:** `docs/superpowers/specs/2026-12-17-tauri-update-design.md`

## Global Constraints

- 仅 macOS arm64；应用版本保持 `0.2.0`；不引入 `tauri-plugin-updater` 或新的前端依赖。
- 固定资产名：`Done-mac-arm64.dmg`、`Done-mac-arm64.dmg.sha256`（校验文件内为裸文件名）；更新只接受 `https://github.com/ItsukaKotori/done/` 资产与页面。
- 更新语义：启动 5 秒后自动检查（仅发布包）、最多每 24 小时一次、默认开启可关闭；手动检查不受节流；先提示后下载；SHA-256 校验通过才改名为 `~/Downloads/Done-<tag>-mac-arm64.dmg` 并 reveal；不自动安装；支持取消。
- 错误/状态文案：`无法连接 GitHub 检查更新`、`GitHub 返回 HTTP <code>`、`GitHub 返回的数据无法解析`、`最新 Release 不是正式版本`、`Release 版本号无法解析`、`GitHub 返回的数据不完整`、`最新 Release 缺少更新文件`、`更新文件下载失败`、`更新文件校验失败`、`更新文件校验信息无效`、`更新文件已失效，请重新检查更新`、`当前没有可下载的更新`、`更新服务暂时不可用`。
- 只访问 GitHub Release API/资产，不上传本地数据、Keychain key 或用户标识；校验值只留内存；Release 正文截断 20000 字符；`update-state.json` 损坏改名 `.corrupt-<ms>`。
- 本次实施**不执行 `git commit` / `git push`**、不打 tag、不发布 Release。
- 每次改动后运行相关测试；最终命令：`npm run typecheck && npm test && cargo test --manifest-path src-tauri/Cargo.toml && npm run build`。

---

### Task 1: 共享更新类型与纯函数

**Files:**
- Create: `src/shared/update.ts`
- Create: `tests/unit/update.test.ts`

**Interfaces:**
- Produces: `UpdatePhase`、`UpdateRelease`、`UpdateDownloadProgress`、`UpdateDownloaded`、`UpdateStatus`、`MAX_RELEASE_NOTES_LENGTH`、`parseVersion`、`compareVersions`、`isNewerVersion`、`parseChecksum`、`isHttpsUrl`。

- [ ] **Step 1: 写失败测试**（移植 ItsukaComic `tests/update.test.ts`，将示例名改为 `Done.` / `Done-mac-arm64.dmg`，保持 5 组断言：版本解析、比较、校验值、https、status 类型）。
- [ ] **Step 2: 运行 `npx vitest run tests/unit/update.test.ts`**，预期因模块不存在失败。
- [ ] **Step 3: 实现 `src/shared/update.ts`**：`VERSION_PATTERN = /^v?(\d+)\.(\d+)\.(\d+)(?:[-+].*)?$/`；`parseVersion` 返回 `[number, number, number] | null`；`compareVersions` 任一方无法解析返回 0；`isNewerVersion(current, latest) = compareVersions(latest, current) > 0`；`parseChecksum` 取第一段 64 位十六进制并小写；`isHttpsUrl` 只接受可解析的 `https:` 且有 hostname 的字符串；类型与 Spec §3.4 一致。
- [ ] **Step 4: 运行测试通过。**
- [ ] **Step 5: 检查点**（不提交）：`npm run typecheck` 无错误。

### Task 2: Release 正文 Markdown 子集解析器

**Files:**
- Create: `src/shared/releaseNotes.ts`
- Create: `tests/unit/release-notes.test.ts`

**Interfaces:**
- Produces: `NoteInline`、`NoteBlock`、`parseNoteInline(text: string): NoteInline[]`、`parseReleaseNotes(markdown: string): NoteBlock[]`。

- [ ] **Step 1: 写失败测试**（移植 ItsukaComic `tests/releaseNotes.test.ts`：行内强/代码/未闭合、标题/段落/引用/无序列表、连续行合并、有序列表、围栏代码块、四个 `#` 与原始 HTML 当文本、CRLF/空输入；代码块示例改为 `xattr -dr com.apple.quarantine /Applications/Done.app`）。
- [ ] **Step 2: 运行 `npx vitest run tests/unit/release-notes.test.ts`**，预期失败。
- [ ] **Step 3: 移植 ItsukaComic `src/shared/releaseNotes.ts`**（不改逻辑：`HEADING_PATTERN = /^(#{1,3})[ \t]+(.+?)[ \t]*#*[ \t]*$/`、`QUOTE_PATTERN`、`UNORDERED_ITEM_PATTERN`、`ORDERED_ITEM_PATTERN`，行内 `**strong**` 与 `` `code` `` 不嵌套，未闭合按普通文本）。
- [ ] **Step 4: 运行测试通过。**

### Task 3: Rust 版本解析与状态存储

**Files:**
- Create: `src-tauri/src/update/mod.rs`、`src-tauri/src/update/version.rs`、`src-tauri/src/update/state.rs`
- Modify: `src-tauri/src/lib.rs`（`pub mod update;`）
- Test: `src-tauri/tests/update_state.rs`

**Interfaces:**
- Produces:
  - `version.rs`：`MAX_RELEASE_NOTES_LENGTH: usize = 20_000`、`parse_version(&str) -> Option<[u64; 3]>`、`compare_versions(&str, &str) -> i32`、`is_newer_version(&str, &str) -> bool`、`parse_checksum(&str) -> Option<String>`、`is_repo_asset_url(&str) -> bool`（https、host `github.com`、无端口/凭据、path 以 `/ItsukaKotori/done/` 开头）、`is_https_url(&str) -> bool`。
  - `state.rs`：`UpdateRelease { version, tag, name, release_url, published_at, asset_name, checksum_name, notes }`、`CachedUpdate { ..UpdateRelease 字段, zip_url, sha256_url }`、`UpdateStateFile { version: u32, auto_check: bool, last_check_at: Option<String>, latest: Option<CachedUpdate> }`（默认 version 1 / auto_check true / None）、`UpdateStateStore::{new, get, set_auto_check, record_check, flush}`；类型均 `#[serde(rename_all = "camelCase")]`。
  - `mod.rs` 导出 service/state/transport/version 及常用类型。
- [ ] **Step 1: 写失败测试 `update_state.rs`**：
  - `version_helpers_match_ts_behavior`（`v0.3.1`、`0.10.0`、`v0.3` 拒绝、后缀忽略、比较、`parse_checksum` 大小写/无 hash）；
  - `repo_url_whitelist_rejects_other_hosts_and_repos`（github.com/ItsukaKotori/done 通过；evil.example、http、其他 repo、带端口/凭据拒绝；`is_https_url`）；
  - `state_defaults_and_persistence`（默认 autoCheck true；`set_auto_check(false)` 落盘；`record_check` 写 latest+lastCheckAt 并可重读）；
  - `corrupt_state_is_renamed_and_reset`（非法 JSON、version=2 都改名为 `update-state.json.corrupt-*` 且默认状态）；
  - `invalid_cached_release_is_dropped`（外部 URL 或缺少字段的 latest 重载后为 None）；
  - `notes_are_truncated`（record_check 超 20000 字符截断）。
- [ ] **Step 2: 运行 `cargo test --manifest-path src-tauri/Cargo.toml --test update_state`**，预期编译失败。
- [ ] **Step 3: 实现 `version.rs` 与 `state.rs`**：
  - `parse_version` 去前缀 `v`、截断 `-`/`+` 后缀、严格三段全数字；
  - `UpdateStateStore` 用 `Mutex<UpdateStateFile>` + flush 锁，先写 `<state>.tmp` 再 `rename`；`load` 失败/非对象/version≠1 → `rename` 到 `<state>.corrupt-<now_millis>`；`sanitize_value` 校验 11 个必需字段非空（含 `zipUrl`/`sha256Url`）及 4 个 URL 字段（`releaseUrl`/`zipUrl`/`sha256Url` 用 `is_repo_asset_url`，注意 Spec 的 URL_FIELDS 为 `releaseUrl, zipUrl, sha256Url`，其余字段非空），notes 截断；时间戳用 `crate::db::now_ms()`。
  - `mod.rs` 暂只声明 `pub mod state; pub mod version;`（后续任务补全）。
- [ ] **Step 4: 运行测试通过。**

### Task 4: 传输层、Release 解析与检查状态机

**Files:**
- Create: `src-tauri/src/update/transport.rs`、`src-tauri/src/update/service.rs`
- Modify: `src-tauri/src/update/mod.rs`、`src-tauri/Cargo.toml`（加 `sha2 = "0.10"`）
- Test: `src-tauri/tests/update_check.rs`

**Interfaces:**
- Produces:
  - `transport.rs`：`BoxFuture<'a, T>`、`CancelToken::{new, cancel, is_cancelled, cancelled}`、`DownloadError { cancelled, status: Option<u16>, message }`、`trait UpdateTransport { fetch_json, fetch_text, download }`、`ReqwestTransport::new(current_version) -> Result<Self, String>`。
  - `service.rs`：`UpdatePhase`（serde kebab-case）、`UpdateDownloadProgress { file_name, received, total }`、`UpdateDownloaded { tag, path }`、`UpdateStatus { phase, current_version, auto_check, latest, download, downloaded, error }`（空可选字段 skip）、`UpdateOptions`、`UpdateService::{new, get_status, set_on_change, set_auto_check, check, download, cancel_download, downloaded_path, latest_release_url}`、`parse_release(&Value) -> Result<ReleaseInfo, String>`，其中 `ReleaseInfo { version, tag, name, release_url, published_at, notes, zip_url: Option<String>, sha256_url: Option<String> }` 且 `into_cached()` 在两个固定名资产 URL 均存在时返回 `CachedUpdate`，否则 `Err("最新 Release 缺少更新文件")`。
- [ ] **Step 1: 写失败测试 `update_check.rs`**（FakeTransport 支持 json 队列 + 5ms 延迟 + json_calls 计数、Fake now = 1_700_000_000_000，Done 资产名）：
  - `check_reports_newer_release_as_available`（phase Available、latest.tag/notes、state lastCheckAt `2023-11-14T22:13:20.000Z`、latest 落盘）；
  - `check_ignores_non_newer_and_records_up_to_date`（v0.1.0 或 v0.5.1 → UpToDate、latest None）；
  - `legacy_latest_without_fixed_assets_is_up_to_date`（tag v0.1.0，assets 仅 `Done-0.1.0-arm64.dmg` → UpToDate、无错误）；
  - `newer_release_missing_fixed_assets_is_error`（v0.7.0 但 assets 空 → Error + `最新 Release 缺少更新文件`）；
  - `check_rejects_prerelease_bad_tag_and_external_urls`（`parse_release` 错误文案；外部 `browser_download_url` 导致 into_cached 缺资产错误；`check` 对 prerelease → Error `最新 Release 不是正式版本`）；
  - `auto_check_is_throttled_and_respects_toggle`（21:13:20 的记录 → 24h 内 auto 不发请求、手动发；关闭 auto 后新 service 仍不发）；
  - `auto_check_skips_unpackaged`（packaged=false auto → Idle 0 次；手动仍 Available）；
  - `concurrent_checks_share_one_fetch`（tokio::join! 两次 check → json_calls=1）；
  - `check_failure_sets_error_phase_and_does_not_record_time`；
  - `idle_status_omits_empty_optional_fields`（serde_json 无 latest/download/downloaded/error 键）；
  - `cached_newer_release_restores_available_on_startup`（预写 state latest v0.7.0 → `new().get_status()` phase Available）。
- [ ] **Step 2: 运行测试失败。**
- [ ] **Step 3: 实现 `transport.rs`（移植 ItsukaComic：reqwest rustls、15s connect、60s read、仅 https 重定向、UA `Done/<version>`、`fetch_json` 带 `Accept: application/vnd.github+json`、`fetch_text` 404→Ok(None)、`download` 用 `response.chunk()` 写 `.part` 并调用 progress）与 `service.rs` 的检查部分：**
  - `parse_release` 先解析元数据（draft/prerelease、tag、html_url 仓库校验、published_at、name fallback tag、body 截断）与可选资产 `find_asset_url(assets, DMG_ASSET_NAME)` / `SHA256_ASSET_NAME`；不因缺资产直接失败。
  - `check(auto)`：并发去重（watch 通道）、自动节流（`packaged && auto_check && !checked_recently`，年龄 `(0..DAY_MS).contains(&age)`）、`fetch_json(release_api_url)` → `parse_release`；若 `is_newer_version(current, &info.version)` 则 `info.into_cached()?`（缺资产错误走 Err），设置 Available（保留同 tag downloaded → Downloaded）、record_check；否则 UpToDate、清空 latest/downloaded、record_check(None)；失败保留 `completed_phase()` + error，不写 lastCheckAt；emit 订阅者。
  - `download`/`cancel_download` 本任务先提供可编译占位 `todo!()` 之前先在本任务实现完整下载（或 Task 5 实现；为避免运行时空洞，本任务即按 Task 5 方式实现完整）。Spec 要求行为不变。
- [ ] **Step 4: 运行 `cargo test --manifest-path src-tauri/Cargo.toml --test update_check` 通过。**

### Task 5: 下载、校验、取消与失效刷新

**Files:**
- Modify: `src-tauri/src/update/service.rs`
- Test: `src-tauri/tests/update_download.rs`

**Interfaces:**
- Consumes: Task 4 的 `UpdateService`、`UpdateTransport`、`CancelToken`、`parse_checksum`。
- Produces: `download()` 状态机（目标 `Done-<safe_tag>-mac-arm64.dmg`、`.part`、碰撞后缀、校验失败/取消清理、404 刷新一次、`cleanup_stale_parts`、`hash_file`）。

- [ ] **Step 1: 写失败测试 `update_download.rs`**（FakeTransport 可编程 text/download 响应、写入字节并在下载中回报进度）：
  - `downloads_verifies_and_renames`（sha256 匹配 → phase Downloaded、文件存在且内容正确、无 `.part`、state 记录）；
  - `rejects_checksum_mismatch_and_removes_part`（phase Available + error `更新文件校验失败`、无 dmg/part）；
  - `cancel_stops_download_and_cleans_up`（download future 未完成时取消 → Available、无 part、error None）；
  - `refreshes_once_when_checksum_is_404`（第一次 fetch_text None → fetch_json 新 tag → 下载新目标成功）；
  - `stale_twice_errors_with_release_url`（二次 404 → error `更新文件已失效，请重新检查更新`、latest_release_url 仍返回 URL）；
  - `download_404_refreshes_once_and_downloads_new_asset`；
  - `collision_uses_suffix`（目标已存在 → `-2`）；
  - `startup_removes_old_part_files`（保留非 part 文件）；
  - `progress_is_throttled_and_final_progress_emitted`（fake now 推进验证 200ms 节流 + 最终 received=total 广播）。
- [ ] **Step 2: 运行测试失败。**
- [ ] **Step 3: 实现 `run_download`、`refresh_for_download`、`refresh_latest`、`fetch_checksum`、`publish_progress`、`finish_failure/finish_cancelled/finish_stale`、`resolve_download_target`、`part_path`、`cleanup_stale_parts`（匹配 `Done-*.dmg.part`）、`hash_file`（64KB 缓冲、取消检查、sha2 `Sha256`）；`download()` 与 `new()` 中调用 `cleanup_stale_parts`。**
- [ ] **Step 4: 运行 `cargo test --manifest-path src-tauri/Cargo.toml --test update_download` 与 `--test update_check` 均通过。**

### Task 6: 命令层、AppState 与启动接入

**Files:**
- Create: `src-tauri/src/commands/update.rs`
- Modify: `src-tauri/src/commands/mod.rs`、`src-tauri/src/state.rs`、`src-tauri/src/lib.rs`
- Test: `src-tauri/tests/update_commands.rs`

**Interfaces:**
- Produces: `commands/update.rs` 的 7 个命令（`update_get_status`、`update_check`、`update_download`、`update_cancel_download`、`update_set_auto_check`、`update_open_release`、`update_show_downloaded`）与辅助函数 `get_update_status_with`、`check_for_updates_with`、`download_update_with`、`cancel_update_download_with`、`set_auto_check_updates_with`、`current_version`、`release_url_for`、`is_release_url_allowed`、`reveal_target_for`、`should_reveal`、`stale_release_url`、`service_for_data_dir(data_dir, downloads_dir, version)`。
- AppState：`pub update: Arc<UpdateService>`。
- lib.rs：注册命令、构造 service、`set_on_change` → `app.emit("event:update-changed", status)`、spawn 延迟 5s `check(true)`、`RunEvent::Exit` 取消下载。
- [ ] **Step 1: 写失败测试 `update_commands.rs`**（只测无 AppHandle 辅助函数）：
  - `release_url_for_defaults_and_prefers_latest`；
  - `release_url_whitelist`（接受 `https://github.com/ItsukaKotori/done/releases`，拒绝其他仓库/主机/http）；
  - `should_reveal_only_on_transition_to_downloaded`；
  - `stale_release_url_only_for_stale_error_and_allowed_url`；
  - `reveal_target_for_returns_downloaded_path_only`（通过 FakeTransport 下载成功后检查）。
- [ ] **Step 2: 运行测试失败。**
- [ ] **Step 3: 实现 `commands/update.rs`**：
  - `current_version()`：debug 时读 `DONE_UPDATE_CURRENT_VERSION` 非空覆盖，否则 `package_version()`（内部用 `crate::APP_VERSION` 或由 `service_for_data_dir` 传入；提供 `package_version()` 读取 `env!("CARGO_PKG_VERSION")`）；
  - `service_for_data_dir(data_dir: &Path, downloads_dir: PathBuf, version: String) -> Arc<UpdateService>`：`repo: ("ItsukaKotori", "done")`、`packaged: !cfg!(debug_assertions)`、`now: Arc::new(db::now_ms)`、`ReqwestTransport::new(&version)`；
  - 命令返回 `AppResult<UpdateStatus>` / `AppResult<()>`，`update_download` 在 `should_reveal` 时 `app.opener().reveal_item_in_dir(path)`（`tauri_plugin_opener::OpenerExt`），`stale_release_url` 时 `app.opener().open_url(url, None::<&str>)`；`update_open_release` 校验白名单后 `open_url`；`update_show_downloaded` 仅 reveal `downloaded_path()`。
  - `state.rs` 增加字段；`lib.rs` 在 `app.manage(state)` 前创建 service（下载目录 `app.path().download_dir().ok()` → `$HOME/Downloads` → `temp_dir()`），注册回调与命令，启动 spawn 5 秒延迟自动检查，Exit 时 `cancel_download()`。
- [ ] **Step 4: 运行 `cargo test --manifest-path src-tauri/Cargo.toml` 全量通过。**

### Task 7: 渲染层 API、hook、更新卡片、提示点与更新说明对话框

**Files:**
- Modify: `src/renderer/src/lib/api.ts`、`src/renderer/src/views/MainShell.tsx`、`src/renderer/src/components/Sidebar.tsx`、`src/renderer/src/views/SettingsView.tsx`、`src/renderer/src/index.css`
- Create: `src/renderer/src/lib/useUpdateStatus.ts`、`src/renderer/src/components/ReleaseNotesDialog.tsx`

**Interfaces:**
- Consumes: `@shared/update`、`@shared/releaseNotes`、`api.update`、`api.onUpdateChanged`、现有 `@/components/ui/dialog`。
- Produces: `useUpdateStatus(): UpdateController { status, autoCheckPending, check, download, cancel, setAutoCheck, openRelease, showDownload }`；`Sidebar` 新 prop `hasUpdate: boolean`；`SettingsView` 新 prop `update: UpdateController`；`ReleaseNotesDialog` props `{ open, onOpenChange, title, description?, blocks, footer?: ReactNode }`。

- [ ] **Step 1: 实现 api.ts**：`Api` 与 `api` 增加 `update: { getStatus, check, download, cancelDownload, setAutoCheck, openRelease, showDownloaded }` 与 `onUpdateChanged(cb)`（`listenEvent<UpdateStatus>('event:update-changed', cb)`）。
- [ ] **Step 2: 实现 `useUpdateStatus.ts`**：卸载保护、先订阅后拉取 `getUpdateStatus`（广播先到不覆盖）、错误转 `{ ...previous, phase: 'error', error: '更新服务暂时不可用', download: undefined }`。
- [ ] **Step 3: 实现 `ReleaseNotesDialog.tsx`**：使用现有 `Dialog`/`DialogContent`/`DialogHeader`/`DialogTitle`/`DialogDescription`（按 Done. 现有组件 API 适配），按 `NoteBlock` 渲染标题（h3/h4）、段落、引用、列表、`pre` 代码块与行内 strong/code；内容区可滚动 `max-h-[60vh] overflow-y-auto`；底部 footer 插槽。
- [ ] **Step 4: 接入 MainShell/Sidebar/SettingsView**：
  - MainShell：`const update = useUpdateStatus();` → `<Sidebar hasUpdate={update.status?.phase === 'available'} ... />`、`<SettingsView update={update} />`。
  - Sidebar：设置按钮 `aria-label={hasUpdate ? '设置，有新版本可用' : undefined}`，`hasUpdate` 时图标右侧显示 `<span className="ms-auto size-1.5 rounded-full bg-primary" aria-hidden="true" />`。
  - SettingsView：末尾新增 `SettingsCard className="settings-update" eyebrow="UPDATES" title="更新与关于" icon={<RefreshCw .../>} action={<button ...>更新日志</button>}`；内容按 Spec §3.4 全部状态与按钮实现；`import changelogText from '../../../../CHANGELOG.md?raw'` + `useMemo(() => parseReleaseNotes(changelogText), [])`；`notesView: 'release' | 'changelog' | null` 驱动 `ReleaseNotesDialog`，footer 按钮调用 `update.openRelease()`；关于行显示版本与「检查与下载更新会访问 GitHub，不上传本地数据」。
  - index.css：`.settings-update { grid-column: 1 / -1; }`（放在 `.settings-layout` 相关样式中）。
- [ ] **Step 5: 运行 `npm run typecheck && npm test` 通过。**
- [ ] **Step 6: `npm run build:web` 验证 `CHANGELOG.md?raw` 可被 Vite 打包。**

### Task 8: 发布流程、文档、最终验证与验收记录

**Files:**
- Modify: `.github/workflows/release.yml`、`README.md`、`CHANGELOG.md`
- Create: `docs/superpowers/plans/2026-12-17-tauri-update-acceptance.md`

- [ ] **Step 1: 更新 `.github/workflows/release.yml`**：
  - `build-mac` 在 `startsWith(github.ref, 'refs/tags/v')` 时用 node 校验 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 版本等于 `$GITHUB_REF_NAME` 去掉 `v`；
  - 构建校验后：`mkdir -p dist`，`cp "src-tauri/target/aarch64-apple-darwin/release/bundle/dmg/Done_${GITHUB_REF_NAME#v}_aarch64.dmg" dist/Done-mac-arm64.dmg`，`(cd dist && shasum -a 256 Done-mac-arm64.dmg > Done-mac-arm64.dmg.sha256)`（或更稳妥地用 node 从 package.json 读版本）；上传 artifact `dmg` 路径 `dist/Done-mac-arm64.dmg` 与 `dist/Done-mac-arm64.dmg.sha256`；
  - `release` 任务 `gh release create "$TAG" dist/Done-mac-arm64.dmg dist/Done-mac-arm64.dmg.sha256 --title "Done. $TAG" --notes "$NOTES" --verify-tag`。
  - 用 Ruby YAML 解析校验工作流语法；`bash -n` 校验内联脚本。
- [ ] **Step 2: 更新 README（新增「更新」小节、数据与日志增加 `update-state.json`、隐私说明只访问 GitHub）与 CHANGELOG v0.2.0（新增条目）。**
- [ ] **Step 3: 运行最终验证命令** `npm run typecheck && npm test && cargo test --manifest-path src-tauri/Cargo.toml && npm run build`，记录退出码、TS/Rust 测试数、产物大小。
- [ ] **Step 4: 打包后手工冒烟**（全新数据目录、`Done.app`）：
  - 启动后打开设置：出现「更新与关于」卡片与当前版本 `v0.2.0`；
  - 点击「检查更新」：对真实 GitHub 最新 v0.1.0（旧资产）显示「当前已是最新版本」，无错误 toast；
  - 关闭「启动时检查更新」→ `update-state.json` 中 `autoCheck=false`；再打开 → true；
  - 点击「更新日志」：对话框渲染 CHANGELOG（含 `v0.2.0` 标题）；关闭正常；
  - 侧栏「设置」无更新时不显示圆点；
  - 退出后清理验收产生的 `~/Library/Application Support/com.done.todo`（含 `update-state.json`）、日志、缓存/偏好设置；不改旧 Electron 目录。
  - 注：受仓库当前最新 Release 为 v0.1.0 限制，「发现新版本 → 下载 → 校验 → Finder」真实界面路径无法触发，由 Rust 集成测试覆盖并在验收文档注明。
- [ ] **Step 5: 写 `docs/superpowers/plans/2026-12-17-tauri-update-acceptance.md`**：逐项记录 Spec §5 结果（通过/限制/修复复验）、最终验证命令输出摘要、手工冒烟事实、清理状态。
- [ ] **Step 6: 检查 `git status --short`**：仅新增/修改本功能相关文件与既有改动；无构建产物入库；不提交/不推送。
