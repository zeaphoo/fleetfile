# FleetFile 桌面壳

`app/` 是一个独立的 Cargo workspace（根 workspace 已 `exclude = ["app", "xapp"]`），
用 Tauri 2 启动并监督仓库里的 `fleetfile` 二进制。文件管理逻辑、HTTP API 与 Web UI
都不在这里。

这是一个**前台应用**：没有托盘图标，关闭主窗口就是退出（还有终端会话或文件操作
在跑时先弹原生对话框确认），第二个实例只会把已有窗口提到前面。

## 组成

```text
src/main.rs        Builder、单实例、RunEvent（退出请求）
src/config.rs      数据目录、端口、定位 fleetfile/web 目录、健康确认
src/prefs.rs       desktop.toml（只有 port，schema 2）
src/desktop.rs     desktop.log
src/supervisor.rs  spawn / 事件解析 / 健康轮询 / 退避重启 / 进程树清理
src/quit.rs        关窗即退出：有任务在跑时确认，然后清理进程树
src/http.rs        最小 loopback 客户端（心跳 / running）
src/i18n.rs        壳文案（en / zh-CN，跟随系统与页面语言）
src/watchdog.rs    渲染器心跳看门狗（页面卡死时重建主窗口）
src/window.rs      splash、主窗口、关窗守卫、状态注入
src/commands.rs    仅 splash 可用的 desktop_action
ui/index.html      内置 splash/错误页（无构建步骤）
capabilities/      只授权 splash 的 allow-desktop-action
```

## 与 fleetfile 的契约

- 启动参数：
  `--hostname 127.0.0.1 --port <port> --web-dir <资源目录>/web --data-dir <app data>/data --exit-on-stdin-eof`。
- stdout 只读生命周期事件：`fleetfile: assets ...`、`fleetfile: listening addr=...`、
  `fleetfile: bind-failed kind=...`；其余行原样进日志。
- stderr 走管道，只写 `<app data>/fleetfile.log`（启动时 >5 MB 轮转）。
- 创建主窗口前请求 `/api/health`，必须返回 `"name":"fleetfile"`；否则视为端口被
  陌生程序占用，不加载页面。
- 页面每秒 `POST /api/desktop/alive?client=main&lang=<fleetfile:lang>`；看门狗读
  `GET /api/desktop/alive` 的 `ageMs`，超过 8 秒判定渲染器卡死并重建窗口。
- 退出前壳读 `GET /api/desktop/running`：`sessions`（终端会话）与 `operations`
  （复制/移动/压缩/解压/摘要/比较/查重）都为空时直接退出，否则弹原生确认框；
  确认框语言取同一响应里的 `lang`（页面当前语言）。
- 壳退出或崩溃时 stdin 管道关闭，`fleetfile` 通过 `--exit-on-stdin-eof` 优雅退出；
  Unix 上子进程在独立 session 里，退出时整组 `SIGTERM`→`SIGKILL`；
  Windows 上用 Job Object（`KILL_ON_JOB_CLOSE`）。

主窗口加载 `http://127.0.0.1:<port>/`，使用原生装饰，**没有任何 Tauri IPC 权限**。
只有内置 splash（local origin）可以调用 `desktop_action("retry"|"quit"|"open-log")`。

## 开发

```bash
cargo build -p fleetfile --release    # 或 debug：cargo build -p fleetfile
cd web && pnpm build                  # debug 壳从仓库 web/dist 读 UI
cd app && cargo tauri dev
```

UI 热更新：`cd web && pnpm dev`，然后在 debug 构建下设置
`FLEETFILE_DESKTOP_URL=http://127.0.0.1:3381/`。该模式跳过 spawn 与监督。

## 打包

```bash
./scripts/check-desktop-version.sh
./scripts/package-desktop.sh          # 当前平台
./scripts/package-linux-app.sh        # deb + rpm + AppImage
./scripts/package-mac.sh              # .app + dmg
./scripts/package-windows.sh          # NSIS + MSI（Git Bash）
```

脚本会把 release 版 `fleetfile` 复制成 `app/fleetfile`（Windows 为 `.exe`），
用临时 `--config` 注入 `bundle.resources`（`fleetfile`、`web/`、`LICENSE`），
再调用 `cargo tauri build`。这些临时文件已在根 `.gitignore` 中忽略。

## 数据目录

Linux 为 `~/.local/share/app.fleetfile.desktop/`（macOS/Windows 由 Tauri 按
identifier 解析）：

- `desktop.toml`：桌面偏好（schema 2，只有 `port`；旧的 `autostart` /
  `close_to_tray` 会被忽略，启动时还会摘掉托盘时代遗留的登录项）；
- `data/preferences.db`：传给 `fleetfile --data-dir` 的偏好库；
- `fleetfile.log`：子进程 stdout 事件与 stderr；
- `desktop.log`：壳自身的偏好/自启动错误。

## 退出机制

- 关闭主窗口：无任务直接退出；有任务（终端会话或文件操作）先弹确认框，
  取消则窗口原样保留。
- macOS Cmd+Q / 注销：`RunEvent::ExitRequested` 里先拦下，有任务时走同一个确认
  流程；没有主窗口（看门狗正在重建）时静默拦下。
- 壳自己拆窗（看门狗、失败页、崩溃重启）用 `destroy()`，并且先立 splash 再拆
  控制台，避免窗口数归零被系统当成用户关窗。
- 退出清理复用 `Supervisor::shutdown()`：Unix 向进程组发 SIGTERM、5 秒后
  SIGKILL；Windows 关闭 Job Object；另外 `--exit-on-stdin-eof` 保证壳异常死亡时
  服务端也会退出。

## 已知边界

- 不提供 frameless 标题栏和窗口控制桥。
- 端口冲突时不自动换端口（稳定 origin 优先，改 `desktop.toml` 的 `port` 后重启）。
- 未签名/未公证的 macOS 包会被 Gatekeeper 拦截；release workflow 通过 Secrets
  导入证书并公证（见 `packaging/README.md`）。
