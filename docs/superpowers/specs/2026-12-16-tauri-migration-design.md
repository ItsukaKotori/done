# Done. 迁移到 Tauri 2 设计规格

- 日期：2026-12-16
- 状态：设计已与用户逐节确认，规格待用户审阅
- 目标平台：macOS arm64
- 关联：`2026-10-27-windows-todo-app-design.md`（原应用功能基线）、`2026-11-14-smart-quickadd-design.md`（智能快添与 AI Key 约定）

## 1. 目标与决策记录

将桌面应用 Done. 从 Electron 45 整体迁移到 Tauri 2：Rust 后端接管数据库、调度提醒、窗口、托盘、全局热键、系统通知、Keychain、自启动、导出与日志；React 渲染层保留现有界面与功能，改为通过 Tauri 命令与事件直接访问后端，不再经过 Electron 主进程 / preload。

已确认的四项决策：

| 决策点 | 结论 |
|---|---|
| 迁移范围 | 纯 Tauri 2 完整替换，删除全部 Electron 依赖与入口 |
| 平台 | 仅 macOS arm64；Windows 打包与适配不做，渲染层保留的 mac/非 mac 分支不删除 |
| 旧数据 | 全新空库；不导入旧 Electron 数据库与设置，旧数据目录保持原样不触碰 |
| 前后端接入 | 方案 B：原生 Tauri 命令直连（typed `#[tauri::command]`），删除 `window.api` 与 `src/shared/ipc.ts` 的 `R<T>` 信封 |

验收基线：在全新空库上，macOS arm64 的 `.app` / `.dmg` 具备与迁移前相同的用户可见功能与视觉；`npm run typecheck`、`npm test`（保留的 TS 测试）、`cargo test`、`npm run build` 全部通过。

## 2. 非目标

- 不做 Windows 构建、安装包、系统集成（托盘气泡、NSIS、Windows 设置跳转等）。
- 不做旧 Electron 数据迁移、导入或静默兼容；不在旧目录写文件。
- 不引入自动更新或代码签名证书；仍使用 ad-hoc 签名。
- 不增加新功能、不改视觉风格（UI 重设计成果原样保留）。
- 不重写渲染层业务模块为 Rust 以外的语言，也不把规则解析器（`nlp/rules`）搬到后端：快添的本地实时预览继续在渲染层计算。

## 3. 总体架构

### 3.1 分层与数据流

```
React 视图 / hooks
  └─ src/renderer/src/lib/api.ts（typed invoke 封装 + ApiError）
       └─ Tauri IPC（invoke 命令 / listen 事件）
            └─ src-tauri/src/commands/*（参数反序列化、调用服务、返回 Result<T, ApiError>）
                 └─ services / domain（调度、AI、提醒、统计、导出）
                      └─ db/dao（rusqlite，单连接 + Mutex）
                           └─ ~/Library/Application Support/com.done.todo/todo.db
系统集成（Rust，仅 macOS）
  tray / menu / windows / global shortcuts / notifications / keychain / autostart / opener / dialog
```

- 渲染层只负责 UI、本地规则解析（实时预览）、日期展示与主题；所有持久化、调度、AI 请求、导出、窗口与系统调用走后端命令。
- 服务层不依赖 Tauri 类型；窗口、通知、时钟、HTTP、Keychain 以 trait 或函数注入，使测试可用假实现完成。
- 单实例、托盘、菜单、全局热键、调度器都在 Rust 侧，不依赖渲染层存活。

### 3.2 目录结构

```
src-tauri/
  Cargo.toml
  build.rs
  tauri.conf.json
  capabilities/default.json
  icons/                      # icon.icns / png 集、trayTemplate.png、trayTemplate@2x.png
  src/
    main.rs                   # 入口，调用 lib::run()
    lib.rs                    # Builder 组装、setup、RunEvent 处理
    error.rs                  # ApiError { code, message } 与序列化
    state.rs                  # AppState：Db、SchedulerHandle、WindowManager、Hotkeys 等
    logging.rs                # 文件日志（5MB 轮转，保留 .1）与 log 宏
    singleton.rs              # flock 锁 + Unix socket 单实例
    db/
      mod.rs                  # open_db、integrity_check、迁移、损坏恢复
      schema.rs               # SCHEMA_VERSION = 4 与 v1..v4 SQL
      dao.rs                  # Todo/Occurrence/Reminder/Settings/Timer 数据访问
      models.rs               # 行结构与 TS 类型对应的 camelCase 序列化结构
    domain/
      types.rs                # Todo、TodoDraft、OccurrenceItem、TimerState 等
      recurrence.rs           # 重复展开、本地日期/时刻换算、todayStr/addDays
      tags.rs                 # 标签归一化
      stats_types.rs          # StatsSummary / StatsDailyPoint
      history_types.rs        # OccurrenceHistory
    services/
      todo.rs                 # TodoService：CRUD、完成/状态、预览、计时、历史
      stats.rs                # 复盘聚合
      exporter.rs             # 导出快照（done-export v1）
      scheduler.rs            # 单定时器调度、补发、滚动、暂停
      ai_providers.rs         # 四个预置 + 自定义、endpoint、chat body
      ai_parser.rs            # 严格校验、3s 超时、缓存、错误分类
      ai_settings.rs          # 配置装配与 Keychain 读取
      ai_key_store.rs         # Keychain trait 与 macOS 实现（keyring）
    commands/
      mod.rs                  # 生成 invoke_handler 列表
      todos.rs / stats.rs / settings.rs / ai.rs / autostart.rs /
      hotkeys.rs / notify.rs / window.rs
    platform/
      macos/
        windows.rs            # 三窗口创建、显示、隐藏、几何、事件派发
        tray.rs               # 托盘模板图、右键菜单、计数、暂停
        menu.rs               # 应用菜单与 Cmd+,
        hotkeys.rs            # Electron 快捷键字符串 ↔ Tauri accelerator、注册与回滚
        notify.rs             # UNUserNotificationCenter 封装、权限、点击回调
        autostart.rs          # LaunchAgent plist（含 --hidden）
        keychain.rs           # keyring 封装（service com.done.todo）
        open.rs               # opener：打开数据目录
```

`src/shared/` 只保留渲染层仍需的纯 TS 模块（`types`、`recurrence`、`parse`、`tags`、`stats`、`history`、`ai-providers`、`export` 类型）；删除 `src/shared/ipc.ts`。`src/main/`、`src/preload/` 整体删除。

## 4. 命令与事件契约

### 4.1 通用约定

- 前端统一经 `src/renderer/src/lib/api.ts` 调用 `invoke`；不对渲染层暴露 Tauri 插件 JS API（除事件监听与窗口 label）。
- 参数与返回值沿用现有 TS 类型的字段名（camelCase）；Rust 结构体使用 `#[serde(rename_all = "camelCase")]`。
- 命令签名返回 `Result<T, ApiError>`；`ApiError` 序列化为 `{ code: string, message: string }`，`invoke` Promise 以该对象 reject。失败时不再包 `{ ok: false }` 信封。
- `lib/errors.ts` 提供 `ApiError extends Error { code }` 与 `toApiError(e)`：对象含 `code`/`message` 时保留；其他（含 Tauri 参数反序列化错误）归为 `INTERNAL`。QuickAdd 现有的 `code === 'AI_DISABLED' / 'AI_NOT_CONFIGURED'` 判断改读 `ApiError.code`。
- 未分类错误一律 `INTERNAL`，message 透传原始错误文本（与原 `wrap()` 行为一致）。
- 所有命令在 Rust 侧异步执行；数据库访问用短临界区，AI 网络请求与耗时统计不在持锁期间执行。
- 写操作成功后的副作用顺序固定：写库 → 调度器重排 → 广播 `event:data-changed` → 刷新托盘计数（由广播统一触发）。命令返回前完成写库与调度入队。

### 4.2 命令清单

命令名为 Rust snake_case；下表同时给出原 IPC 通道，语义与原 handler 完全一致（除特别注明的 macOS 变化）。

**待办与统计**

| 命令 | 原通道 | 参数 → 返回 |
|---|---|---|
| `todos_list` | `todos:list` | `{ query: OccurrenceQuery }` → `Vec<OccurrenceItem>` |
| `todos_list_all` | `todos:list-all` | `{ status }` → `Vec<Todo>` |
| `todos_create` | `todos:create` | `{ draft: TodoDraft }` → `Todo`；`scheduler.sync_for(t)` |
| `todos_update` | `todos:update` | `{ id, patch }` → `Option<Todo>`；存在则 `sync_for(t)` |
| `todos_delete` | `todos:delete` | `{ id }` → `()`；外键级联清理，`scheduler.sync_all()` |
| `todos_complete` | `todos:complete` | `{ todoId, date? }` → `()`；完成后 `sync_for` |
| `todos_set_status` | `todos:setStatus` | `{ todoId, date, status }` → `()`；`sync_for` |
| `todos_snooze` | `todos:snooze` | `{ todoId, date, minutes }` → `()`；`scheduler.snooze` |
| `todos_preview` | `todos:preview` | `{ request: PreviewRequest }` → `Vec<String>` |
| `todos_start_timer` | `todos:start-timer` | `{ todoId, date? }` → `()` |
| `todos_pause_timer` | `todos:pause-timer` | `{ todoId, date? }` → `()` |
| `todos_history` | `todos:history` | `{ todoId, limit? }` → `OccurrenceHistory` |
| `stats_summary` | `stats:summary` | `{}` → `StatsSummary` |

**设置、导出与系统能力**

| 命令 | 原通道 | 行为 |
|---|---|---|
| `settings_get` | `settings:get` | `{ key }` → `serde_json::Value | null`；按原 `SettingsDao` 的 JSON 值语义读写 |
| `settings_set` | `settings:set` | `{ key, value }` → `()` |
| `settings_db_path` | `settings:db-path` | 返回数据目录（`~/Library/Application Support/com.done.todo`），不是 db 文件路径 |
| `settings_open_db_folder` | `settings:open-db-folder` | 用 opener 打开数据目录；失败 → `OPEN_FOLDER_FAILED` |
| `settings_export_data` | `settings:export-data` | 保存对话框 + 写 JSON 快照；取消返回 `{ saved:false }` |
| `settings_export_logs` | `settings:export-logs` | 保存对话框 + 复制当前日志文件；取消返回 `{ saved:false }` |
| `autostart_get` | `autostart:get` | 读取真实 LaunchAgent 状态（`bool`），不读 settings 记忆值 |
| `autostart_set` | `autostart:set` | `{ enabled }` → 写/删 LaunchAgent 并记录 `autostart` 设置；失败经 `toApiError` 呈现 |
| `hotkey_set` | `hotkey:set` | `{ acc }`；失败抛 `HOTKEY_CONFLICT` 且保留旧注册与旧设置 |
| `hotkey_set_show_main` | `hotkey:set-show-main` | 同上（呼出主窗） |
| `hotkey_set_toggle_strip` | `hotkey:set-toggle-strip` | 同上（长条切换） |
| `notify_test` | `notify:test` | 发测试通知；不可用 → `NOTIFY_UNSUPPORTED`（macOS 文案指引到系统设置 → 通知） |
| `notify_is_supported` | `notify:is-supported` | 返回通知是否可用（API 存在且未被拒绝权限） |
| `notify_open_settings` | `notify:open-settings` | 打开 macOS 系统设置的通知面板（`open "x-apple.systempreferences:com.apple.Notifications-Settings.extension"`，失败时回退 `x-apple.systempreferences:com.apple.preference.notifications`）；两者均失败抛 `INTERNAL`；设置页权限告警中的“打开系统通知设置”按钮继续调用 |

**AI 智能快添**

| 命令 | 原通道 | 行为 |
|---|---|---|
| `ai_parse` | `ai:parse` | `{ input, today }` → `ParsedTask`；走 `load_ai_config`、缓存、超时与校验 |
| `ai_set_key` | `ai:set-key` | `{ key }` → 写入 Keychain；trim 后为空则删除条目；Keychain 不可用 → `AI_NO_KEYRING` |
| `ai_key_hint` | `ai:key-hint` | 返回 `…` + 尾 4 位或 `null`；绝不返回完整 key |
| `ai_test_connection` | `ai:test-connection` | 用当前配置请求模型；错误码同 `ai_parse` |

**窗口**

| 命令 | 原通道 | 行为 |
|---|---|---|
| `win_minimize` | `win:minimize` | 最小化主窗 |
| `win_maximize_toggle` | `win:maximize-toggle` | 最大化/还原主窗 |
| `win_hide` | `win:hide` | 隐藏主窗与长条窗（保留后台） |
| `win_self_hide` | `win:self-hide` | 由调用窗口 label 判断：快速添加窗隐藏自身；其他窗口 no-op |
| `win_close_quickadd` | `win:close-quickadd` | 隐藏快速添加窗 |
| `win_open_editor` | `win:open-editor` | `{ draft: { title, parsed } }`；显示主窗并投递 `quickAddDraft`，隐藏快速添加窗 |
| `win_collapse_strip` | `win:collapse-strip` | 主窗隐藏，创建/复用长条窗并回到收起态 |
| `win_strip_toggle` | `win:strip-toggle` | 按长条窗真实高度切换展开/收起 |
| `win_expand_main` | `win:expand-main` | 隐藏长条窗，显示主窗 |
| `win_main_ready` | 新增 | 主窗渲染层挂载完成信号；用于冲刷待投递的 `ShowMainPayload`（防止首次加载/重建后事件丢失） |

### 4.3 事件清单

均由 Rust 通过 `emit_to(window_label, ...)` 定向发送，前端用 `listen` 订阅并在卸载时 `unlisten`。

| 事件名 | 目标窗口 | 载荷 | 触发 |
|---|---|---|---|
| `event:data-changed` | `main`、`strip` | `null` | 任务创建/更新/删除/完成/改状态/计时开始暂停；托盘计数同步刷新 |
| `event:show-main` | `main` | `ShowMainPayload { focusTodo?, quickAddDraft?, openSettings? }` | 通知点击定位、快添“详细编辑”、应用菜单“设置…”、第二实例、Dock 点击恢复 |
| `event:quickadd-focus-input` | `quickadd` | `null` | 每次显示/聚焦快速添加窗；渲染层清空输入并聚焦 |
| `strip:state` | `strip` | `{ expanded: boolean }` | 长条窗展开/收起状态变化（含用户拖拽缩放跨过阈值） |

主窗事件投递规则：`WindowManager` 维护 `main_ready` 标志与待投递队列。主窗未就绪时，`ShowMainPayload` 按顺序入队；`win_main_ready` 到达后逐条 `emit` 并清空。主窗页面开始加载/重新加载时（`on_page_load` Started）`main_ready` 复位为 false。无载荷的 `data-changed` 不排队（主窗加载后会自行拉取数据）。

快速添加窗首次唤起由页面挂载时主动聚焦输入框兜底；后续复用依靠 `event:quickadd-focus-input`。

### 4.4 错误码

保留现有错误码与文案，并沿用原语义：

| code | message（保留原文） | 场景 |
|---|---|---|
| `AI_DISABLED` | `智能快添未启用` | `ai_enabled` 非 true |
| `AI_NOT_CONFIGURED` | `请先在设置中完成模型配置` | provider/baseUrl/model 缺失，或 Keychain 中无有效 key / 解密为空 |
| `AI_NO_KEYRING` | `系统安全存储不可用，无法保存 API Key`（读取失败为 `系统安全存储不可用，无法读取 API Key`） | Keychain 不可用或访问被拒 |
| `AI_AUTH` | `API Key 无效或无权限` | 模型返回 401/403 |
| `AI_HTTP` | `模型服务返回 HTTP {status}` | 其他非 2xx |
| `AI_BAD_OUTPUT` | `模型返回内容不符合约定结构` / `模型返回格式无法解析` | 结构校验失败或 JSON 解析失败 |
| `AI_TIMEOUT` | `模型服务响应超时` | 3 秒超时（含读取 body） |
| `AI_NETWORK` | `无法连接模型服务` | 连接/DNS/TLS 等网络错误 |
| `HOTKEY_CONFLICT` | `快捷键注册失败（被占用或格式无效），已保留原设置` | 新快捷键注册失败 |
| `NOTIFY_UNSUPPORTED` | `系统通知不可用，请到系统设置 → 通知 中开启 Done. 的通知权限` | 通知 API 不可用或权限被拒 |
| `OPEN_FOLDER_FAILED` | opener 返回的错误文本 | 打开数据目录失败 |
| `INTERNAL` | 原始错误文本 | 其他未分类错误 |

## 5. 数据层

### 5.1 位置与新库

- 使用 Tauri 路径解析的 `app_data_dir()`：`~/Library/Application Support/com.done.todo/`，数据库固定为其中的 `todo.db`。
- 迁移后始终打开全新空库并执行 v1–v4 迁移到 `SCHEMA_VERSION = 4`；不检测、不读取、不复制旧 Electron 目录 `~/Library/Application Support/done/`，也不读取其设置与 `ai_key_enc`。
- 日志目录为 `app_log_dir()`：`~/Library/Logs/com.done.todo/`。

### 5.2 Schema（与旧库逐字一致）

`rusqlite` 开启 `bundled` 特性内置 SQLite；sqlite 连接初始化 `PRAGMA foreign_keys = ON`。v1–v4 迁移 SQL 从 `src/main/db/schema.ts` 原样搬入：

- v1：`todos`（id、title、notes、priority、due_date、time_of_day、repeat_type、repeat_interval、repeat_weekdays、monthly_mode、monthly_day、monthly_weekday、monthly_which、start_date、completed_at、created_at、updated_at）、`idx_todos_due`、`occurrence_states`（todo_id FK CASCADE、occurrence_date、status，主键 `(todo_id, occurrence_date)`）、`reminders`（id、todo_id FK CASCADE、occurrence_date、fire_at、status、snoozed_until、created_at）、`idx_reminders_due`、`settings`（key 主键、value）。
- v2：`task_timers`（todo_id FK CASCADE、occurrence_date、accumulated_ms、running_since、total_ms，主键 `(todo_id, occurrence_date)`）、`idx_task_timers_running`。
- v3：`todos.tags TEXT`。
- v4：`occurrence_states.completed_at INTEGER`。

日期列为 `YYYY-MM-DD` 文本，时间列为 `HH:mm` 或 NULL，时间戳为本地 epoch 毫秒；`settings.value` 存 JSON 序列化文本（与原 `SettingsDao` 一致）。

### 5.3 打开、迁移与损坏恢复

1. 创建数据目录；若 `todo.db` 存在，用只读连接执行 `PRAGMA integrity_check`，结果不等于 `ok` 或只读打开抛错即判损坏。
2. 判为损坏：将原文件重命名为 `todo.db.corrupt.<epoch_ms>`（不删除），继续新建空库，记录 `recovered = true`。
3. 打开连接，按 `user_version` 顺序在单个事务中执行 `v+1..=4` 的迁移，最后 `PRAGMA user_version = 4`；任何一步失败回滚并作为启动错误上报。
4. 正常启动若 `recovered`，主窗就绪后弹出原生警告对话框，说明原数据库已损坏、已改名为 `<文件名>` 并新建空库；应用继续运行。
5. 数据目录不可写、迁移失败等无法恢复的启动错误：写日志、弹原生错误对话框、退出非零状态码。

### 5.4 并发模型

- 单个 `rusqlite::Connection` 由 `Mutex<Connection>` 保护，放入 `AppState`。
- 所有 DAO 与 service 接收 `&Connection`；写操作跨越多次更新时使用事务（如完成一次任务 + 排下一期、创建任务、删除任务）。
- 不在持有锁时等待用户对话框、网络请求或窗口事件；调度器循环在需要读库时才短暂加锁。
- 数据库关闭随进程退出自动完成；退出前先停止调度任务，避免退出瞬间访问已关闭句柄。

### 5.5 设置键与默认值

全新空库中所有键缺省，Rust 与渲染层按以下默认值消费：

| key | 类型 | 默认 |
|---|---|---|
| `theme` | `system` / `light` / `dark` | `system` |
| `notify_sound` | boolean | `true` |
| `autostart` | boolean | `false`（仅意图；真相以系统 LaunchAgent 为准） |
| `quickadd_shortcut` | string | `Alt+Cmd+A` |
| `show_main_shortcut` | string | `Alt+Cmd+W` |
| `toggle_strip_shortcut` | string | `Alt+Cmd+S` |
| `strip_geometry` | `{ x, y, w, expandedH }` | 首次使用主显示器顶部居中 `{ x: 居中, y: workArea.y, w: 600, expandedH: 380 }` |
| `ai_enabled` | boolean | `false` |
| `ai_provider` | string | `deepseek`（缺省时解析器回落到预置第一项） |
| `ai_base_url` | string | 仅 `custom` 使用；否则取预置 baseUrl |
| `ai_model` | string | 空串表示取预置 defaultModel |

不再使用 `ai_key_enc`。旧 Electron 的 `whchem-todo` 目录迁移逻辑不迁移。

## 6. 业务逻辑迁移与等价性

以下模块从现有 `src/main` 与 `src/shared` 逐条移植，语义以现有代码和既有测试为准，不趁机改规则；Rust 单测用等价用例覆盖。

### 6.1 待办、重复展开、计时、历史与统计

- `domain/recurrence.rs` 移植 `src/shared/recurrence.ts`：`next_occurrences`、`date_to_local_ms`、`today_str`、`add_days`、`date_to_num` 及日期边界（月度 by_date 缺日跳过、by_weekday 第 1..5 个含“最后一个”、自定义每 N 天、每周多选、排除 done/skipped 日期）。使用 `chrono::Local` 保证本地时区语义与 JS `new Date(y,m-1,d,h,min)` 一致。
- `services/todo.rs` 移植 `TodoService`：创建/更新/删除、一次性完成写 `completed_at`、重复任务逐期状态（`occurrence_states`，含 v4 `completed_at`）、`occurrence_status`、标签归一化（去前导 `#`、trim、去重）、按日区间展开 `list(from,to)`（含 `overdue` 判定与计时状态）、`list_all(status)`、`preview`（未来 5 期、排除指定 todoId）、计时器开始/暂停（`accumulated_ms`、`running_since`、`total_ms`）、`occurrence_history`。
- `services/stats.rs` 移植 `StatsService`：14 天每日完成数（一次性按 `completed_at`、重复按 `occurrence_states.status='done'`）、今日完成、周一起算本周完成、累计专注 `total_ms`、按 todo 去重的逾期数；`StatsSummary` 字段与 camelCase 输出不变。
- `services/exporter.rs` 与 `domain/export` 保持导出格式：`{ format: "done-export", version: 1, schemaVersion: 4, exportedAt, appVersion, data: { todos, occurrenceStates, timers, settings } }`，`reminders` 属于派生队列不导出；`settings` 来自 `settings` 表（不含 Keychain 密钥）。

### 6.2 调度器

- 单后台任务（Tokio）作为唯一调度循环，等价替代原 `Scheduler` 单 timer 模型。内部状态仅 `paused_until`，不持久化。
- 启动顺序：`sync_all()`（为所有 active 且带时刻的任务入队）→ `start()`（投递已过期项 → rollForward → arm）。
- `arm`：在待提醒（`pending`/`snoozed`）中找 `fire_at > now` 的最早项；唤醒延迟取 `min(max(1000, fire_at - now), 2_147_000_000)`，并额外与 `now + 60_000` 周期检查取较小值。周期检查用于发现补发、日期变化、系统时钟调整与托盘计数跨日更新。`sync/snooze/pause/resume` 通过唤醒通知立即重算。
- `tick`：查询 `fire_at <= now` 的过期待提醒 → 先事务标记 `fired`（消费，不因暂停/失败重复投递）→ 若 `now < paused_until` 则只消费不通知 → 否则映射 `NotifyItem { todoId, occurrenceDate, title, timeOfDay, overdue }` 并调用通知分发 → 对涉及的 todo `enqueue_for` 滚动下一期 → 重新 arm。
- `enqueue_for` 规则与现有 `scheduler.ts` 完全一致：无 `time_of_day` 或已完成的一次性任务不排；锚点取 `start_date ?? due_date`；一次性已过日期不排；重复任务排除 done/skipped 日期，若今天尚未过点且今天是发生日则排今天，否则排下一期；计算出的 `fire_at <= now` 不插入。
- `snooze` 插入 `snoozed` 记录（`now + minutes * 60_000`）；`sync_for(todo)` 先把该 todo 的 pending/snoozed 置为 `dismissed`，再重排；`sync_all` 重排所有 active todo。
- 暂停：托盘菜单“暂停所有提醒 1 小时”设置 `paused_until = now + 3600_000`，弹出原生信息框，标题/正文保持“提醒已暂停 / 1 小时内的提醒将静默处理，过期项在恢复后补发。”。
- 睡眠唤醒 / 系统恢复事件触发 `start()`（补发过期、滚动、重排）并刷新托盘计数；周期检查兜底跨日托盘计数。

### 6.3 智能快添与 AI

- 渲染层保留 `src/renderer/src/lib/nlp/rules.ts` 与 `src/shared/parse.ts` 的纯函数，用于输入时零延迟本地预览；`ai_parse` 成功且通过严格校验后由前端整体替换预览并标 `✨ AI`，失败静默保留规则结果（沿用现有 QuickAddView 逻辑）。
- `services/ai_providers.rs` 复制预置表与 `SYSTEM_PROMPT`、`build_chat_body`、`resolve_endpoint`（去 baseUrl 尾斜杠 + `/chat/completions`），请求体 `model`、`messages`、`temperature: 0`、`max_tokens: 512`、`response_format: json_object` 与现有 `src/shared/ai-providers.ts` 一致。渲染层仍用共享 TS 表显示服务商名称/默认模型；两处预置数据必须一致，由两侧单测固定。
- `services/ai_settings.rs`：`load_ai_config` 依次校验 `ai_enabled → provider 预置 → baseUrl/model → Keychain 中非空 key`，错误码与文案按 §4.4。`custom` 用 `ai_base_url`，其他预置忽略存储的 baseUrl；`ai_model` 为空取 defaultModel。
- `services/ai_parser.rs`：`validate_parsed` 保持现有严格白名单与降级规则（title 必须非空；`dueDate` present-but-非法整体拒绝；`timeOfDay` 非法降级 null；priority 仅 0/2，否则 1；tags 去 `#`、trim、去重去空；weekly 无有效 weekdays 降级为 none；custom 间隔最小 2；monthly 字段归一化；`source = "ai"`）。缓存 TTL 60 秒、最多 20 条，键包含输入、today、baseUrl、model；只缓存成功结果。HTTP 客户端超时 3 秒（含读取响应体）；非 2xx 不读取正文直接按 401/403 与其他状态分类；错误分类按 §4.4。`ai_test_connection` 复用同一端点、请求体、超时与校验。日志不记录输入原文、响应全文或密钥。
- API Key 只存 macOS 钥匙串：service `com.done.todo`，account `ai_api_key`，通过 `keyring` crate 读写；不可用或访问失败映射 `AI_NO_KEYRING`。`ai_key_hint` 只读 Keychain 后返回 `…<末 4 位>`，条目不存在或为空返回 `null`；完整 key 不出后端、不入库、不进导出与日志。设置页隐私文案保持不变。

## 7. 窗口与 macOS 系统集成

### 7.1 窗口总览

| 属性 | 主窗 `main` | 快速添加 `quickadd` | 长条 `strip` |
|---|---|---|---|
| 尺寸 | 初始 1200×750，最小 960×600 | 560×160 固定 | 初始宽 600；收起高 32；展开高 380（记住的 `expandedH`，下限 240）；最小宽 320 |
| 装饰 | macOS Overlay 标题栏（保留红绿灯、隐藏标题、内容延伸到标题栏） | 无边框 | 无边框 |
| 层级/坞栏 | 普通窗口 | 置顶、不进 Dock/任务栏、不可最大最小化 | 置顶、不进 Dock/任务栏、可移动、可缩放、不可关闭/最小化/最大化 |
| 位置 | 系统默认居中 | 光标所在显示器居中 | 恢复 `strip_geometry`（需与任一显示器工作区有交叠，否则回落默认） |
| 外观 | 背景 `#0b0b0d` 防闪白 | 同应用主题 | 背景 `#10141b` |
| 创建时机 | 启动 setup 创建，页面加载完成后按启动参数决定显示 | 首次唤起创建，之后复用隐藏窗 | 首次收起或热键切换创建，之后复用隐藏窗 |

`tauri.conf.json` 的 `app.windows` 为空；主窗、快速添加窗、长条窗都在 Rust 中按 label 创建，URL 均为应用首页；渲染层用 `getCurrentWindow().label` 选择视图（`main` → `MainShell`，`quickadd` → `QuickAddView`，`strip` → `StripView`），不再使用 URL 查询参数。

### 7.2 主窗行为

- 启动带 `--hidden` 参数（登录自启）时不显示主窗，只保留托盘与后台；普通启动在主窗页面加载完成后显示并聚焦。首次激活事件在 `--hidden` 启动时吞掉，避免登录即弹窗。
- 拦截窗口关闭请求（红色关闭按钮 / Cmd+W）：隐藏主窗而不是销毁，应用继续驻留后台，提醒继续送达；只有托盘“退出 Done.”或菜单 Cmd+Q 真正退出。
- Dock 图标点击（Tauri `RunEvent::Reopen`）、托盘左键、全局热键、通知点击、第二实例都调用 `show_main`：还原最小化、显示、聚焦主窗。
- `show_main(payload)` 若主窗未就绪，先保存 payload 并显示窗口，待 `win_main_ready` 后投递；已就绪直接发送 `event:show-main`。
- 标题栏区域加 `data-tauri-drag-region`（不含按钮、输入框等交互元素）；若 Overlay 默认红绿灯位置与 36px 标题栏未对齐，在窗口创建后用原生 macOS API 调整标准窗口按钮位置，保持现有留白与视觉。
- 渲染层 `Titlebar` 的按钮继续调用 `win_minimize` / `win_maximize_toggle` / `win_hide`。

### 7.3 快速添加窗

- 每次唤起（首次创建或复用）都按光标所在显示器边界居中定位；显示并聚焦，向该窗口发送 `event:quickadd-focus-input`。
- 窗口失焦（`Focused(false)`）即隐藏；`win_self_hide`、`win_close_quickadd` 也隐藏。
- `win_open_editor`：隐藏快速添加窗，调用 `show_main({ quickAddDraft: { title, parsed } })`；主窗渲染层沿用 `MainShell` 现有逻辑打开预填编辑对话框。
- 渲染层挂载时聚焦输入框兜底首次唤起；收到 `event:quickadd-focus-input` 时清空输入、重置预览并聚焦。

### 7.4 长条窗

- 收起态高 32，展开态高取 `max(strip_geometry.expandedH, 240)`；拖拽改变高度超过 `32 + 4` 视为展开，低于等于阈值视为收起，并发送 `strip:state { expanded }`。
- 拖拽/缩放（`Moved` / `Resized`）后 300ms 防抖持久化 `strip_geometry`：`w = max(320, 当前宽)`，`expandedH` 仅在当前高 `>= 240` 时更新，否则保留上次值。
- 展开态失焦自动回到收起态；收起态失焦不隐藏。
- `win_collapse_strip`：还原最小化的主窗 → 隐藏主窗 → 创建或复用长条窗；复用先回到收起态再显示聚焦，首次创建使用保存或默认几何以收起高度显示。`win_expand_main` 隐藏长条并显示主窗；`win_strip_toggle` 依据窗口真实高度切换展开/收起（`<= 36` 视为收起则展开，否则收起）；全局热键切换长条：长条可见时回主窗，否则收起到长条。
- 隐藏长条或打开主窗后同步收起态，避免状态残留。
- 长条窗内容区的拖拽把手/空白区域使用 `data-tauri-drag-region`。

### 7.5 托盘

- 使用 `trayTemplate.png` 并标记为模板图（随系统明暗自动反色），不要对模板图做缩放破坏 `@2x`；tooltip 为 `Done.`。
- 左键点击显示主窗；右键动态构建并弹出菜单（保证计数实时）：
  - `打开主窗口` → `show_main`
  - `今日待办：{n} 条`（禁用项）
  - 分隔线
  - `暂停所有提醒 1 小时` → 暂停调度并弹原生信息框
  - 分隔线
  - `退出 Done.` → 正常退出
- `n` 与现有口径一致：`todos.list(today, today)` 中 `state == "active"` 的数量；在数据变更、调度周期检查、系统唤醒时刷新。
- 托盘随应用启动常驻；退出时移除。

### 7.6 应用菜单（macOS）

- 菜单栏包含：应用菜单（关于、隐藏、隐藏其他、全部显示、退出）、编辑菜单（撤销/重做/剪切/复制/粘贴/全选等标准角色）、窗口菜单（最小化/缩放等标准角色），以及应用菜单中自定义的 `设置…`（快捷键 `Cmd+,`）→ `show_main({ openSettings: true })`。
- 保留标准编辑菜单以确保输入框 Cmd+C/V/X/A/Z 正常。

### 7.7 全局热键

- 三个槽位：快速添加（默认 `Alt+Cmd+A`）、呼出主窗（`Alt+Cmd+W`）、切换长条（`Alt+Cmd+S`）。设置中存 Electron 风格字符串，保持 `HotkeyRecorder` 与 `displayAccelerator` 的显示行为不变。
- Rust 适配层负责 Electron 风格加速键字符串（如 `Alt+Cmd+A`、`Super+…`）与全局热键库 accelerator 语法互转；支持修饰键（Alt/Option、Cmd/Super、Ctrl、Shift）与字母、数字、功能键、方向键、空格、标点等可录制键，非法字符串返回失败。解析与转换错误不得导致崩溃。
- `hotkey_set*`：先尝试注册新快捷键；成功后再注销旧快捷键并写入设置；若新注册失败，保持旧注册与旧设置不变并抛 `HOTKEY_CONFLICT`。若新旧相同视为成功。
- 启动时读取设置值（缺省用默认值）注册；失败则尝试注册默认值；默认值成功时把设置同步为默认值，使设置页显示与实际一致；仍失败则记录警告并继续运行。
- 回调：快速添加 → 显示快速添加窗；主窗 → `show_main`；长条 → 切换长条/主窗。退出时全部注销。
- 设置页初始显示使用 macOS 默认值（`Alt+Cmd+A/W/S`），避免空库时短暂显示 Windows 快捷键。

### 7.8 通知

- 通知后端封装为 `Notifier` trait，行为契约与现有 `dispatchNotify` 一致：
  - 单条：标题 `${overdue ? "⚠ 已过期 · " : ""}${title}`，正文 `timeOfDay ? "提醒时间 " + timeOfDay : "定时提醒"`。
  - 多条：标题按实际过期条数 `⚠ n 条任务已过期` 或 `${n} 条提醒`，正文为标题用 `、` 连接并截断到 120 字符；点击定位第一条。
  - 点击通知：`show_main({ focusTodo: { todoId, occurrenceDate } })`；`notify_sound=false` 时静音发送。
  - 不支持/无权限时不发送（提醒已标记 fired，设置页显示告警），不抛到调度循环。
- 实现优先级：先验证 Tauri 通知插件能否完整提供点击回调与权限状态；若不能（预期需原生能力），采用 `UNUserNotificationCenter` 原生封装（delegate + 唯一 identifier + `userInfo` 携带 todoId/date）。启动时注册 delegate 并请求一次通知授权（若尚未决定），`notify_is_supported` 返回 API 可用且授权状态非 denied。无论选哪种适配器，上述行为与 `notify_is_supported` / `notify_test` 语义必须一致，且通知插件 JS API 不暴露给渲染层。原生通知依赖应用包环境：`tauri dev` 裸二进制若无 bundle 环境则 `notify_is_supported` 返回 false 并记日志、不得崩溃；通知验收以打包后的 `.app` 为准。
- `notify_test` 发送标题 `Done.`、正文 `这是一条测试通知`；权限被拒或不可用抛 `NOTIFY_UNSUPPORTED`，文案按 §4.4 的 macOS 版本。

### 7.9 自启动

- `autostart_set(enabled)` 写入/删除 `~/Library/LaunchAgents/com.done.todo.plist`：`Label = com.done.todo`、`ProgramArguments = [当前 .app 可执行文件路径, "--hidden"]`、`RunAtLoad = true`、`KeepAlive = false`；删除时移除 plist。随后把 `enabled` 写入 `settings.autostart`。系统侧写失败时返回错误且不把记忆值改为成功。
- `autostart_get` 读取 plist 是否存在且参数包含应用路径与 `--hidden`（真实 OS 状态），不读 settings 记忆值。
- 启动时若 `settings.autostart` 与真实状态不一致，以记忆值为意图对齐一次 LaunchAgent（与原 Electron 逻辑一致）。

### 7.10 单实例与退出

- 单实例：数据目录下 `instance.lock` 用 `flock(LOCK_EX|LOCK_NB)` 持有；同时监听 `instance.sock`。拿不到锁的第二实例向 socket 发送 `show-main` 后退出 0；首实例收到后调用 `show_main`。socket 权限 0600，启动时清理陈旧 socket，退出时释放锁、删除 socket。单实例机制失败只记日志，不阻止应用启动。
- 正常退出（托盘退出或 Cmd+Q）：停止调度任务、注销全局热键、释放单实例锁、刷新日志；窗口关闭请求不触发退出。

## 8. 安全与权限

- **CSP**：Vite 配置在生产构建的 `index.html` 头部注入 `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:`；开发模式不注入，以便 Vite HMR 内联脚本工作。`tauri.conf.json` 启用严格配置，`withGlobalTauri = false`。
- **Capabilities**：`capabilities/default.json` 只覆盖 `main`、`quickadd`、`strip` 三个窗口，仅授予事件监听（`core:event:default`）与 `data-tauri-drag-region` 拖拽所需的 `core:window:allow-start-dragging` 最小核心权限；不向渲染层开放 dialog、fs、opener、shell、notification、global-shortcut 等插件 JS 权限。文件对话框、导出、打开目录、通知、热键、自启动全部经自定义 Rust 命令与 Rust 侧插件 API 完成。
- **密钥**：API Key 仅存 Keychain；所有命令返回值、事件、SQLite、导出 JSON、日志均不得出现完整 key。日志禁止打印 `Authorization` 头、请求体与 AI 输入原文；可记录服务商/模型、状态码、耗时等排障信息。SYSTEM_PROMPT 与请求体保持现有文本，不新增任何用户数据外发。
- **网络**：只有 `ai_parse` 与 `ai_test_connection` 主动向用户配置的服务商发起 HTTPS 请求；不走渲染层 `fetch`，CSP 无需 `connect-src` 放行外部域名。
- **本地路径**：打开文件夹与导出路径均由后端确定；渲染层不能指定任意文件路径读写，只能通过设置页导出命令提供保存对话框路径。

## 9. 渲染层迁移

- 新增 `src/renderer/src/lib/api.ts`：导出 `api` 对象，按领域组织与原 `Api` 接口形状一致的方法（`todos.*`、`settings.*`、`ai.*`、`autostart.*`、`hotkeys.*`、`notify.*`、`window.*`、`events.*`），内部用 `invoke` 调 §4.2 命令，不再处理 `R<T>` 信封。调用点把 `window.api.` 改为 `api.`（约 17 个文件、75 处）并补齐 import。
- 新增 `src/renderer/src/lib/events.ts`（或在 `api.ts` 中提供）：封装 `listen` 监听 `event:data-changed`、`event:show-main`、`event:quickadd-focus-input`、`strip:state`，返回 `UnlistenFn`，供各视图 `useEffect` 清理。
- `App.tsx`：移除 `URLSearchParams(window.location.search)` 路由，改为 `getCurrentWindow().label` 路由；主题 hook 改用 `api.settings.get<string>('theme')`。
- `Titlebar.tsx` 与长条的拖拽区域添加 `data-tauri-drag-region`；不改变视觉与按钮行为。
- `QuickAddView.tsx`：错误判断由 `e.code` 改为 `ApiError.code`；`openEditor` 传参与事件监听改走新 API。
- `SettingsView.tsx`：默认快捷键初值改为 macOS 值；通知支持检测与导出/打开目录继续调用对应命令；隐私与 AI 说明文案不变。
- `MainShell.tsx`：挂载完成后调用 `win_main_ready`；订阅 `event:show-main` 处理 `focusTodo` / `quickAddDraft` / `openSettings`（沿用现有逻辑）。
- 删除 `src/renderer/src/env.d.ts` 中 `window.api` 全局声明与任何 preload 类型引用；`src/renderer/src/lib/platform.ts` 保留。

## 10. 工具链与项目配置

### 10.1 npm 脚本与依赖

- 包管理器沿用 npm 与 `package-lock.json`。
- 新增依赖：`@tauri-apps/api`、`@tauri-apps/cli`（固定在 devDependencies，版本与已安装的 Tauri 2.11.x 兼容）。
- 移除依赖：`electron`、`electron-vite`、`electron-builder`、`better-sqlite3`、`@types/better-sqlite3`、`electron-log`、`@electron/rebuild`、`png-to-ico`（图标脚本删除后不再需要）以及 `allowScripts` 块、`postinstall` 的 `install-electron`。`next-themes` 若无引用一并移除。
- 脚本：
  - `dev`: `tauri dev`
  - `dev:web`: `vite`
  - `build`: `tauri build`
  - `build:web`: `vite build`
  - `typecheck`: `tsc --noEmit -p tsconfig.web.json`（或合并后的单一渲染层 tsconfig）
  - `test`: `vitest run`
  - `preview`: 删除（Electron 专用）；`test:unit` 保留
- 删除 `electron.vite.config.ts`、`electron-builder.yml`、`src/main/`、`src/preload/`、`src/shared/ipc.ts`、`scripts/make-icon.mjs`、`scripts/make-mac-icons.mjs`、`.npmrc`（Electron 镜像配置）。保留 `tsconfig.web.json` 并删除 node 专用 tsconfig 或不再引用它。

### 10.2 Vite 配置

- 标准 `vite.config.ts`：`root` 指向 `src/renderer`（入口 `src/renderer/index.html`），`base: './'`，`build.outDir` 指向仓库根 `dist`，`build.emptyOutDir: true`，`server.port: 5173`、`strictPort: true`；别名 `@` → `src/renderer/src`、`@shared` → `src/shared`；插件 `react()`、`tailwindcss()`、仅生产生效的 CSP 注入插件。
- `vitest.config.ts` 保留现有测试 include 与别名配置，移除 Electron/node 专属配置。

### 10.3 Tauri 配置与 Rust 依赖

- `tauri.conf.json`：`productName: "Done."`，`identifier: "com.done.todo"`，`version` 与 `package.json`、`Cargo.toml` 保持相同（迁移版本为 `0.2.0`）；`build.beforeDevCommand = "npm run dev:web"`、`devUrl = "http://localhost:5173"`、`beforeBuildCommand = "npm run build:web"`、`frontendDist = "../dist"`；`app.windows = []`；`bundle.active = true`、`targets = ["app", "dmg"]`、`macOS.category = "public.app-category.productivity"`、`signingIdentity = "-"`（ad-hoc）、`hardenedRuntime = false`；不启用 updater。
- `Cargo.toml`：`tauri = "2"`（2.13.x）、`tauri-build`、`rusqlite`（`bundled`）、`serde`/`serde_json`、`chrono`（`clock`）、`tokio`、`reqwest`（JSON；rustls 或 macOS 原生 TLS，与本地可用依赖一致）、`keyring`、`tauri-plugin-dialog`、`tauri-plugin-opener`（只用 Rust API）、全局热键库（优先 `tauri-plugin-global-shortcut` 的 Rust API，若本地构建不可用则用其底层 accelerator/global-hotkey crate）、通知原生封装（objc2 / UNUserNotificationCenter 绑定）、`flock` 或 libc、`log`/自定义文件写入。dev-dependencies 含 `tempfile`。所有版本锁定在 `Cargo.lock` 并提交。
- 图标：用 `build/icon-1024.png` 生成并提交 `src-tauri/icons` 下 Tauri 所需 icns/png 套件；复制 `resources/trayTemplate.png`、`resources/trayTemplate@2x.png` 到 `src-tauri/icons/`（模板图命名保留）；`resources/` 其余 Electron 资源与 `build/` 不再被运行时引用后清理。
- `.gitignore` 增加 `src-tauri/target/` 与 `src-tauri/gen/`（若生成）。

### 10.4 日志

- 自实现文件日志写入 `~/Library/Logs/com.done.todo/done.log`，`done.log` 超过 5MB 时轮转到 `done.log.1`（覆盖旧 `.1`），总占用有界。记录启动、DB 打开/恢复、命令关键错误、热键注册结果、调度启动/补发数量、通知失败、退出等；不记录密钥、Authorization、AI 输入与响应全文。
- 导出日志复制当前 `done.log`；保存对话框默认名 `done-log-<today>.log`，筛选器 `[Log: log]`，取消返回 `saved: false`。导出数据默认名 `done-<today>.json`，筛选器 `[JSON: json]`，UTF-8、2 空格缩进，写入失败经 `INTERNAL` 返回。

## 11. 打包、发布与 CI

- macOS arm64 产物：`npm run build` 产出 `src-tauri/target/release/bundle/macos/Done.app` 与 `src-tauri/target/release/bundle/dmg/Done_<version>_aarch64.dmg`。ad-hoc 签名由 Tauri bundler 使用 `signingIdentity: "-"` 完成；CI 在构建后执行 `codesign --verify --deep --strict` 校验 `.app`，构建失败则发布失败。应用未做 Developer ID 公证，README 说明首次打开需右键 → 打开。
- `.github/workflows/release.yml` 重写为仅 macOS 任务：
  - `build-mac`：arm64 的 `macos-15`、Node 22 + npm 缓存、稳定版 Rust、Cargo 缓存；步骤：`npm ci` → `npm run typecheck` → `npm test` → `cargo test --manifest-path src-tauri/Cargo.toml` → `npm run build` → 校验产物的 `lipo -archs` 仅为 `arm64`、`codesign --verify --deep --strict` 通过 → 上传 `src-tauri/target/release/bundle/dmg/*.dmg` 为 `dmg` artifact（`if-no-files-found: error`）。
  - 删除 `build-win` 与 `ELECTRON_MIRROR`、pnpm 配置。
  - `release` 任务改为 `needs: [build-mac]`，下载 dmg 产物，继续从 `CHANGELOG.md` 提取对应标签小节作为 Release notes，`gh release create`；不再发布 `.exe`。
- `CHANGELOG.md` 新增迁移条目（Tauri 2 重写、macOS arm64、全新空库不继承旧数据）；README 更新开发前置（Node 22、Rust、Xcode Command Line Tools）、命令、数据/日志位置、签名与首次打开说明、AI Key 存 Keychain 说明，删除 Electron/Windows 构建说明。

## 12. 测试与验收

### 12.1 Rust 测试（`cargo test --manifest-path src-tauri/Cargo.toml`）

全部使用内存或临时目录 SQLite、可控假时钟、假 HTTP transport、假 Keychain、假通知器，不依赖真实网络、系统通知或用户钥匙串：

- 数据库：空库建表到 v4；从各版本升级；外键级联；`integrity_check` 损坏文件被改名保留且重建新库；只读路径错误上报。
- 重复展开：daily/weekly（多日）/monthly by_date/by_weekday/custom、起点与排除日期、过去日期处理、本地日期与 `dateToLocalMs` 边界；覆盖原 `recurrence.test.ts` 用例。
- 待办服务：CRUD、标签归一化、一次性完成与撤销、重复逐期 done/skipped、`list` 区间与 overdue、`list_all` 过滤、preview 5 期排除自身、计时累计/运行中/暂停、历史；覆盖原 dao/todo-service/timer 测试。
- 统计与导出：14 天曲线、周一起算、专注合计、去重逾期；导出结构 `done-export v1`、不含 reminders、含 settings 表；覆盖原 stats/history/exporter 测试。
- 调度器：单定时器下一项与延迟钳制；启动补发与合并 overdue；写操作 dismiss + 重排；重复任务完成今日顺延下一期；snooze；暂停期间消费不通知；恢复后未来提醒；跨日/周期检查；覆盖原 `scheduler.test.ts`。
- AI：规则校验全部边界（dueDate present-but-非法、weekly 降级、tags 清洗等）；配置缺失错误码；401/403 与其他状态、非法 JSON/结构、超时、网络错误；缓存命中/TTL/容量上限；Keychain 保存/读取/空值删除/hint 只返回尾 4 位；测试连接；覆盖原 `ai-parser`/`ai-settings`/`ai-key-store` 测试。
- 热键适配：Electron 字符串与 accelerator 互转、非法输入、冲突回滚（trait 假注册器）；自启动 plist 生成与状态读取（假文件系统根目录）。

### 12.2 前端测试（`npm test`）

- 保留纯渲染/共享逻辑测试：`nlp-rules`、`parse-draft`、`recurrence`、`tags`、`stats`（若纯函数）、`history`（若纯函数）、`ai-providers`、`duration`、`keyboard-nav`、`search`、`renderer-platform`。
- 删除与已删代码绑定的测试：`ipc-envelope`、`migrate-data-dir`、`ai-key-store`、`ai-settings`、`scheduler`、`platform.test`（Node 平台默认值部分按需改写为渲染层默认展示测试），以及依赖 Electron/主进程服务的 integration 测试（能力已由 Rust 测试覆盖）。
- 新增/调整：API 错误归一 `toApiError` 单测；设置页默认快捷键单测（若可抽出纯函数）。`npm run typecheck` 通过。

### 12.3 手动验收矩阵（打包后的 `.app`）

在全新空数据目录上逐项验证并记录结果：

1. 首启：创建 `~/Library/Application Support/com.done.todo/todo.db`（user_version=4），旧目录未被读写；主窗布局与重设计一致，红绿灯与标题栏对齐，拖拽区可拖动主窗。
2. 主流程：新建/编辑/删除任务、标签、重复、日期时间、优先级；日历展开、今日视图、全部任务、统计图表、历史弹层；设置主题切换并跨窗口同步。
3. 快速添加：全局热键唤起、光标屏居中、输入法组合输入、规则预览、Enter 创建、Cmd+Enter 打开详细编辑并预填、Esc 隐藏、失焦隐藏；AI 启用/禁用、Keychain 保存/提示尾 4 位、测试连接错误提示。
4. 长条：主窗收起为长条、展开/收起、拖拽移动与缩放、失焦收起、热键来回切换、重启后几何恢复、显示器移除后回落默认位置。
5. 托盘与菜单：模板图标明暗正常、左键主窗、右键菜单实时计数、暂停 1 小时弹框与静默行为、退出；菜单栏 Cmd+, 打开设置页；Dock 点击恢复主窗。
6. 全局热键：默认 Alt+Cmd+A/W/S 可用；设置页修改成功立即生效；与系统占用冲突时提示且旧热键仍有效；重启后保留。
7. 窗口关闭与驻留：红色关闭按钮隐藏主窗且提醒继续；Dock/托盘/热键再开；Cmd+Q 与托盘退出彻底退出。
8. 提醒与通知：未来 1 分钟任务准点通知；多条过期合并汇总且标题过期计数正确；点击通知显示主窗并聚焦对应任务；`notify_sound=false` 静音；系统拒绝通知权限时设置页告警。
9. 自启动：开启后写入 LaunchAgent（含 `--hidden`），重新登录后台驻留不弹主窗；关闭后移除；设置页状态与系统实际一致。
10. 数据与导出：打开数据目录；导出 JSON 结构与内容正确（不含 reminders、不含 key、settings 不含 key）；导出日志成功；取消保存不报错。
11. 损坏恢复：退出后破坏 `todo.db`，启动弹损坏警告、旧库改名为 `.corrupt.<ts>`、新建空库可正常使用。
12. 单实例：已运行时再次启动 `.app` 只唤起已有主窗，不产生第二个托盘/热键实例。
13. 构建与 CI：`npm run typecheck`、`npm test`、`cargo test`、`npm run build` 本地通过；`.dmg` 安装后 ad-hoc 签名验证通过；工作流配置检查无误。

## 13. 实施顺序

1. **风险探针与脚手架**：Vite 标准配置与空白 Tauri 2 窗口跑通；同步验证通知点击回调、Overlay 红绿灯与拖拽、托盘左右键、全局热键注册/注销、Keychain 读写、LaunchAgent 自启六项，确定各平台适配层实现后再铺开。
2. **Rust 核心**：schema/迁移/损坏恢复、DAO、recurrence、todo service、stats、history、exporter、计时；对应 Rust 测试先行或同步补齐。
3. **系统能力与调度**：scheduler、notify、hotkeys、autostart、keychain、AI（providers/parser/settings）、日志、单实例；对应 Rust 测试。
4. **窗口与命令层**：三窗口管理、托盘、应用菜单、事件派发与 `win_main_ready`、全部 `#[tauri::command]` 注册；命令层集成测试/手动冒烟。
5. **渲染层切换**：`lib/api.ts` + `lib/errors.ts` + 事件封装；逐视图替换 `window.api`，窗口 label 路由、Titlebar 拖拽区、QuickAdd 错误处理、MainShell ready 与默认值；类型检查与保留的 Vitest 通过。
6. **清理**：删除 Electron 源码、配置、脚本、依赖与过时测试；更新 package.json、锁文件、tauri 配置、图标与 `.gitignore`。
7. **打包发布与文档**：本地 `npm run build` 产出 `.app`/`.dmg`；更新 CI、README、CHANGELOG；执行 §12.3 手动验收矩阵；修复问题后按用户要求决定提交。

## 14. 风险与应对

| 风险 | 应对 |
|---|---|
| 通知插件不提供点击回调或权限状态 | 以 `UNUserNotificationCenter` 原生 delegate 封装为契约实现；探针阶段先验证点击→`show_main`→`focusTodo` 闭环 |
| Overlay 标题栏红绿灯位置/拖拽区与重设计不贴合 | 窗口创建后用原生 API 调整按钮位置；`data-tauri-drag-region` 仅加在非交互区域；在 12.3 第 1 项验收 |
| LaunchAgent 在较新 macOS 上受后台项/登录项策略影响 | 探针阶段真实开启、注销并重新登录验证；`autostart_get` 始终返回真实状态；失败路径保留错误反馈 |
| ad-hoc 签名每次重构建导致 Keychain 访问提示或拒绝 | 作为 ad-hoc 分发已知行为，失败映射 `AI_NO_KEYRING` 不清空数据；README 说明；在稳定打包产物上验收保存/读取 |
| 本地 Cargo 依赖下载受限或插件版本缺失 | 优先使用本地缓存已有的 Tauri 2.13.x、rusqlite 0.43、dialog/opener 插件；密钥与通知等小依赖若需下载，在步骤 1 即暴露并锁定 `Cargo.lock`；避免引入非必要插件 |
| 业务逻辑从 TS 搬到 Rust 出现语义偏差 | 逐文件对照移植，使用原 Vitest 用例作 Rust 测试蓝本，并保留 TS 纯函数测试作渲染侧护栏 |
| 主窗首次加载/重载导致 `show-main` 事件丢失 | 后端 `main_ready` 标志与待投递队列 + `win_main_ready` 冲刷；通知/快添预填/设置菜单统一走该通道 |
| 托盘计数、暂停与调度跨日不一致 | 调度周期检查每 60 秒兜底刷新计数与过期提醒；数据变更事件统一触发刷新 |
| 窗口几何在显示器变化后落到屏外 | 复用现有可见性判定（与任一显示器工作区相交），失效时回落主显示器默认几何 |
| 默认快捷键/通知文案残留 Windows 口径 | 设置页快捷键默认值改 macOS；`NOTIFY_UNSUPPORTED` 文案改为系统设置 → 通知；手动验收覆盖 |
