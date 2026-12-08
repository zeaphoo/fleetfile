# 桌面打包

FleetFile 只发布**桌面应用**：每个安装包都内嵌服务端二进制与 Web UI，用户不需要
另外安装 Node 或 fleetfile。

| 内容 | 安装位置（Linux） | 说明 |
| --- | --- | --- |
| 桌面壳 `fleetfile-app` | `/usr/bin/fleetfile-app` | Tauri 壳，显示名 `FleetFileApp` |
| 服务端 `fleetfile` | `/usr/lib/FleetFileApp/fleetfile` | 壳启动并监督它 |
| Web UI | `/usr/lib/FleetFileApp/web/` | `web/dist` 的内容 |
| `LICENSE` | `/usr/lib/FleetFileApp/LICENSE` | 安装包内的许可证 |

macOS 在 `FleetFileApp.app/Contents/Resources/`，Windows 在安装目录
（与 `fleetfile-app.exe` 同级）。壳按「exe 同目录 → 资源目录」顺序查找
`fleetfile` 与 `web/`。

## 产物

| 平台 | 目标 | 输出目录 |
| --- | --- | --- |
| Linux | `.deb`、`.rpm`、`.AppImage` | `dist/linux-app/` |
| macOS | `.app`、`.dmg` | `dist/mac/` |
| Windows | NSIS `.exe`、`.msi` | `dist/windows/` |

macOS 不用 Tauri 的 dmg 目标：安装包里有我们自己分发的 `fleetfile` 二进制
（`Contents/Resources/fleetfile`），一次 Tauri 签名无法保证它被签上，公证会失败。
`package-mac.sh` 先 `--bundles app --no-sign`，再手动签内层 Mach-O 与外层 bundle，
最后用 `hdiutil` 生成 dmg；`notarize-mac.sh` 按「公证 app zip → 钉票 app →
重建 dmg → 公证 dmg → 钉票 dmg → spctl 验收」的顺序执行。

## 版本

五处版本必须一致，`scripts/check-desktop-version.sh` 校验，发布标签必须是 `v<version>`：

- `Cargo.toml`（workspace）
- `app/Cargo.toml`
- `app/tauri.conf.json`
- `package.json`
- `xapp/package.json`（Electron 壳，保留对照）

## 本地构建

```bash
./scripts/check-desktop-version.sh
./scripts/package-desktop.sh              # 当前平台
# 或单独执行
./scripts/package-linux-app.sh            # deb + rpm + AppImage
./scripts/package-windows.sh              # NSIS + MSI（Git Bash）
./scripts/package-mac.sh                  # .app + dmg
./scripts/notarize-mac.sh                 # 公证 + staple（macOS）
```

环境变量：

- `SKIP_UI_BUILD=1`：复用已有 `web/dist`。
- `SKIP_SERVER_BUILD=1`：复用已有 `target/release/fleetfile`。
- `TAURI_BUNDLES=deb` / `nsis` / `dmg`：只构建部分安装包。
- `DIST_DIR=...`：自定义输出目录。

依赖：Rust + `cargo-tauri`（`cargo install tauri-cli --locked`）、pnpm、Linux 上还需要
`libwebkit2gtk-4.1-dev`、`libgtk-3-dev`、`patchelf`、`dpkg-deb`、`rpmbuild`。

## macOS 签名与公证（GitHub Secrets）

release workflow 会读取以下 Secrets：全部留空时仍会出包，但为未签名/未公证版本
（Gatekeeper 会拦截）。

| Secret | 用途 |
| --- | --- |
| `MAC_CERT_P12_BASE64` | Developer ID Application 证书（`.p12` 的 base64） |
| `MAC_CERT_PASSWORD` | `.p12` 密码 |
| `MAC_SIGN_IDENTITY` | 签名身份，如 `Developer ID Application: Foo (TEAMID)` |
| `MAC_NOTARY_API_KEY_ID` | App Store Connect API Key ID |
| `MAC_NOTARY_API_ISSUER_ID` | App Store Connect Issuer ID |
| `MAC_NOTARY_API_KEY_P8_BASE64` | `AuthKey_<ID>.p8` 的 base64 |

也可以改用 Apple ID 凭据：`MAC_NOTARY_APPLE_ID` + `MAC_NOTARY_PASSWORD` +
`MAC_NOTARY_TEAM_ID`（与 API key 二选一）。未配置任何公证凭据时只跳过公证，
仍会产出（可能未签名的）dmg。

workflow 会把证书导入临时 keychain，导出 `APPLE_SIGNING_IDENTITY` 让 Tauri 签名，
再用 `xcrun notarytool` 公证并 `stapler` 附上票据。

## Electron 壳（xapp）

旧的 Electron 实现保留在 `xapp/`，产物名 `FleetFileXApp`，与 Tauri 壳共用同一个
`fleetfile` 服务端：

```bash
cargo build -p fleetfile --release
cd xapp && pnpm install && pnpm build    # 会先复制 target/release/fleetfile 到 xapp/bin/
```

产物在 `xapp/dist/`（AppImage / deb / dmg / NSIS）。它不参与 release workflow。
