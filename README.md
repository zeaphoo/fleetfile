# FleetFile

本地优先的文件管理器：Rust（axum）服务端 + React Web UI + Tauri 桌面壳。

## 结构

```text
crates/core/    文件操作、压缩/解压、摘要、缩略图、回收站等纯逻辑
crates/server/  fleetfile：HTTP API + WebSocket 事件 + 静态 UI（pnpm build 产物）
web/            React 19 + Vite + Tailwind 的 Web UI
app/            Tauri 2 桌面壳（FleetFileApp）：启动并监督 fleetfile
xapp/           早期 Electron 桌面壳（FleetFileXApp），保留对照
scripts/        版本校验与各平台打包脚本
packaging/      产物清单、环境变量与签名说明
```

## 开发

```bash
# 服务端（http://127.0.0.1:3380）
cargo run -p fleetfile

# Web UI 热更新（http://127.0.0.1:3381，/api 代理到 3380）
cd web && pnpm install && pnpm dev

# 桌面壳（需先 pnpm build:web 或 cargo build -p fleetfile）
cd app && cargo tauri dev
```

常用脚本（根目录 `package.json`）：

```bash
pnpm dev:server      # cargo run -p fleetfile
pnpm dev:web         # web 的 vite dev server
pnpm dev:app         # Tauri 壳（cargo tauri dev）
pnpm build:web       # web/dist
pnpm build:server    # target/release/fleetfile
pnpm package         # 当前平台安装包，见 packaging/README.md
```

桌面壳默认加载 `http://127.0.0.1:3380/`，端口可在
`~/.local/share/app.fleetfile.desktop/desktop.toml` 中修改（稳定 origin 优先，
冲突时不自动换端口）。它与服务端的启动/监控契约见 `app/README.md`。

## 打包

```bash
./scripts/check-desktop-version.sh
./scripts/package-desktop.sh        # 当前平台
./scripts/package-linux-app.sh      # deb + rpm + AppImage
./scripts/package-mac.sh            # .app + dmg（+ scripts/notarize-mac.sh）
./scripts/package-windows.sh        # NSIS + MSI
```

### 服务端 CLI

```text
fleetfile [--hostname 127.0.0.1] [--port 3380] [--web-dir web/dist]
          [--data-dir ~/.fleetfile] [--exit-on-stdin-eof]
```

`fleetfile: ` 前缀的 stdout 行是桌面壳使用的生命周期事件；`/api/health` 返回
`{"name":"fleetfile",...}`，`/api/desktop/alive` 提供渲染器心跳。

## CI / 发布

- `.github/workflows/ci.yml`：workspace 与桌面壳的 fmt/编译/单测、UI 构建、脚本与版本校验。
- `.github/workflows/release.yml`：推送 `v*` 标签后按平台矩阵打包并发布 GitHub Release；
  macOS 签名/公证所需的 Secrets 见 `packaging/README.md`。

## 许可证

MIT，见 `LICENSE`。
