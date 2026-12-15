# Changelog

All notable changes are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versioning follows
[Semantic Versioning](https://semver.org/). Release tags are `v<version>`.
English section first, 中文在后。

## [0.2.0] - 2026-12-15

### English

**Closing the window now quits FleetFile, and quitting asks first when work is
still running.** The tray icon was the only way to quit before, so closing the
window left an invisible `fleetfile` server (and any running copy or terminal)
behind — and on GNOME the tray icon is often not there at all. FleetFile is a
foreground app: its window is the whole app.

#### Changed

- Closing the main window quits. If a terminal session or a file operation
  (copy/move/compress/extract/hash/compare/duplicates) is still running, a
  native dialog asks first; cancel leaves the window exactly as it was. The
  dialog follows the language picked in the app, not the system language.
- macOS Cmd+Q and log-out/shutdown go through the same confirmation; a window
  rebuild by the watchdog is never mistaken for a quit.
- The tray icon, its menu, "start at login" and "close to tray" are gone
  (`desktop.toml` is now schema 2 and only stores `port`). A login item left over
  from the tray era is removed on startup.
- Shell status, failure hints and buttons are localized (English / 简体中文)
  instead of being Chinese-only.

#### Added

- Theme, language and settings are one icon row at the bottom of the sidebar
  (always visible, content scrolls above it). Theme has a Light / Dark / Follow
  system menu, language can be switched between 中文 and English without opening
  the settings dialog, and the previous toolbar theme button is gone.
- Redesigned breadcrumb path bar: no duplicate slash, truncated segments with
  full-path tooltips, a visible edit button plus `Ctrl/Cmd+L`, Enter to commit and
  Escape to cancel without navigating.
- Hidden-file filter toggle in the toolbar (persisted in settings, defaults to
  hiding dotfiles) applied consistently across all seven views, status counts,
  keyboard navigation, select-all and Quick Look cycling.
- xterm.js terminal with proper ANSI colors, cursor/selection/paste handling,
  FitAddon + ResizeObserver PTY resizing, theme support, multi-tab shells and a
  drag-resizable panel height that persists; the toolbar button now hides/shows
  the panel without killing running shells.
- Collapsible right-hand info & preview panel with adjustable width, following
  the active pane/tab selection: folder summary, multi-selection summary, media
  and progressive text previews, file metadata, and open preview/properties actions.

#### Fixed

- Quitting with a running operation no longer kills it silently: the shell
  reports what would be interrupted before cleaning up the process tree.
- **Opening a folder full of photos no longer pegs the CPU.** Thumbnails had no
  cache at all: every visit decoded the original image again (~48 ms per photo
  on this machine, ~200 ms for a 9 MB one) and re-encoded a PNG, with no
  `ETag`/`Cache-Control` so the browser could not reuse anything either. They
  are now stored under the OS cache dir keyed by path + size + mtime + length,
  served with a strong `ETag` and `Cache-Control: immutable` (the tile URL
  carries `&v=<mtime>`, so an edited file gets a new URL), and decoding is
  capped at 8 concurrent requests. Warm re-visits drop from ~53 CPU-seconds to
  ~50 ms for 45 images.
- Drives are listed once per device: bind mounts / btrfs subvolumes / `/dev/mapper`
  aliases no longer appear as extra disks, and internal mounts (`/boot`,
  `/boot/efi`, `/snap`, `/var/snap`, …) are filtered out.
- Quick-access folders follow the localized XDG dirs (`~/下载`, `~/桌面`, …) by
  reading `~/.config/user-dirs.dirs` instead of only `XDG_*_DIR` env vars, so
  clicking them no longer reports a missing directory on non-English systems.
- Splitting panes no longer leaks operations into the other pane: pane/tab ids
  are random (they used to collide with restored session ids after a reload) and
  the active pane is set on pointer-down, before child handlers run.
- The view switcher shows one icon instead of two, and the last tab no longer
  renders a close button that does nothing (with two panes it now collapses the
  pane); `Ctrl/Cmd+W` and `Ctrl/Cmd+T` close/open tabs. "Home" is “主目录”, not
  “主页”.
- The file preview dialog is now much larger (responsive up to 1100px) and opens
  fast: plain text renders immediately, syntax highlighting is deferred to idle
  time and skipped for very large files instead of running `highlightAuto` on
  the whole file.
- The right panel was moved below the toolbar alongside the file and terminal
  area, its header matches the tab bar height, and its empty placeholder column
  is gone (closed by default).
- Terminal keyboard input no longer triggers global file-manager shortcuts such
  as `Ctrl+K` or `Escape`.

---

### 中文

**关闭窗口即退出；有任务在跑时先确认。** 以前只有托盘菜单能退出，关掉窗口会留下
一个看不见的 `fleetfile` 服务（以及正在进行的复制或终端），而 GNOME 上经常根本
没有托盘图标。FleetFile 是前台应用：窗口就是整个应用。

#### 变更

- 关闭主窗口即退出。若还有终端会话或文件操作（复制/移动/压缩/解压/摘要/比较/
  查重）在跑，先弹原生对话框确认；取消则窗口原样保留。对话框跟随应用内选择的
  语言，而不是系统语言。
- macOS Cmd+Q 与注销/关机走同一套确认；看门狗重建窗口不会被误判成用户退出。
- 托盘图标与菜单、“开机自启动”、“关闭到托盘”全部下线（`desktop.toml` 升到
  schema 2，只保留 `port`）。托盘时代遗留的登录项会在启动时摘掉。
- 外壳的状态、失败提示与按钮改为中英双语，不再只有中文。

#### 新增

- 主题、语言、设置收到侧栏底部一行图标里（常驻可见，内容区在其上方滚动）：
  主题菜单支持浅色 / 深色 / 跟随系统，语言可在中文与 English 之间直接切换，
  不必再开设置对话框；顶部工具栏原来的主题按钮已移除。
- 重新设计面包屑路径栏：修复重复斜杠，路径片段截断并带完整路径提示，增加可见的
  编辑按钮与 `Ctrl/Cmd+L`，Enter 提交、Esc 取消且不误导航。
- 工具栏新增隐藏文件过滤开关（持久化到设置，默认隐藏 dotfile），统一作用于全部
  七种视图、状态栏计数、键盘导航、全选与 Quick Look 切换。
- 终端升级为 xterm.js：完整 ANSI 颜色、光标/选区/粘贴处理，FitAddon +
  ResizeObserver 同步 PTY 尺寸，支持主题，多标签独立 shell，面板高度可拖动调整并
  记忆；工具栏按钮改为显示/隐藏面板，不再销毁运行中的 shell。
- 右侧新增可折叠的信息与预览面板，宽度可拖动调整，内容跟随当前活跃分栏/标签页的
  选择：目录摘要、多选摘要、媒体与渐进式文本预览、文件元数据，以及打开预览/属性
  操作。

#### 修复

- 有操作在跑时退出不再静默中断：外壳会先说明将被中断的任务，再清理进程树。
- **打开图片目录不再把 CPU 打满。** 缩略图此前没有任何缓存：每次进入目录都重新
  解码原图（本机约 48 ms/张，9 MB 的图要 200 ms 以上）再编码成 PNG，响应也不带
  `ETag`/`Cache-Control`，浏览器同样无法复用。现在按“路径 + 尺寸 + mtime + 长度”
  存到系统缓存目录，响应带强 `ETag` 与 `Cache-Control: immutable`（图块 URL 带
  `&v=<mtime>`，文件改动自然是新 URL），解码并发限制为 8。45 张图重访从约 53
  CPU 秒降到约 50 ms。
- 磁盘按设备去重：bind mount、btrfs 子卷、`/dev/mapper` 别名不再多列出几块“磁盘”，
  并过滤 `/boot`、`/boot/efi`、`/snap`、`/var/snap` 等系统挂载点。
- 快速访问目录改为读取 `~/.config/user-dirs.dirs`，支持本地化目录名（`~/下载`、
  `~/桌面` 等），不再只认 `XDG_*_DIR` 环境变量，点进去不会提示目录不存在。
- 分栏不再互相串扰：pane/tab 的 id 改为随机（旧实现刷新后会和恢复出来的会话 id
  撞号），激活分栏改为在 pointer-down 时设置，早于子元素的事件处理。
- 视图切换器只显示一个图标；最后一个标签不再显示点了没反应的关闭按钮（双分栏时
  关闭会收起该分栏），并补上 `Ctrl/Cmd+W`、`Ctrl/Cmd+T`；“Home”文案改为「主目录」。
- 文件预览对话框改为更大尺寸（响应式最大 1100px）并显著加快：文本到达即先显示纯
  文本，语法高亮延后到空闲时执行，超大文件跳过高亮，不再对整个文件调用
  `highlightAuto`。
- 右侧面板移到工具栏下方的文件与终端区域旁，标题栏高度与标签栏一致，并移除原有的
  空白占位栏（默认关闭）。
- 终端获得焦点时，`Ctrl+K`、`Escape` 等全局文件管理器快捷键不再抢占终端按键。

---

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
