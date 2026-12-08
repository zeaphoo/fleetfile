# Changelog

本项目遵循 [Semantic Versioning](https://semver.org/lang/zh-CN/)。
发布标签形如 `v0.1.0`，必须与 `Cargo.toml`（workspace）、`app/Cargo.toml`、
`app/tauri.conf.json`、`package.json` 与 `xapp/package.json` 中的版本一致，
由 `scripts/check-desktop-version.sh` 校验。

## [0.1.0] - 2026-12-08

### 新增

- Tauri 2 桌面壳（`app/`，产物 `FleetFileApp`）：启动并监督本地 `fleetfile` 服务。
  - 20 秒启动期限内的健康确认（`GET /api/health` 必须回 `"name":"fleetfile"`），
    端口被陌生程序占用时拒绝加载页面。
  - 崩溃退避重启（最多 5 次）、stderr/stdout 日志落盘（>5 MB 轮转）、
    退出/信号时清理整个子进程树。
  - 托盘菜单：状态、打开、重启、开机自启动、关闭到托盘、退出。
  - splash/错误页（含重试、打开日志、退出），主窗口无 Tauri IPC 权限。
  - 渲染器看门狗：主窗口心跳停止 8 秒后重建窗口。
- 打包脚本：Linux（deb + rpm + AppImage）、macOS（.app + dmg + 公证）、
  Windows（NSIS + MSI），产物统一落 `dist/<platform>/`。
- CI 与 Release workflow：三平台编译检查、tag 驱动的矩阵打包与 GitHub Release。

### 变更

- `fleetfile-server` 二进制/crate 更名为 `fleetfile`（`cargo build -p fleetfile`）。
- 服务端支持桌面壳契约：`--hostname/--port/--web-dir/--data-dir/--exit-on-stdin-eof`
  参数、`fleetfile: ` 前缀生命周期事件、`/api/health`、`/api/desktop/alive` 心跳。
- 原 Electron 壳移到 `xapp/`（产物 `FleetFileXApp`），保留作对照；
  已修正其 Windows `.exe` 资源路径与新版服务端参数。
