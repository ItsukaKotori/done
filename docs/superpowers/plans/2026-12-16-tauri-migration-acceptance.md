# Done. Tauri 迁移验收报告（任务 16）

- 日期：2026-12-17
- 分支：`ItsukaKotori/feat-ui-redesign`（工作区未提交，未执行 `git commit` / `git push`）
- 验收对象：`src-tauri/target/release/bundle/macos/Done.app`（0.2.0，arm64，ad-hoc 签名）、`src-tauri/target/release/bundle/dmg/Done_0.2.0_aarch64.dmg`
- 环境：macOS 27（Darwin 27.0.0）arm64；Node 22.21.0；Rust 1.100.1；Tauri 2.13.1
- 方法：在全新空数据目录上启动打包后的 `.app`，用 CGEvent / System Events 驱动界面，配合截图、Accessibility 查询、SQLite、Keychain、日志与导出文件核对逐项验证。机器上其他应用持续抢占焦点，且系统通知权限处于拒绝状态，受环境限制无法手动覆盖的条目在对应项中明确标注。
- 验收后清理：见文末「验收后状态」。

## 结果总览

| # | §12.3 项目 | 结果 |
|---|---|---|
| 1 | 首启 | 通过 |
| 2 | 主流程 | 通过（一项跨窗口同步备注） |
| 3 | 快速添加 | 部分通过（IME 真实组合输入未验证） |
| 4 | 长条 | 通过 |
| 5 | 托盘与菜单 | 部分通过（托盘菜单交互未手动验证） |
| 6 | 全局热键 | 通过（修复后复验） |
| 7 | 窗口关闭与驻留 | 部分通过（托盘退出与提醒继续未手动验证） |
| 8 | 提醒与通知 | 部分通过（系统通知权限被拒，实际通知投递未手动验证） |
| 9 | 自启动 | 部分通过（真实重新登录未执行） |
| 10 | 数据与导出 | 通过 |
| 11 | 损坏恢复 | 通过 |
| 12 | 单实例 | 通过 |
| 13 | 构建与 CI | 通过 |

---

## 1. 首启

- 结果：通过
- 操作与证据：
  - 数据目录当时不存在。启动后创建 `~/Library/Application Support/com.done.todo/todo.db`，`PRAGMA user_version` 为 `4`。
  - 新库包含 `todos`、`reminders`、`occurrence_states`、`task_timers`、`settings` 表。
  - 旧 Electron 目录 `~/Library/Application Support/done/` 未改动（mtime 保持 2026-12-16 21:31，应用代码不含对该路径的读写）。
  - 主窗 1200×750，今日视图布局与重设计一致（截图 `/tmp/done-acc-*.png`）。
  - 原生红绿灯按钮存在（`AXCloseButton` / `AXMinimizeButton`），与 36px 标题栏对齐。
  - 标题栏拖拽：从屏幕逻辑坐标 (700, 60) 拖到 (600, 160)，窗口由 (120, 44) 移至 (20, 87)。
- 发现的问题：无
- 修复后复验：不适用

## 2. 主流程

- 结果：通过（备注：已打开的快添窗随主题切换实时变色未直接观察）
- 操作与证据：
  - 新建任务（快添 Enter 创建 id3「晨会」；主窗输入创建并编辑 id4「验收编辑任务」）。
  - 编辑标题、备注（`编辑后的备注`）、标签（`工作`、`验收`）、优先级（高，DB `priority=2`）、日期（2026-12-17）、时间（08:05）、每周重复（`repeat_type=weekly`，`repeat_weekdays=[1,3]`，提醒顺延至 2026-12-21）。
  - 删除任务：编辑对话框 →「删除」→「确认删除」后 DB 中 id2 消失。
  - 完成任务 id1「验收任务：写周报」并查看历史弹层（「晨会」显示 0%、0/1 未完成）。
  - 今日视图、日历视图与展开的 DayPanel、全部任务、统计视图均正常渲染；统计视图加载 `stats.summary()` 后显示摘要/图表。
  - 主题切换：深色主题下主窗、新打开的快添窗、长条均为深色；随后恢复为 `system`。
  - 备注：已打开的快添窗在失焦时即隐藏，未能连续截图观察其与主窗同时实时换色；主题变更事件按代码路径广播至 `main`、`strip`、`quickadd` 三窗。
- 发现的问题：无
- 修复后复验：不适用

## 3. 快速添加

- 结果：部分通过（IME 真实组合输入未逐字验证）
- 操作与证据：
  - 默认热键 `Alt+Cmd+A` 唤起快添窗：560×160，位于光标所在显示器居中位置（实测约 (440, 386)）。
  - 剪贴板粘贴中文「晨会 9:30 每天 紧急 #工作」，规则预览正确；Enter 创建 id3（`priority=2`、`due_date=2026-12-17`、`time_of_day=09:30`、`repeat_type=daily`、`tags=["工作"]`）。
  - 输入「评审 #工作」后 `Cmd+Enter` 打开主窗编辑对话框并预填标题与标签，取消关闭。
  - Esc 隐藏快添窗；真实鼠标点击主窗区域（快添窗失焦）后快添窗隐藏，主窗仍为 1 个 AX 主窗口。
  - AI：设置页开启开关（DB `ai_enabled=true`）；保存测试 key 提示「API Key 已加密保存」，输入框清空，界面显示「已保存 · …1234」，Keychain 中 `com.done.todo` / `ai_api_key` 存在条目，DB 的 `settings` 无 key 字段；点击「测试连接」约 3 秒后显示错误 toast「API Key 无效或无权限」（假 key 被服务端 401 拒绝）；随后关闭 AI 开关。
  - 重新打包（ad-hoc 签名变化）后首次打开设置页读取旧钥匙串条目，macOS 弹出「Done 想要使用你储存在钥匙串中的 com.done.todo 中的机密信息」授权弹窗；点击「拒绝」后界面显示「未保存」。用 CLI 删除旧条目后，在最终构建上重新保存测试 key，toast、`已保存 · …1234` 与 Keychain 条目均恢复正常。该行为属于规格风险表列出的 ad-hoc 签名已知行为，已补充写入 `README.md`。
  - 限制：未使用输入法逐键组合并断言 `compositionstart/end`；仅以粘贴中文验证输入与非 ASCII 文本路径。测试 key 为假值 `sk-acceptance-test-1234`，验收后已删除。
- 发现的问题：
  1. ad-hoc 重签名后读取旧 Keychain 条目触发系统授权弹窗（规格已列为已知行为，README 原先只说明首次打开需右键，未提及此提示）。
- 修复后复验：
  - README「API Key 安全」补充 ad-hoc 重构建后的钥匙串授权与「拒绝」后果说明；最终构建上重新保存 key 成功、尾 4 位提示正常。
  - 验收后删除测试 keychain 条目。

## 4. 长条

- 结果：通过
- 操作与证据：
  - 主窗「收起为长条」→ 长条 600×32，位于屏幕底部附近 (420, 29)。
  - 点击右端展开箭头 → 600×380，DB `strip_geometry` 更新为 `{"expandedH":380,"w":600,"x":420,"y":29}`；再次收起。
  - 拖拽移动后 y=384；拖拽右边缘缩放，宽 600→722；DB 几何同步更新。
  - 展开状态下点击其他窗口（失焦）自动收起为 32 高。
  - `Alt+Cmd+S` 在主窗与长条之间来回切换。
  - 重启后几何恢复为 (420, 384, 722, 32)。
  - 退出后向 DB 写入屏外几何 `x=5000, y=5000`，重新启动并唤起长条，回落默认几何 (420, 29, 600, 32)。
- 发现的问题：无
- 修复后复验：不适用

## 5. 托盘与菜单

- 结果：部分通过（托盘菜单交互受环境限制未手动验证）
- 操作与证据：
  - 菜单栏存在 Done 托盘项：Accessibility 中为 `menu bar 2` 的 `AXMenuBarItem`（`AXMenuExtra`），frame (833, 2, 34, 24)，`AXHelp` 为 `Done.`；托盘图标资源为 16×16 模板 alpha 点阵。
  - 应用菜单 `Cmd+,` 打开设置页（今日页与设置页均验证）。
  - Dock 点击：普通启动后点击 Dock 图标恢复/聚焦主窗；`Cmd+W` 隐藏后点击 Dock 图标恢复主窗（1 个窗口 1200×750）。
  - 使用真实 CGEvent 左键/右键点击托盘图标、`AXPress`、`AXShowMenu` 均未能展开托盘菜单或恢复主窗；该机器菜单栏图标拥挤（存在 `»` 溢出区域）且合成事件未命中，因此以下项目未手动验证：模板图标明暗显示、托盘左键唤起主窗、右键菜单实时计数、暂停 1 小时弹框与静默行为、托盘「退出 Done.」。
  - 对应代码路径已审阅：`tray.rs` 菜单项 `open` / `today-count`（`今日待办：{count} 条`，禁用）/ `pause`（「暂停所有提醒 1 小时」，弹框标题「提醒已暂停」，正文「1 小时内的提醒将静默处理，过期项在恢复后补发。」）/ `quit`（`app.exit(0)`），左键 Up 调用 `show_main(None)`；调度器相关逻辑有 Rust 单元测试。
- 发现的问题：无代码缺陷证据；环境限制导致无法确认托盘交互。
- 修复后复验：不适用

## 6. 全局热键

- 结果：通过（修复后复验）
- 操作与证据：
  - 默认热键：`Alt+Cmd+A` 打开快添窗（2 个窗口，其中快添窗 560×160）；`Alt+Cmd+W` 在 `Cmd+W` 隐藏主窗后恢复主窗；`Alt+Cmd+S` 在主窗与长条间切换（修复前构建验证，后端未改动）。
  - 修改为 `Ctrl+Cmd+9`：设置页录制成功（DB `quickadd_shortcut="Ctrl+Super+9"`），立即生效（新组合打开快添窗，旧 `Alt+Cmd+A` 不再打开），重启后保留（修复前构建验证）。
  - **发现的问题（已修复）**：`HotkeyRecorder` 原先直接取 `e.key` 作为主键。macOS 上按住 Option 会改写 `e.key`（如 Option+A 得到 `å`），录制 `Alt+Cmd+A` 等默认组合时生成非 ASCII 加速键，后端校验失败并提示 `快捷键注册失败（被占用或格式无效），已保留原设置`，导致无法通过界面录制任何 Option+字母组合或改回默认热键。
- 修复后复验：
  - 修复内容：新增 `src/renderer/src/lib/hotkey.ts`（`acceleratorKeyFromEvent` 优先用与键盘布局无关的 `e.code` 映射 `KeyA`→`A`、`Digit9`→`9`、标点与功能键；忽略只按修饰键；无 `code` 时回退 ASCII `e.key`）；`src/renderer/src/components/HotkeyRecorder.tsx` 改用该函数；新增 `tests/unit/hotkey-accelerator.test.ts`（9 项）。
  - 修复后的构建上录制 `Ctrl+Cmd+9` 成功（DB `"Ctrl+Super+9"`），再录制 Option+Cmd+A 成功：toast「快捷键已更新为 Alt+Cmd+A」，设置页显示 `Alt+Cmd+A`，DB `"Alt+Super+A"`（页面展示时将 Super 显示为 Cmd）。
  - 立即生效：`Alt+Cmd+A` 打开快添窗（2 个窗口，560×160），Esc 隐藏；`Alt+Cmd+W` 恢复被 `Cmd+W` 隐藏的主窗。
  - 重启保留：最终构建重启后使用 DB 中 `"Alt+Super+A"` 注册并生效。
  - 冲突与错误回退：修复前构建上非法格式触发过 toast「快捷键注册失败（被占用或格式无效），已保留原设置」，录制器保持录制态，DB 与旧热键不变、旧热键仍可唤起快添窗。修复后构建上尝试录制已被占用的组合（本应用 `Alt+Cmd+W`；以及外部辅助进程用 Carbon `RegisterEventHotKey` 占用的 `Cmd+Opt+Shift+F12`）：录制器保持录制态、DB 不变，取消后原 `Alt+Cmd+A` 热键仍生效；由于 macOS 将已注册的全局热键优先消费，网页收不到对应 keydown，未在界面上观察到错误 toast。后端 `HOTKEY_CONFLICT` 文案与保留原热键的行为由 Rust `hotkeys` 单元测试覆盖。

## 7. 窗口关闭与驻留

- 结果：部分通过（托盘退出与「提醒继续」未手动验证）
- 操作与证据：
  - 红色关闭按钮点击后主窗隐藏：AX 窗口数 0，进程存活；点击 Dock 图标恢复主窗。
  - `Cmd+W`：AX 窗口数 0，进程存活；点击 Dock 图标或按 `Alt+Cmd+W` 恢复主窗。
  - `Cmd+Q`：进程退出（`pgrep` 无结果），重新启动为新 PID。
  - 未手动验证：托盘「退出 Done.」；驻留期间提醒继续送达（受系统通知权限拒绝限制，见第 8 项）。
- 发现的问题：无（未验证项为环境限制）
- 修复后复验：不适用

## 8. 提醒与通知

- 结果：部分通过
- 操作与证据：
  - 验收机器上系统通知权限为拒绝状态：设置页显示「系统通知权限已关闭」告警与「打开系统通知设置」按钮。
  - 点击「打开系统通知设置」后启动系统设置并直达「通知」面板（验收后已退出系统设置）。
  - 点击「发送测试通知」显示 toast「系统通知不可用，请到系统设置 → 通知 中开启 Done. 的通知权限」。
  - 「通知声音」切换：DB `notify_sound` 由 false 变为 true，界面状态一致。
  - 限制：未修改系统通知权限，因此以下项目未在 GUI 中手动验证：未来 1 分钟任务准点通知、多条过期合并汇总与过期计数标题、点击通知显示主窗并定位任务、`notify_sound=false` 静音效果。调度器、通知器与静默逻辑由 Rust 单元测试覆盖。
- 发现的问题：无代码缺陷证据；权限拒绝路径工作正常。
- 修复后复验：不适用

## 9. 自启动

- 结果：部分通过（真实注销重新登录未执行）
- 操作与证据：
  - 开启自启动：写入 `~/Library/LaunchAgents/com.done.todo.plist`，含 `Label=com.done.todo`、`ProgramArguments=[<应用二进制路径>, "--hidden"]`、`RunAtLoad=true`、`KeepAlive=false`；DB `autostart=true`。
  - 关闭自启动：plist 被移除，DB `autostart=false`；验收后检查 plist 不存在。
  - 设置页状态读取真实 plist（新空库下显示关闭）。
  - 直接以 `--hidden` 启动二进制：进程存活、AX 窗口数 0（后台静默）；`--hidden` 启动日志见 `/tmp/done-hidden-launch.log`。
  - 备注（规格行为）：按 §7.2「首次激活事件在 `--hidden` 启动时吞掉」，`--hidden` 启动后第一次点击 Dock 图标不显示主窗（仍为 0 窗口），第二次点击才显示主窗。普通启动及 `Cmd+W` 隐藏后首次点击 Dock 即可恢复。该行为与规格和计划一致，记录为已知体验限制。
  - 限制：未真正注销并重新登录验证 LaunchAgent 触发；仅验证 plist 内容与 `--hidden` 启动行为。
- 发现的问题：`--hidden` 启动后首次 Dock 点击被吞一次（规格有意行为）。
- 修复后复验：不适用

## 10. 数据与导出

- 结果：通过
- 操作与证据：
  - 「打开所在文件夹」：打开 Finder 窗口定位到 `com.done.todo` 数据目录。
  - 导出数据：打开原生保存面板（标题「导出任务数据」，默认文件名 `done-2026-12-17.json`）；按 Esc 取消后无文件生成、无错误提示。
  - 再次导出并保存至 `/tmp/done-2026-12-17.json`（2421 字节）：JSON 解析通过，含 `format: "done-export"`、`version: 1`、`schemaVersion: 4`、`appVersion: "0.2.0"`、`data.{todos, occurrenceStates, timers, settings}`；无 `reminders` 字段；`settings` 与全文件不含 `sk-` 或 `api_key` 字段。
  - 导出日志：保存面板默认文件名 `done-log-2026-12-17.log`，保存至 `/tmp/done-log-2026-12-17.log`；日志为空（0 字节）时导出文件为 0 字节且与源文件一致。
  - 损坏恢复产生 WARN 日志后再次导出日志，`/tmp/done-log-2026-12-17.log`（121 字节）内容与 `~/Library/Logs/com.done.todo/done.log` 完全一致：
    `2026-12-17 22:25:17.312 [WARN] done_lib: 数据库损坏，已重命名为 todo.db.corrupt.1797517517311 并新建空库`
  - 备注：日志仅在写入 WARN/ERROR 时产生内容，正常启动时日志文件为 0 字节；日志导出取消未单独复测（数据导出取消已验证）。
- 发现的问题：无
- 修复后复验：不适用

## 11. 损坏恢复

- 结果：通过
- 操作与证据：
  - 退出应用，备份验收 DB 至 `/tmp/done-acceptance-db-backup-1797517511.db`，将 `todo.db` 覆写为 73 字节非 SQLite 文本。
  - 启动 `.app` 后：
    - 原文件被改名为 `todo.db.corrupt.1797517517311`（73 字节保留）。
    - 新建 `todo.db`（53248 字节），`user_version=4`，`todos` 0 行、`settings` 3 行。
    - 主窗上弹出原生警告对话框：标题「数据库已修复」，正文「原数据库已损坏，已改名为 todo.db.corrupt.1797517517311 并新建空数据库。」，点击 OK 关闭。
    - 日志文件追加一条 WARN：`数据库损坏，已重命名为 todo.db.corrupt.1797517517311 并新建空库`。
  - 关闭警告后通过主窗输入框新建任务「损坏恢复后新建任务」，DB 写入 `id=1, due_date=2026-12-17`，应用正常可用。
  - 随后再次导出日志得到上述 121 字节文件，与源日志一致。
- 发现的问题：无
- 修复后复验：不适用

## 12. 单实例

- 结果：通过
- 操作与证据：
  - 应用运行中（PID 21778），执行 `open -n Done.app` 强制第二次启动：仍只有 PID 21778 一个进程、1 个主窗，数据目录无第二个锁。
  - `Cmd+W` 隐藏主窗（0 窗口）后再次 `open -n Done.app`：仍为同一 PID 21778，已有主窗被唤起（1 个窗口，1200×750）。
  - 未产生第二个托盘或热键注册实例。
- 发现的问题：无
- 修复后复验：不适用

## 13. 构建与 CI

- 结果：通过
- 最终验证命令：`npm run typecheck && npm test && cargo test --manifest-path src-tauri/Cargo.toml && npm run build`，退出码 0（完整日志 `/tmp/done-acceptance-final-verify.log`）。
  - `npm run typecheck`：通过，无类型错误。
  - `npm test`：Test Files 12 passed (12)，Tests 102 passed (102)。
  - `cargo test --manifest-path src-tauri/Cargo.toml`：13 个测试批次全部 ok，共 80 passed，0 failed，0 ignored。
  - `npm run build`：Vite 构建成功（313ms，仅有 chunk >500 kB 的非阻断提示）；release 编译 12.85s；产出：
    - `src-tauri/target/release/bundle/macos/Done.app`（18.51 MiB）
    - `src-tauri/target/release/bundle/dmg/Done_0.2.0_aarch64.dmg`（6.20 MiB，6505173 字节）
- 签名与架构：
  - `lipo -archs Done.app/Contents/MacOS/Done` → `arm64`。
  - `codesign --verify --deep --strict Done.app` → 退出码 0（valid on disk / satisfies its Designated Requirement）。
  - `codesign -dv --verbose=2`：`Identifier=com.done.todo`、`Format=app bundle with Mach-O thin (arm64)`、`Signature=adhoc`、`TeamIdentifier=not set`、`flags=0x2(adhoc)`。
  - 挂载 `.dmg` 后内含 `Done.app` 与 `Applications` 符号链接；卷内 `.app` 同样为 `arm64` 且 `codesign --verify --deep --strict` 退出码 0；验证后已 `hdiutil detach`。
  - 将卷内 `Done.app` 复制至 `/tmp/done-dmg-copy/Done.app` 并卸载卷后启动：进程路径 `/private/tmp/done-dmg-copy/Done.app/Contents/MacOS/Done`，主窗 1200×750 正常显示已有数据。
  - `spctl --assess --type execute --verbose=2` 对该副本返回 `rejected`（退出码 3）：应用为 ad-hoc 签名、无开发者证书、未公证，符合 README 说明。
  - 额外为副本写入 `com.apple.quarantine` 属性后 `open`：在本机 macOS 27 上经 App Translocation 路径启动成功，未弹出 Gatekeeper 对话框，也未出现「已损坏」；右键 → 打开路径未单独自动化验证（README 已说明）。
- 工作流与文档：
  - `.github/workflows/release.yml` YAML 解析通过，jobs 为 `build-mac`、`release`；内容按计划重写为仅 macOS arm64（`macos-15`，`aarch64-apple-darwin`，arm64 与 ad-hoc 校验，上传 dmg，按 CHANGELOG 生成 release notes）。仅做本地静态检查，未在 GitHub Actions 上实际运行。
  - `README.md` 包含功能、系统要求、开发命令、数据与日志位置、API Key 安全（含 ad-hoc 重签名钥匙串授权说明）、构建与签名、提醒与系统权限；`CHANGELOG.md` 已在 `v0.1.0` 上方加入 `v0.2.0 - 2026-12-16` 小节且保留历史条目。
- `git status --short`：共 118 项，均为本次迁移（删除 Electron 源码/测试、修改配置与渲染层、新增 `src-tauri/`、README、迁移计划/规格/验收文档、`lib/hotkey.ts` 与新测试）及既有 UI 重设计改动（`package-lock.json` 为验收前已有修改）。`git check-ignore -v` 确认 `dist/`、`src-tauri/target/`、`src-tauri/gen/` 被忽略，无构建产物进入版本控制。
- 发现的问题：无
- 修复后复验：不适用

---

## 已知限制与备注

- 托盘菜单交互（左键唤起、右键实时计数、暂停 1 小时弹框/静默、托盘退出）与托盘图标明暗显示因菜单栏拥挤、合成点击无法命中而未手动验证；相关代码路径已审阅，调度暂停逻辑有 Rust 测试。
- 系统通知权限在验收环境为拒绝状态，未修改权限；实际通知投递、过期合并标题计数、点击通知定位与静音效果未手动验证；权限告警、跳转系统设置、测试通知错误 toast 与声音开关持久化已验证。
- 真实输入法组合输入未逐字验证（使用剪贴板粘贴中文覆盖输入路径）。
- 真实注销重新登录未执行；已验证 LaunchAgent plist 内容、开关移除及 `--hidden` 静默启动。按规格 §7.2，`--hidden` 启动后首次 Dock 点击被吞一次。
- ad-hoc 重签名后读取旧 Keychain 条目会触发 macOS 授权弹窗（规格已知行为，README 已补充说明）；验收用假 key 已删除。
- 日志仅在 WARN/ERROR 时写入内容，正常启动时日志文件为 0 字节。
- Gatekeeper：`spctl` 拒绝 ad-hoc 应用属预期；本机写入 quarantine 后仍可经 App Translocation 启动，未复现「已损坏」提示。

## 验收后状态

- 已退出所有 Done 进程与辅助进程；关闭验收期间打开的 Finder 窗口与系统设置。
- 已删除测试 Keychain 条目（`security delete-generic-password -s com.done.todo -a ai_api_key`）。
- 已确认 `~/Library/LaunchAgents/com.done.todo.plist` 不存在。
- 已删除验收产生的数据与状态：`~/Library/Application Support/com.done.todo`、`~/Library/Logs/com.done.todo`、`~/Library/WebKit/com.done.todo`、`~/Library/Caches/com.done.todo`、`~/Library/Preferences/com.done.todo.plist`。下次启动为全新空库首次启动。
- 旧 Electron 目录 `~/Library/Application Support/done/` 未触碰。
- 验收证据（截图、导出文件、命令日志）保留在 `/tmp/done-acc-*.png`、`/tmp/done-2026-12-17.json`、`/tmp/done-log-2026-12-17.log`、`/tmp/done-acceptance-final-verify.log`。
