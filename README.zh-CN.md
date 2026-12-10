<div align="center">

<img src="app/icons/128x128.png" width="96" alt="FleetFile logo" />

# FleetFile

**跟得上你磁盘速度的本地优先文件管理器。**
Rust 内核 · React 界面 · Tauri 桌面壳 · 单个二进制，不依赖外部工具。

[English](README.md) | [中文](README.zh-CN.md)

![License](https://img.shields.io/badge/license-MIT-blue.svg)
![Version](https://img.shields.io/badge/version-0.1.0-orange.svg)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Web-informational)
![Mobile](https://img.shields.io/badge/mobile-%E8%A7%84%E5%88%92%E4%B8%AD-lightgrey)
![Core](https://img.shields.io/badge/core-Rust-dea584?logo=rust&logoColor=white)
![UI](https://img.shields.io/badge/UI-React%2019-61dafb?logo=react&logoColor=white)

</div>

---

FleetFile 是一个开源文件管理器，围绕三个核心理念构建：

| | |
|---|---|
| **跨平台（架构级）** | 一套 Rust 服务端 + 一套 Web UI。今天跑在原生桌面窗口里，也能直接在任意浏览器中打开；移动端（Android / iOS）已在路线图中。 |
| **急速（面向大目录）** | 所有文件系统操作都在 Rust 内完成——分块流式 I/O、阻塞任务后台池、进度通过 WebSocket 主动推送而非轮询。没有 Electron，关键路径上也没有 Node。 |
| **多功能（开箱即用）** | 浏览、预览、编辑、压缩、解压、哈希、对比、查重、终端全部内建，不装插件、不依赖任何外部命令行工具。 |

## 为什么它快

* **脏活累活都由 Rust 干。** 目录列举、复制/移动、压缩、哈希、缩略图全部在 `fleetfile-core` 进程内实现，axum 服务端只负责路由与推流。
* **界面永不阻塞。** 每个阻塞式文件系统调用都跑在 `spawn_blocking` 工作线程上，大文件复制、解压和递归搜索都不会让窗口卡住。
* **流式处理，不做全量缓冲。** 复制按 1 MiB 分块推进，哈希与压缩包条目逐条流式读写——文件是 1 MB 还是 100 GB，内存占用都一样。
* **进度靠推，不靠轮询。** 所有操作共用一个 WebSocket 事件流上报进度，可随时中途取消（`Cancel { op }`），批量任务共享同一条进度通道。
* **没有子进程开销。** zip / tar / gz / xz / 7z / rar 全部使用纯 Rust 编解码库实现，不需要系统里装有 `7z`、`unrar` 或 `tar`，也不会为每个压缩包 fork 一个进程。
* **预览成本极低。** 缩略图由服务端生成并带尺寸防护（异常超大图在解码前就被拒绝），语法高亮按需懒加载，Office / PDF 采用文本抽取而不是嵌入完整渲染引擎。
* **大目录可控。** 递归搜索在服务端执行并带深度上限与结果上限，前端过滤即时响应，视图偏好按目录记忆——十万级条目依然可操作。

## 功能特性

### 浏览

- 七种视图：**网格、列表（按日期分组）、画廊、分栏（Finder 式）、详情、树状、内容**
- **多标签页**与**分栏**，会话跨启动持久化
- 可编辑路径栏 + 面包屑，全键盘导航，输入即过滤
- **命令面板**（`Ctrl/Cmd + K`）
- 收藏夹、最近访问、挂载磁盘与系统用户目录
- 基于 `notify` 的文件监视自动刷新，变更高亮提醒
- 全选 / 反选 / 按模式匹配的**高级选择**

### 预览

- 图片、视频、音频内联播放
- 文本与**代码预览带语法高亮**（highlight.js，懒加载）
- **PDF** 预览与 **Office** 文本抽取（`.docx`、`.odt`、`.xlsx`、`.ods`）
- `空格`键触发 **Quick Look** 浮层预览
- 网格、画廊、详情视图共享缩略图缓存

### 创建与编辑

- 从**自定义模板**新建文件 / 新建文件夹
- 文本写入接口搭配安全校验：不用离开应用就能新建、修改、保存文本文件
- 批量操作配合冲突处理对话框（跳过 / 覆盖 / 重命名）
- 文件操作**撤销 / 重做**

### 管理

- 复制、移动、重命名、删除到**回收站**，并可在内建回收站页面还原或彻底清除
- 拖拽操作，与系统剪贴板互通（可直接与 Finder / 资源管理器 / Nautilus 互相粘贴文件）
- **批量重命名**：支持模式与实时预览
- **文件哈希**（SHA-256 / SHA-1 / MD5，流式计算），可校验副本一致性
- **重复文件查找**与**文件夹对比**（按内容判定，而非时间戳）
- 属性对话框、权限与体积汇总

### 压缩与解压

- **zip、tar、tar.gz、tar.xz、tar.bz2、7z、rar** 的创建与解压全部进程内完成
- 实时进度条 + 取消，解压前可查看压缩包信息
- 支持选择性解压与同名文件冲突处理

### 开发者工具

- **内建终端**（真实 PTY，通过 WebSocket 直连），可停靠面板
- 40+ 语言的语法感知预览
- Web UI 同时就是一个本地 API 客户端：每个操作都是可调用的 HTTP 接口

### 系统能力

- 浅色 / 深色主题，`en` / `zh` 双语
- 设置页、按目录视图偏好、文件夹颜色标记
- 单实例运行；关闭窗口即退出，若还有终端会话或文件操作在跑会先弹原生确认框
- **看门狗**：渲染器卡死时自动重建窗口；窗口加载前先做健康检查，端口被占用时拒绝加载陌生页面
- 零遥测、免注册、完全离线——本地优先、自包含

## 路线图

| 项目 | 状态 |
|---|---|
| **分享** —— 分享链接、局域网 / 二维码接力到其它设备、带有效期的凭证 | 🔜 计划中 |
| **移动端** —— 用同一套服务端 + UI 构建 Android / iOS（Tauri 2 移动目标） | 🔜 计划中 |
| 内建代码编辑器（保存 / 格式化） | 🔜 计划中 |
| Git 集成（状态、diff、暂存） | 🔜 计划中 |
| 扩展系统与主题 SDK | 🔜 计划中 |
| 云盘与远程浏览（SFTP、S3） | 💡 探索中 |

架构本身就是为移动端准备的：UI 只依赖标准的 HTTP / WebSocket 接口，移动壳只需要打包同一个 `fleetfile` 二进制。

## 安装

预编译安装包发布在 [Releases](https://github.com/zeaphoo/fleetfile/releases)。每个安装包都内含桌面壳、`fleetfile` 服务端与 Web UI，装完即可用，无需 Rust、Node.js 或任何构建步骤。

| 平台 | 安装包 |
|---|---|
| Windows | NSIS `.exe`、`.msi` |
| macOS | `.dmg`（配置 Secrets 后自动签名与公证） |
| Linux | `.deb`、`.rpm`、`.AppImage` |
| 任意平台 | 只跑服务端，用浏览器打开 UI |

> **安全模型。** 服务端默认只监听 `127.0.0.1`，假定使用者就是你本人。请勿把端口暴露到不可信网络。

## 从源码运行

依赖：Rust（stable）、Node.js 20+、pnpm，以及 Tauri 2 所需系统依赖。

```bash
# 1. 只跑服务端（配合已构建的 UI）：http://127.0.0.1:3380
cargo run -p fleetfile

# 2. UI 热更新：http://127.0.0.1:3381（/api 代理到 3380）
cd web && pnpm install && pnpm dev

# 3. 桌面壳（需先构建 UI）
pnpm build:web
cd app && cargo tauri dev
```

根目录 `package.json` 脚本：

```bash
pnpm dev:server      # cargo run -p fleetfile
pnpm dev:web         # vite dev server
pnpm dev:app         # tauri dev
pnpm build:web       # web/dist
pnpm build:server    # target/release/fleetfile
pnpm package         # 当前平台安装包
pnpm package:linux   # deb + rpm + AppImage
pnpm package:mac     # .app + dmg（含公证）
pnpm package:windows # NSIS + MSI
pnpm check:version   # 校验 crate / 壳 / UI 版本一致
```

### 服务端 CLI

```text
fleetfile [--hostname 127.0.0.1] [--port 3380] [--web-dir web/dist]
          [--data-dir ~/.fleetfile] [--exit-on-stdin-eof] [-h] [-V]
```

stdout 中以 `fleetfile: ` 为前缀的行是桌面壳消费的生命周期事件，其余行原样进日志。`/api/health` 返回 `{"name":"fleetfile",...}`，`/api/desktop/alive` 提供渲染器心跳。

## 架构

```text
crates/core/     纯文件系统逻辑：ops、压缩、解压（zip/tar/7z/rar）、
                 哈希、缩略图、对比、查重、回收站、Office 文本抽取
crates/server/   fleetfile：axum HTTP API + WebSocket 事件 + 静态 UI + PTY
web/             React 19 + Vite + Tailwind 4 + shadcn/radix，i18n（en/zh）
app/             Tauri 2 桌面壳：启动、监督并重启 fleetfile
xapp/            早期 Electron 壳，仅保留对照
scripts/         版本校验与各平台打包脚本
packaging/       产物清单、环境变量与签名说明
```

桌面壳**没有任何文件系统权限**：它启动服务端，等 `/api/health` 确认端口属于 FleetFile，再在系统 webview 中加载 `http://127.0.0.1:<port>/`。崩溃后按退避策略重启，退出时清理整棵子进程树，日志在 5 MB 处轮转。

它是前台应用：关闭主窗口即退出。退出前会问 `/api/desktop/running`，若还有终端会话或文件操作（复制/移动/压缩/解压/摘要/比较/查重）在进行，先弹原生确认框，语言跟随界面里选的语言。看门狗重建窗口用 `destroy()`，不会把渲染器卡死误判成用户退出。

## 开发

```bash
cargo fmt --all --check
cargo test --workspace
cd web && pnpm build
./scripts/check-desktop-version.sh
```

CI（`.github/workflows/ci.yml`）在每次推送时执行格式化检查、workspace 编译、单测、UI 构建与脚本/版本校验；`.github/workflows/release.yml` 在推送 `v*` 标签后按三平台矩阵打包并发布 GitHub Release。

## 参与贡献

欢迎提交 Issue 和 PR。请保持提交粒度清晰、跑通上面的检查，并沿用历史里的 `Conventional Commits` 风格（`feat:`、`fix:`、`style:`、`docs:`）。契合三大主线——速度快、跨平台、内建工具——的功能提案尤其欢迎。

## 许可证

MIT，见 [LICENSE](LICENSE)。
