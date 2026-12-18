# Done. 版本更新能力设计（对齐 ItsukaComic）

- 日期：2026-12-17
- 状态：已与用户确认，按「完整对齐 ItsukaComic」实施
- 参考实现：`/Users/itsuka/CodeSpace/ItsukaComic` 的 `src-tauri/src/update/*`、`src-tauri/src/commands/update.rs`、`src/renderer/src/lib/useUpdateStatus.ts`、`src/shared/update.ts`、`src/shared/releaseNotes.ts`、`src/renderer/src/components/ReleaseNotesDialog.tsx`、`.github/workflows/build.yml`
- 适用范围：macOS arm64，Tauri 2 桌面端；在现有 Tauri 迁移工作区（分支 `ItsukaKotori/feat-ui-redesign`）上增量实现，不提交、不推送、不打 tag、不发布 Release。

## 1. 目标与非目标

### 目标

- 与 ItsukaComic 一致的半自动更新体验：
  1. 应用启动 5 秒后自动检查 GitHub 最新 Release（仅发布包；最多每 24 小时一次；默认开启，可在设置关闭）。
  2. 设置页「更新与关于」卡片支持手动「检查更新」，有新版本时侧栏「设置」显示小圆点。
  3. 发现新版本先提示、不自动下载；可在应用内查看「更新内容」（Release 正文）与「更新日志」（内置 `CHANGELOG.md`）。
  4. 点击「下载更新」下载 `Done-mac-arm64.dmg` 与 `Done-mac-arm64.dmg.sha256`（校验文本只留内存），流式进度，SHA-256 校验通过后保存到 `~/Downloads/Done-<tag>-mac-arm64.dmg` 并在 Finder 中显示。
  5. 不自动安装：界面提示用户退出 Done.，打开 dmg 把 Done 拖入「应用程序」替换旧版本。
  6. 支持取消下载、失败提示与重试、下载目录残留 `.part` 清理、资产失效时刷新 Release 一次。
- 发布流程产出更新所需的固定资产名与校验文件，并在打 tag 时校验版本一致。

### 非目标

- 不引入 `tauri-plugin-updater`、自动安装、自动重启或增量更新。
- 不做静默下载、后台自动安装。
- 不修改应用签名/公证策略（仍为 ad-hoc 签名）。
- 不发布新 Release，不修改已有 GitHub Release `v0.1.0` 的资产。

## 2. 行为规格

### 2.1 版本与 Release 解析

- 版本号：`v?MAJOR.MINOR.PATCH[-|+suffix]`；比较按三段数字；无法解析时视为相等（与 TS 纯函数一致）。
- 请求：`GET https://api.github.com/repos/ItsukaKotori/done/releases/latest`，`Accept: application/vnd.github+json`，`User-Agent: Done/<version>`；不带 token。
- 拒绝 `draft`/`prerelease` 为 `最新 Release 不是正式版本`；tag 无法解析为 `Release 版本号无法解析`；非对象或字段缺失为 `GitHub 返回的数据无法解析` / `GitHub 返回的数据不完整`。
- `html_url`、资产的 `browser_download_url` 必须是 `https://github.com/ItsukaKotori/done/` 下的 URL（无端口、无用户名密码）；否则视为无效。
- Release 正文截断到 20000 字符。
- **旧 Release 兼容**：先比较版本；最新版本不高于当前版本时直接进入 `up-to-date`，不要求存在固定名资产（当前 GitHub 最新 Release 为旧版 `v0.1.0`，资产名为 `Done-0.1.0-arm64.dmg`，当时不显示错误）。仅当版本更新时才要求同时存在 `Done-mac-arm64.dmg` 与 `Done-mac-arm64.dmg.sha256`，缺失则报 `最新 Release 缺少更新文件`。
- 下载目标文件名：`Done-<safe_tag>-mac-arm64.dmg`；`safe_tag` 仅保留 ASCII 字母数字与 `.` `_` `-`，其余替换为 `-`；目标已存在时依次使用 `-2`、`-3` 后缀。

### 2.2 检查更新与状态机

- `UpdatePhase`（kebab-case）：`idle` / `checking` / `up-to-date` / `available` / `downloading` / `downloaded` / `error`。
- `UpdateStatus`（camelCase）：`phase`、`currentVersion`、`autoCheck`、可选 `latest`（`UpdateRelease`）、`download`（`{ fileName, received, total }`）、`downloaded`（`{ tag, path }`）、`error`；空的可选字段不序列化。
- 手动 `check(false)` 始终发起请求（打包与否均可）；同一时刻只允许一次请求，并发调用共享结果。
- 自动 `check(true)` 仅在 `packaged == true`、`autoCheck == true`、上次成功检查距今不在 `[0, 24h)` 时发起；否则直接返回当前状态。
- 成功检查后清零错误；有新版本时保存 `latest`（若缓存的 `downloaded.tag` 与新 tag 不同则清除 `downloaded`），否则清除 `latest`/`downloaded` 并进入 `up-to-date`。失败时保留已完成状态（`downloaded` / `available` / `error`）并写入 `error`，不更新 `lastCheckAt`。
- 启动时从 `update-state.json` 恢复：缓存的 `latest` 若比当前版本新则进入 `available`（不自动下载）；否则若有 `lastCheckAt` 进入 `up-to-date`；否则 `idle`。
- 下载进行中时检查请求直接返回当前状态（不去重等待下载结束）。

### 2.3 下载、校验与取消

- 仅在 `latest` 存在且 `downloaded.tag != latest.tag` 时可下载；否则返回当前状态（无可下载更新时 `error = 当前没有可下载的更新`）。
- 先取 `.sha256` 文本并解析首个 64 位十六进制摘要（小写）；无有效摘要 → `更新文件校验信息无效`；HTTP 404 → 尝试刷新 Release 一次。
- 流式下载到 `<target>.part`；进度更新最多每 200ms 广播一次；结束时补发最终进度再哈希。
- 下载失败文案：网络/IO → `更新文件下载失败`；HTTP 非 2xx → `GitHub 返回 HTTP <code>`（404 为 `更新文件已失效，请重新检查更新`）。
- 收到取消：删除 `.part`、清除 `download` 与 `error`、回到 `downloaded` / `available` / `error`（`completed_phase`）。
- 校验：对 `.part` 计算 SHA-256，与摘要不一致 → `更新文件校验失败` 并删除 `.part`。
- 校验通过后 `rename(.part, target)`，设置 `downloaded = { tag, path }`、`phase = downloaded`、`download = null`、`error = null`，更新状态文件。
- 下载/校验请求遇到 404：刷新最新 Release 一次（若 tag 变化则切换到新的目标文件名并重置进度、重新取校验值）；第二次 404 → `更新文件已失效，请重新检查更新`，由命令层打开 Release 页面。
- 启动时清理下载目录中 `Done-*.dmg.part` 残留（尽力而为）。
- 命令 `update_download` 在状态从非 `downloaded` 变为 `downloaded` 时用 `tauri_plugin_opener` 在 Finder 中显示文件；若错误为 `更新文件已失效，请重新检查更新` 则打开允许的 Release 页面。

### 2.4 事件与持久化

- 状态每次变化通过 `event:update-changed` 广播完整 `UpdateStatus`（`app.emit`）。
- 状态文件：`<data_dir>/update-state.json`：
  ```json
  { "version": 1, "autoCheck": true, "lastCheckAt": "2026-12-17T..Z", "latest": { ...CachedUpdate } }
  ```
  `CachedUpdate` 含 `version/tag/name/releaseUrl/publishedAt/assetName/checksumName/notes/zipUrl/sha256Url`。
- 写入先写 `.tmp` 再原子 `rename`；无法解析、非对象或 `version != 1` 时将文件改名为 `update-state.json.corrupt-<ms>` 并使用默认状态；加载时对 `latest` 做完整字段与非空 + URL 白名单校验，不合法则丢弃 `latest`。
- 时间使用 `lastCheckAt` ISO 8601 UTC 毫秒格式（如 `2026-12-17T14:31:26.123Z`），由注入时钟生成。

## 3. 架构与接口

### 3.1 Rust 模块

```
src-tauri/src/update/
  mod.rs        # 导出
  version.rs    # parse_version / compare_versions / is_newer_version / parse_checksum / is_repo_asset_url / is_https_url
  state.rs      # UpdateRelease / CachedUpdate / UpdateStateFile / UpdateStateStore
  transport.rs  # BoxFuture / CancelToken / DownloadError / UpdateTransport / ReqwestTransport
  service.rs    # UpdateOptions / UpdatePhase / UpdateStatus / UpdateService / parse_release
src-tauri/src/commands/update.rs
```

- `UpdateOptions` 字段：`current_version: String`、`state_path: PathBuf`、`downloads_dir: PathBuf`、`repo: (String, String)`（`("ItsukaKotori", "done")`）、`packaged: bool`、`now: Arc<dyn Fn() -> i64 + Send + Sync>`、`transport: Arc<dyn UpdateTransport>`。
- `UpdateTransport`：`fetch_json(&str) -> BoxFuture<Result<Value, String>>`、`fetch_text(&str) -> BoxFuture<Result<Option<String>, String>>`（404 → `Ok(None)`）、`download(url, part, CancelToken, progress)`。
- `ReqwestTransport`：rustls；连接超时 15s、读取超时 60s；仅允许跟随 https 重定向；`User-Agent: Done/<version>`；JSON 请求失败文案 `无法连接 GitHub 检查更新` / `GitHub 返回 HTTP <code>` / `GitHub 返回的数据无法解析`；404 检查更新文案为 `GitHub 返回 HTTP 404`。
- `UpdateService` 线程安全（`Arc` 放入 `AppState`），方法：`new`、`get_status`、`set_on_change`、`set_auto_check`、`check(auto)`、`download`、`cancel_download`、`downloaded_path`、`latest_release_url`。
- 依赖：`sha2 = "0.10"`；`reqwest` 复用现有 rustls/json 特性；URL 校验使用 `reqwest::Url`（不新增 `url` crate）。

### 3.2 命令层（`commands/update.rs`）

所有命令返回 `AppResult<T>`（失败为 `{ code: "INTERNAL", message }`，与现有命令一致）：

| 命令 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `update_get_status` | — | `UpdateStatus` | 读取当前状态 |
| `update_check` | — | `UpdateStatus` | 手动检查（请求 GitHub） |
| `update_download` | — | `UpdateStatus` | 下载并校验；完成后 reveal / 失效时打开发布页 |
| `update_cancel_download` | — | `UpdateStatus` | 取消下载 |
| `update_set_auto_check` | `enabled: bool` | `UpdateStatus` | 持久化自动检查开关 |
| `update_open_release` | — | `()` | 只打开白名单 Release 页面 |
| `update_show_downloaded` | — | `()` | 只 reveal 已校验的下载文件 |

- `open_update_release` 使用 `latest_release_url()`（无 latest 时为 `https://github.com/ItsukaKotori/done/releases`），并再次校验 `is_repo_asset_url`。
- 命令处理逻辑拆为无 `AppHandle` 的 `*_with(service)` 纯函数，便于测试；`update_download` 的 reveal / 打开发布页由 `should_reveal(before, after)`、`stale_release_url(service, status)` 决定。

### 3.3 应用状态与启动（`state.rs` / `lib.rs`）

- `AppState` 增加 `pub update: Arc<UpdateService>`。
- 在 `setup` 中、`app.manage(state)` 之前构造：数据目录 `update-state.json`；下载目录 `app.path().download_dir()`，失败时回退 `$HOME/Downloads`，再回退临时目录；`current_version`：`cfg!(debug_assertions)` 时允许 `DONE_UPDATE_CURRENT_VERSION` 覆盖，否则取 `app.package_info().version`；`packaged = !cfg!(debug_assertions)`。
- 注册 `set_on_change` 监听并 `app.emit("event:update-changed", status)`。
- 启动后 `tauri::async_runtime::spawn` 延迟 5 秒执行 `update.check(true).await`（不阻塞启动；调试构建 `packaged=false` 自然跳过）。
- `RunEvent::Exit` 时调用 `state.update.cancel_download()`。
- 不写 `update-state.json` 中的任何待办数据或 API Key；不记录完整 URL 请求头或响应体到日志。

### 3.4 渲染层

- `src/shared/update.ts`：`UpdatePhase`、`UpdateRelease`、`UpdateDownloadProgress`、`UpdateDownloaded`、`UpdateStatus`、`MAX_RELEASE_NOTES_LENGTH`、`parseVersion`、`compareVersions`、`isNewerVersion`、`parseChecksum`、`isHttpsUrl`，与 Rust 行为一致。
- `src/shared/releaseNotes.ts`：零依赖 Markdown 子集解析器（`parseNoteInline`、`parseReleaseNotes`），输出 `NoteInline` / `NoteBlock`，移植自 ItsukaComic。
- `src/renderer/src/lib/api.ts`：`api.update`：`getStatus`、`check`、`download`、`cancelDownload`、`setAutoCheck(enabled)`、`openRelease`、`showDownloaded`；`api.onUpdateChanged(cb)` 订阅 `event:update-changed`。
- `src/renderer/src/lib/useUpdateStatus.ts`：类似 ItsukaComic 的 `useUpdateStatus`（`status`、`autoCheckPending`、`check`、`download`、`cancel`、`setAutoCheck`、`openRelease`、`showDownload`）；订阅前先拉取初始状态；命令失败时把状态置为 `phase: 'error'`、`error: '更新服务暂时不可用'` 并保留当前版本；卸载后不再 setState。
- `MainShell` 调用 `useUpdateStatus()`：向 `Sidebar` 传 `hasUpdate={status?.phase === 'available'}`，向 `SettingsView` 传 `update`。
- `Sidebar`：`hasUpdate` 时「设置」项右侧显示小圆点，并设置 `aria-label="设置，有新版本可用"`（否则可见文字「设置」）。
- `SettingsView` 底部新增通栏 `SettingsCard`：`eyebrow="UPDATES"`、`title="更新与关于"`、图标 `RefreshCw`，桌面双列布局下 `grid-column: 1 / -1`（手机单列自然在最后）：
  - 头部操作：「更新日志」文字按钮，打开内置 `CHANGELOG.md` 对话框。
  - 第一行：「启动时检查更新」开关（`autoCheck`，保存中禁用并降低透明度）+「检查更新」按钮（`checking` 时旋转图标与「正在检查…」，下载中禁用）。
  - 状态区（`role="status"` 可视隐藏 live region）：
    - `up-to-date`：「当前已是最新版本」。
    - `latest`：「发现 `{latest.tag}`」+ 发布日期（本地化格式）+「下载更新」主按钮（已下载同 tag 时隐藏）+「更新内容」按钮（打开对话框，标题为 `latest.tag`）。
    - `downloading`：「下载中 N%」+「取消」+ `role="progressbar"` 进度条 + `已接收 x / y MB`（无总长时只显示已接收）。
    - `downloaded`：「已下载并校验 `{downloaded.tag}`」+「在 Finder 中显示」+ 提示「退出 Done. 后打开 dmg，把 Done 拖进「应用程序」并替换旧版本。」
    - `error`：错误文案；没有 `latest` 时显示「重试」。
  - 关于行：`Done. v{currentVersion}`、「本地优先待办应用」、说明「检查与下载更新会访问 GitHub，不上传本地数据」。
- `src/renderer/src/components/ReleaseNotesDialog.tsx`：复用现有 `Dialog` 组件，渲染 `NoteBlock`（标题、段落、引用、有序/无序列表、代码块、行内粗体/代码）；底部按钮「在 GitHub 打开发布页」（更新日志时为「在 GitHub 查看 Release 页面」），点击调用 `update.openRelease()`。
- 不引入新的前端依赖；`CHANGELOG.md?raw` 由 Vite 在构建时内联。

### 3.5 发布流程与文档

- `.github/workflows/release.yml`：
  - `build-mac` 在 `refs/tags/v*` 时校验 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 的版本都等于 tag（`v<version>`），不一致直接失败。
  - 构建与 arm64/codesign 校验后，把 `src-tauri/target/aarch64-apple-darwin/release/bundle/dmg/Done_<version>_aarch64.dmg` 复制为 `dist/Done-mac-arm64.dmg`，在 `dist/` 内执行 `shasum -a 256 Done-mac-arm64.dmg > Done-mac-arm64.dmg.sha256`（校验文件内为裸文件名），上传这两个文件为 artifact。
  - `release` 任务下载 artifact 到 `dist/`，继续从 `CHANGELOG.md` 抽取对应 tag 小节作为 Release 正文，`gh release create "$TAG" dist/Done-mac-arm64.dmg dist/Done-mac-arm64.dmg.sha256 --title "Done. $TAG" --notes "$NOTES" --verify-tag`。
- `README.md` 增加「更新」小节：自动检查与手动检查、半自动下载与校验、dmg 手动替换步骤、仅访问 GitHub、不自动安装、旧 v0.1.0 Release 资产不参与更新、`update-state.json` 说明。
- `CHANGELOG.md` v0.2.0 小节补充应用内更新能力（保持历史条目）。
- 版本保持 `0.2.0`；user 未要求不 bump。验收文档另写 `docs/superpowers/plans/2026-12-17-tauri-update-acceptance.md`。

## 4. 安全与隐私

- 只请求 `https://api.github.com/repos/ItsukaKotori/done/releases/latest` 与 `https://github.com/ItsukaKotori/done/...`；资产 URL、Release 页面 URL 在解析、缓存加载、下载前、打开前均做白名单校验。
- 拒绝非 https 重定向；不发送任何本地数据、待办、Keychain key 或用户标识；User-Agent 仅含应用名与版本号。
- 校验和只保存在内存与状态机中，不写入 `update-state.json`；`.part` 仅在校验通过后改名；缓存笔记长度受限，防止状态文件膨胀。
- 只有 `update-show-downloaded` 可以 reveal 由下载流程校验并记录的路径；`update-open-release` 只打开白名单 URL。

## 5. 测试与验收

### 5.1 Rust 集成测试（`src-tauri/tests/update_*.rs`，使用假传输、假时钟、临时目录）

- `update_version.rs`（或内嵌于 `update_state.rs`）：版本解析、比较、校验值解析、URL 白名单。
- `update_state.rs`：默认状态、开关持久化、记录检查、损坏改名、非法 `latest` 丢弃、`./` 路径校验。
- `update_check.rs`：发现新版本、非新版本 up-to-date、**旧版本无固定名资产仍为 up-to-date**、新版本缺资产报错、草稿/预发布/非法 tag/外部 URL 拒绝、24h 节流与开关、未打包跳过自动检查、并发共享请求、错误保留且不写 `lastCheckAt`、空可选字段不序列化、启动恢复缓存状态。
- `update_download.rs`：成功下载并校验改名、校验失败删除 `.part`、取消清理、资产 404 刷新一次、二次 404 失效文案、校验 404 刷新、同名后缀、启动清理 `.part`、进度节流与最终进度、tag 变化重置目标。
- 命令层辅助函数测试（`should_reveal`、`stale_release_url`、`release_url_for` 等）。

### 5.2 Vitest（`tests/unit/update.test.ts`、`tests/unit/release-notes.test.ts`）

- 移植 ItsukaComic 的 `tests/update.test.ts`、`tests/releaseNotes.test.ts` 并适配 Done.。

### 5.3 最终验证

- `npm run typecheck && npm test && cargo test --manifest-path src-tauri/Cargo.toml && npm run build`
- 打包 `.app` 手工冒烟：对真实 GitHub 检查（当前最新 v0.1.0 旧资产 → 显示「当前已是最新版本」）、开关持久化写入 `update-state.json`、更新日志弹窗、侧栏无更新时不显示圆点；（若网络允许）无新版本时下载按钮不出现。
- 「发现新版本 → 下载 → 校验 → Finder 显示」的真实界面路径需仓库发布带固定名资产的新版本后才能触发；在此之前由 Rust 集成测试用假传输覆盖并在验收记录中注明限制。

## 6. 约束

- 不执行 `git commit` / `git push`、不打 tag、不发布 Release（除非用户明确要求）。
- 不触碰旧 Electron 数据目录 `~/Library/Application Support/done/`；`update-state.json` 放在 `com.done.todo` 数据目录。
- 保持现有错误码与文案不变；更新相关错误通过 `UpdateStatus.error` 展示，命令本身仅在服务不可用时 reject。
- 验收产生的 `update-state.json`、测试下载文件、Keychain、应用数据在验收后清理（或保持空库首次启动状态）。
