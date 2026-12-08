# Changelog

All notable changes are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versioning follows
[Semantic Versioning](https://semver.org/). Release tags are `v<version>`.
English section first, 中文在后。

## [0.1.0] - 2026-12-08

### English

**The desktop app is now a Tauri shell that ships the server inside the
installer.** Before this release the desktop app was an Electron wrapper that
expected a locally built server binary and a pre-built web bundle. Users can now
install one package per platform, launch "FleetFileApp", and get a working file
manager: the shell starts the bundled `fleetfile` server, waits until it is
healthy, and then opens the UI in the system webview.

#### Added

- Desktop installers for Linux (`.deb`, `.rpm`, `.AppImage`), macOS (`.dmg`) and
  Windows (NSIS `.exe`, `.msi`). Each package contains the shell, the `fleetfile`
  server and the web UI, so no Rust toolchain, Node.js or web build is needed
  after installing.
- Shell supervision: health check before showing the window (`/api/health` must
  report `"name":"fleetfile"`), 20 s startup deadline, up to 5 backoff restarts
  after a crash, log rotation, and full child-process-tree cleanup on quit or
  signal. If the port is taken by another program the shell refuses to load a
  stranger's page and shows an actionable error instead.
- Tray menu (status, open, restart, start at login, close to tray, quit), a
  splash/error window with retry / open-log / quit, and a renderer watchdog that
  rebuilds the window when its heartbeat stops.
- Server lifecycle contract for the shell: `--hostname`, `--port`, `--web-dir`,
  `--data-dir`, `--exit-on-stdin-eof`, `-h/--help`, `-V/--version`, plus
  `fleetfile: `-prefixed lifecycle events on stdout.
- CI (format, build, unit tests, UI build, version and script checks) and a
  tag-driven release workflow with a three-platform build matrix; macOS signing
  and notarization are configured via repository secrets.

#### Changed

- **The server binary and crate are renamed `fleetfile-server` → `fleetfile`.**
  Scripts that called `cargo run -p fleetfile-server` or used the old binary name
  must be updated (`cargo run -p fleetfile`).
- The server no longer relies solely on `FLEETFILE_PORT` / `FLEETFILE_WEB_DIR`;
  flags win when provided, and the environment variables remain supported.
- Folder compare only reports `modified` for files whose content actually
  differs. Files with identical bytes but different modification times (for
  example copied by a different tool) are now `same`; previously they were
  flagged as modified.
- The Electron shell is kept for reference in `xapp/` (product name
  `FleetFileXApp`); it is no longer the shipped desktop app.
- Desktop data layout: `desktop.toml`, `data/preferences.db`, `fleetfile.log` and
  `desktop.log` live under the app data directory
  (`~/.local/share/app.fleetfile.desktop/` on Linux).

#### Upgrade notes

- Stop any old `fleetfile-server` process before launching the new app; the port
  is fixed (default `3380`) so the webview origin stays stable.
- A port conflict can be resolved by editing `port` in `desktop.toml` and
  restarting the app.
- macOS builds are only notarized when signing secrets are configured;
  unsigned builds are blocked by Gatekeeper.

---

### 中文

**桌面端改为 Tauri 壳，并把服务端打进安装包。** 此前桌面端是 Electron 外壳，
需要用户自己编译服务端、自己构建 Web UI。现在每个平台只需安装一个包，打开
“FleetFileApp”即可使用：外壳启动内置 `fleetfile` 服务、确认健康后，再用系统
webview 打开界面。

#### 新增

- Linux（`.deb`、`.rpm`、`.AppImage`）、macOS（`.dmg`）、Windows（NSIS `.exe`、
  `.msi`）安装包，内含桌面壳、`fleetfile` 服务端与 Web UI，安装后无需 Rust /
  Node.js / 前端构建。
- 外壳的进程管理：显示窗口前先做健康检查（`/api/health` 必须返回
  `"name":"fleetfile"`）、20 秒启动期限、崩溃后最多 5 次退避重启、日志轮转、
  退出或收到信号时清理整个子进程树。端口被其他程序占用时拒绝加载陌生页面，
  并给出可操作的错误提示。
- 托盘菜单（状态 / 打开 / 重启 / 开机自启动 / 关闭到托盘 / 退出）、splash
  错误页（重试 / 打开日志 / 退出）、渲染器心跳停止时自动重建主窗口的看门狗。
- 供外壳使用的服务端契约：`--hostname`、`--port`、`--web-dir`、`--data-dir`、
  `--exit-on-stdin-eof`、`-h/--help`、`-V/--version`，以及 stdout 上
  `fleetfile: ` 前缀的生命周期事件。
- CI（格式化、编译、单测、UI 构建、版本与脚本检查）与 tag 驱动的三平台发布
  workflow；macOS 签名与公证通过仓库 Secrets 配置。

#### 变更

- **服务端二进制与 crate 由 `fleetfile-server` 更名为 `fleetfile`。** 仍在使用
  `cargo run -p fleetfile-server` 或旧二进制名的脚本需要改为
  `cargo run -p fleetfile`。
- 服务端不再只依赖 `FLEETFILE_PORT` / `FLEETFILE_WEB_DIR`：命令行参数优先，环境
  变量继续可用。
- 文件夹比较只有内容真正不同才报 `modified`。字节相同但修改时间不同的文件
  （例如用别的工具复制过）现在判为 `same`，此前会被误报为已修改。
- Electron 壳保留在 `xapp/` 作对照（显示名 `FleetFileXApp`），不再是随包发布的
  桌面端。
- 桌面数据位置：`desktop.toml`、`data/preferences.db`、`fleetfile.log`、
  `desktop.log` 都位于应用数据目录（Linux 为
  `~/.local/share/app.fleetfile.desktop/`）。

#### 升级提示

- 启动新应用前先退出旧的 `fleetfile-server` 进程；端口固定（默认 `3380`）以保证
  webview 的 origin 稳定。
- 端口冲突时修改 `desktop.toml` 里的 `port` 并重启应用。
- macOS 包只有在配置签名 Secrets 后才会被公证；未签名包会被 Gatekeeper 拦截。
