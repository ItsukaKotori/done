# Done.

Done. 是一款本地优先的 macOS 桌面待办应用：常驻菜单栏托盘，支持每日提醒、月历、重复任务、任务计时和全局快捷键快速添加。数据只保存在这台电脑上。

## 功能

- **任务管理**：创建、编辑、删除任务，支持标签、三级优先级和备注。
- **重复任务**：每天、每周（自选星期）、每月（按日期或第 N 个周几）和自定义间隔，可单独跳过或恢复某一天，并查看完成记录。
- **多个视图**：今日、日历（月视图与日面板）、全部任务、统计，以及可贴边的迷你长条。
- **快速添加**：全局热键呼出快添窗，输入时即时解析日期、时刻、重复、标签和优先级，回车即建；`Cmd+Enter` 打开预填编辑器。
- **AI 增强解析**：可在设置中配置服务商和密钥，用自然语言描述生成更完整的任务；密钥只保存在 macOS 钥匙串，未启用或失败时自动回退到本地规则。
- **提醒**：到点系统通知，点击定位任务；睡眠唤醒后补发错过的提醒；可从托盘暂停一小时。
- **任务计时**：为任务计时，并在统计页汇总。
- **数据**：支持导出任务数据 JSON 和复制日志。
- **版本更新**：启动后自动检查 GitHub 最新 Release，也可在设置里手动检查；应用内查看更新内容与更新日志，下载 dmg 并校验 SHA-256 后在 Finder 中显示，由用户手动替换安装。

## 系统要求

- macOS（Apple Silicon，arm64）
- Node.js ≥ 22.12
- Rust stable（通过 rustup 安装）
- Xcode Command Line Tools

## 开发

```bash
npm install
npm run dev        # Tauri 开发模式（自动启动 Vite 前端）
npm run dev:web    # 仅启动 Vite 前端
npm run typecheck  # TypeScript 类型检查
npm test           # Vitest 单元测试
cargo test --manifest-path src-tauri/Cargo.toml
```

## 数据与日志

- 数据库：`~/Library/Application Support/com.done.todo/todo.db`
- 日志：`~/Library/Logs/com.done.todo/done.log`
- 更新状态：`~/Library/Application Support/com.done.todo/update-state.json`
- 旧 Electron 目录 `~/Library/Application Support/done/` 不再读取或写入；v0.2.0 使用全新空数据库，不自动迁移旧数据。

## 更新

- 发布包启动 5 秒后自动检查 GitHub 最新 Release，最多每 24 小时一次；可在「设置 → 更新与关于」关闭自动检查，或随时手动「检查更新」。开发构建不自动检查。
- 发现新版本时只在应用内提示，不自动下载、不自动安装；可先查看「更新内容」（Release 正文）与「更新日志」（内置 `CHANGELOG.md`）。有新版本时侧栏「设置」会显示小圆点。
- 点击「下载更新」后下载 `Done-mac-arm64.dmg` 与 `Done-mac-arm64.dmg.sha256`，流式显示进度并可取消；SHA-256 校验通过后才保存为 `~/Downloads/Done-<tag>-mac-arm64.dmg` 并在 Finder 中显示。
- 安装步骤：退出 Done.，打开下载好的 dmg，把 Done 拖进「应用程序」并替换旧版本。
- 检查与下载只访问 `https://api.github.com/repos/ItsukaKotori/done/releases/latest` 与 `https://github.com/ItsukaKotori/done/...`，不携带 token，不上传任何本地数据或 API Key；校验值只保留在内存中，不写入状态文件。
- 仅仓库发布的固定名资产参与更新；历史 `v0.1.0` 使用旧资产名（`Done-0.1.0-arm64.dmg`），不会作为更新下载。
- `update-state.json` 保存自动检查开关、上次检查时间与最近发现的版本；文件损坏时会改名为 `update-state.json.corrupt-<时间戳>` 并重置为默认状态。

## API Key 安全

AI API Key 只保存在 macOS 钥匙串（service `com.done.todo`，account `ai_api_key`），不写入 SQLite 数据库、导出文件或日志。界面上只显示经掩码处理的末 4 位提示。

应用使用 ad-hoc 签名，每次重新构建后签名会变化：新构建首次读取此前保存的钥匙串条目时，macOS 可能弹出授权提示；选择「拒绝」不会删除条目，界面会显示「未保存」，可在设置页重新保存。

## 构建与签名

```bash
npm run build
```

构建产物位于 `src-tauri/target/release/bundle/macos/Done.app` 与 `src-tauri/target/release/bundle/dmg/Done_0.2.0_aarch64.dmg`。应用使用 ad-hoc 签名，未做开发者签名与公证，首次打开需要右键点击应用选择「打开」。仅支持 macOS arm64。

## 提醒与系统权限

首次启动会请求系统通知授权。权限被拒绝时，设置页会显示告警，并提供「打开系统通知设置」按钮跳转到系统设置。
