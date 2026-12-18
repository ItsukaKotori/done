# Done. 版本更新能力验收记录

- 日期：2026-12-17
- 规格：`docs/superpowers/specs/2026-12-17-tauri-update-design.md`
- 计划：`docs/superpowers/plans/2026-12-17-tauri-update.md`
- 环境：macOS 27（Darwin 27.0.0，arm64）、Node 22、Rust 1.100.1、Tauri 2.13.1
- 分支：`ItsukaKotori/feat-ui-redesign`（工作区未提交；未执行 `git commit` / `git push` / 打 tag / 发布 Release）

## 1. 最终验证命令

```bash
npm run typecheck && npm test && cargo test --manifest-path src-tauri/Cargo.toml && npm run build
```

结果：退出码 0（日志 `/tmp/done-update-verify.log`）。

| 步骤 | 结果 |
|---|---|
| `npm run typecheck` | 通过，无类型错误 |
| `npm test` | 14 个测试文件、131 个测试全部通过（新增 `tests/unit/update.test.ts` 19 个、`tests/unit/release-notes.test.ts` 10 个） |
| `cargo test` | 17 个测试二进制、122 个测试全部通过；其中新增 42 个：`update_state` 8、`update_check` 13、`update_download` 15、`update_commands` 6；既有 80 个保持通过 |
| `npm run build` | 通过；生成 `src-tauri/target/release/bundle/macos/Done.app`（19M，主程序 19,710,672 字节）与 `Done_0.2.0_aarch64.dmg`（6,337,954 字节，6.3M） |

产物校验：

- `lipo -archs Done.app/Contents/MacOS/Done` → `arm64`
- `codesign --verify --deep --strict Done.app` → 通过；`codesign -dv` 显示 `Signature=adhoc`、`Identifier=com.done.todo`
- `CHANGELOG.md` 已通过 `?raw` 内联进渲染包（手动冒烟「更新日志」对话框可见 v0.2.0 的新增更新条目）

## 2. 手工冒烟（打包后的 `Done.app`，全新数据目录）

冒烟前已确认 `~/Library/Application Support/com.done.todo` 不存在、无 Done 进程、`~/Downloads` 无 Done 文件。

| 项目 | 结果 | 证据 / 说明 |
|---|---|---|
| 启动 5 秒后自动检查（发布包） | 通过 | 23:01 启动；`update-state.json` 写入 `{"version":1,"autoCheck":true,"lastCheckAt":"2026-12-17T15:01:57.693Z","latest":null}`，此前无该文件 |
| 真实 GitHub 最新 Release（旧资产 v0.1.0）兼容 | 通过 | 实时 API 返回 `v0.1.0`，资产为 `Done-0.1.0-arm64.dmg`、`Done.Setup.0.1.0.exe`；检查后 `latest: null`、无 error，设置页显示「当前已是最新版本」 |
| 「更新与关于」卡片渲染 | 通过 | 桌面双列布局下通栏位于最末；标题 `UPDATES / 更新与关于`、图标、右上「更新日志」；开关默认开启；关于行显示 `Done. v0.2.0`、`本地优先待办应用`、「检查与下载更新会访问 GitHub，不上传本地数据」 |
| 手动「检查更新」 | 通过 | 点击后 `lastCheckAt` 由 `15:01:57.693Z` 更新为 `15:06:25.429Z`（发起时 UTC 15:06:25），界面保持「当前已是最新版本」，无错误条 |
| 自动检查 24 小时节流（跨重启） | 通过 | 15:06:25 成功检查后退出；23:08 重新启动等待 8 秒（至 15:08:46Z），`lastCheckAt` 保持 `15:06:25.429Z`，未重新请求 |
| 自动检查开关 | 通过 | 点击关闭：界面开关变灰，文件 `autoCheck:false`（`lastCheckAt` 不变）；再次打开：`autoCheck:true`；再次关闭后退出并重新启动等待 7.5 秒：文件仍为 `autoCheck:false`、`lastCheckAt` 未变，说明关闭状态持久化且自动检查被跳过 |
| 「更新日志」对话框 | 通过 | 点击卡片右上「更新日志」打开；标题「更新日志」、副标题「当前版本 0.2.0」；正确渲染 `CHANGELOG.md` 的标题、段落、粗体、行内代码与列表，内容区可滚动；底部按钮「在 GitHub 查看 Release 页面」；按 Escape 关闭并回到设置页 |
| 侧栏「设置」提示点 | 通过（无更新态） | 当前为最新版本时侧栏「设置」仅显示文字与图标，无圆点，无 `有新版本可用` 的 `aria-label` |
| 本地数据与日志 | 通过 | 数据目录仅新增 `update-state.json`（86 字节）、既有 `todo.db` 与实例锁/socket；`done.log` 为 0 字节；未产生下载文件；未写入校验值 |
| 冒烟环境备注 | 有干扰 | 桌面上有全屏视频窗口频繁抢占前台，部分点击首次未落在 Done 窗口（出现视图切换/滚动位置变化）；重新置前后续点击成功，上表状态均以 `update-state.json` 实际内容与截图核对为准 |

冒烟清理：

- 已退出 Done（无 `Done.app/Contents/MacOS/Done` 进程）。
- 已删除 `~/Library/Application Support/com.done.todo`（含 `update-state.json`、`todo.db`、`instance.lock/sock`）、`~/Library/Logs/com.done.todo`、`~/Library/WebKit/com.done.todo`、`~/Library/Caches/com.done.todo`、`~/Library/Preferences/com.done.todo.plist`。
- `~/Downloads` 无 Done 下载文件；未写入 Keychain；未改 LaunchAgent。
- 旧 Electron 目录 `~/Library/Application Support/done`（以及 `~/Library/Application Support/Done.`）未触碰，mtime 仍为 Dec 16 21:31。

## 3. 受当前 Release 状态限制未能真机触发的路径

仓库 GitHub 最新 Release 仍为旧版 `v0.1.0`（无固定名资产），因此在打包应用里无法真实进入「发现新版本 → 更新内容 → 下载进度 → 校验 → 在 Finder 中显示 / 失效打开发布页」界面路径，也无法观察侧栏更新圆点。按约束本次未打 tag、未发布新 Release。上述行为由 Rust 集成测试与前端单元测试用假传输、假时钟、临时目录覆盖：

- `src-tauri/tests/update_check.rs`：发现新版本（Available、latest 字段与资产名 `Done-mac-arm64.dmg` / `Done-mac-arm64.dmg.sha256`、状态落盘）、同版本/旧版本 UpToDate、**旧版 v0.1.0 无固定名资产仍为 UpToDate**、新版本缺固定名资产报 `最新 Release 缺少更新文件`、草稿/预发布/非法 tag/缺少字段/外部 URL 拒绝、自动检查 24h 节流与开关、未打包跳过自动检查、并发检查共享一次请求、失败保留已完成状态且不写 `lastCheckAt`、空可选字段不序列化、启动恢复缓存（Available / UpToDate）。
- `src-tauri/tests/update_download.rs`：成功下载校验后改名（内容一致、无 `.part`）、校验失败删除 `.part` 且不生成 dmg、无效校验文本、无更新时下载报 `当前没有可下载的更新`、取消清理并回到 Available 且无 error、404 刷新 Release 一次后下载新版本、校验文件 404 刷新、二次 404 报 `更新文件已失效，请重新检查更新` 并暴露最新 Release 页面 URL、下载 404 刷新后成功、同名文件 `-2` 后缀且保留旧文件、启动清理 `Done-*.dmg.part`、刷新到无新版本回到 UpToDate、刷新过程取消、并发下载共享一个结果、校验网络失败不误报失效、进度 200ms 节流且补发最终进度。
- `src-tauri/tests/update_commands.rs`：状态读取/检查/自动检查开关持久化/取消、只有校验通过才暴露 reveal 目标、Release URL 白名单、`release_url_for` 缺省与优先最新 Release 页、`should_reveal` 仅在非 Downloaded→Downloaded 为真、`stale_release_url` 仅对失效错误返回允许的 URL。
- `src-tauri/tests/update_state.rs`：版本解析/比较/校验值解析/仓库 URL 白名单（拒绝其他仓库与主机、端口、凭据）、状态 camelCase 读写、version≠1 与坏 JSON 改名 `.corrupt-*` 重置、外部 URL 丢弃 `latest`、缺失字段丢弃 `latest`、notes 截断 20000 字符、并发 flush 后文件仍合法。
- 前端单测：版本比较、checksum 解析、https 校验与 `UpdateStatus` 类型；`releaseNotes` 行内/块级解析（标题、段落、引用、列表、围栏代码块、CRLF、未闭合围栏、原始 HTML 与链接按文本）。

未在真机 GUI 中点击的按钮：「更新内容」（需要存在的 `latest`）、「下载更新 / 取消 / 进度」（同上）、「在 Finder 中显示」（无已校验下载文件）、对话框底部「在 GitHub 打开发布页 / 查看 Release 页面」（避免在冒烟中打开外部浏览器；URL 白名单由测试覆盖）。侧栏圆点（`hasUpdate`）仅由代码路径与测试覆盖语义，未在真机看到显示态。

## 4. 发布流程变更（未执行发布）

- `.github/workflows/release.yml`：
  - `build-mac` 在 `refs/tags/v*` 时用 Node 校验 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 版本等于 tag 去掉前缀 `v`；已用本地 Node 脚本验证一致（0）与不一致（tag `v0.3.0` 时退出 1 并输出差异）两条路径。
  - 构建与 arm64/codesign 校验后新增 `Stage release assets`：从 `Done_${VERSION}_aarch64.dmg` 复制为 `dist/Done-mac-arm64.dmg`，在 `dist/` 内生成 `shasum -a 256 Done-mac-arm64.dmg > Done-mac-arm64.dmg.sha256`（裸文件名），上传两个路径为 artifact `dmg`。
  - `release` 任务改为 `gh release create "$TAG" dist/Done-mac-arm64.dmg dist/Done-mac-arm64.dmg.sha256 --title "Done. $TAG" --notes "$NOTES" --verify-tag`。
  - `ruby -ryaml` 解析工作流通过；未在 GitHub Actions 上实际运行（约束：不推送、不打 tag、不发布）。
- `README.md` 新增功能条目、「更新」小节、`update-state.json` 位置说明；`CHANGELOG.md` 的 `v0.2.0` 小节补充「更新」条目；版本号保持 `0.2.0`。

## 5. 变更文件清单（本功能）

新增：

- `src/shared/update.ts`、`src/shared/releaseNotes.ts`
- `src/renderer/src/lib/useUpdateStatus.ts`、`src/renderer/src/components/ReleaseNotesDialog.tsx`
- `src-tauri/src/update/{mod,version,state,transport,service}.rs`
- `src-tauri/src/commands/update.rs`
- `src-tauri/tests/update_{state,check,download,commands}.rs`
- `tests/unit/update.test.ts`、`tests/unit/release-notes.test.ts`
- `docs/superpowers/specs/2026-12-17-tauri-update-design.md`、`docs/superpowers/plans/2026-12-17-tauri-update.md`、本验收记录

修改：

- `src-tauri/Cargo.toml`（新增 `sha2 = "0.10"`）、`src-tauri/Cargo.lock`（依赖锁定）、`src-tauri/src/lib.rs`、`src-tauri/src/state.rs`、`src-tauri/src/commands/mod.rs`
- `src/renderer/src/lib/api.ts`、`src/renderer/src/views/MainShell.tsx`、`src/renderer/src/views/SettingsView.tsx`、`src/renderer/src/components/Sidebar.tsx`、`src/renderer/src/index.css`
- `.github/workflows/release.yml`、`README.md`、`CHANGELOG.md`

未引入 `tauri-plugin-updater` 或新的前端依赖；未修改既有命令的错误码与文案；未写 `git commit` / `git push`。
