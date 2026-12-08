#!/usr/bin/env bash
# 构建 macOS 桌面应用：FleetFileApp.app + FleetFileApp_<version>_macos_<arch>.dmg。
#
# 签名：设置 MAC_SIGN_IDENTITY，或 keychain 里恰好有一个 Developer ID Application
# 身份时签名；否则出未签名包（Gatekeeper 会拦，仅本地自用）。
#
# 不用 `cargo tauri build` 的 dmg 目标：安装包里包含我们自己分发的 `fleetfile`
# 二进制（Contents/Resources/fleetfile），用一次 Tauri 签名无法保证它被签上，
# 公证会因此失败。这里 `--bundles app --no-sign` 后手动签名内层 Mach-O 与外层
# bundle，再用 hdiutil 生成 dmg（公证见 scripts/notarize-mac.sh）。
set -euo pipefail

# shellcheck source=./package-common.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/package-common.sh"
# shellcheck source=./macos-dmg.sh
source "$ROOT/scripts/macos-dmg.sh"

DIST_DIR="${DIST_DIR:-$ROOT/dist/mac}"
APP_NAME="FleetFileApp"

[[ "$(uname -s)" == Darwin ]] || {
    echo "package-mac.sh 只能在 macOS 上运行" >&2
    exit 1
}

require_commands cargo node pnpm codesign hdiutil plutil ditto file security
require_tauri_cli

VERSION="$("$ROOT/scripts/check-desktop-version.sh")"
echo "FleetFile $VERSION → $DIST_DIR"

build_web
build_server
write_bundle_config

(
    cd "$ROOT/app"
    cargo tauri build \
        --config "$BUNDLE_CONFIG" \
        --bundles app \
        --no-sign
)

APP_SRC="$ROOT/app/target/release/bundle/macos/$APP_NAME.app"
[[ -d "$APP_SRC" ]] || {
    echo "缺少 app bundle：$APP_SRC" >&2
    exit 1
}

resolve_identity() {
    if [[ -n "${MAC_SIGN_IDENTITY:-}" ]]; then
        if ! security find-identity -v -p codesigning 2>/dev/null | grep -qF "\"${MAC_SIGN_IDENTITY}\""; then
            echo "找不到 MAC_SIGN_IDENTITY：${MAC_SIGN_IDENTITY}" >&2
            exit 1
        fi
        IDENTITY="$MAC_SIGN_IDENTITY"
        return 0
    fi
    local candidates=() candidate
    while IFS= read -r candidate; do
        candidates+=("$candidate")
    done < <(security find-identity -v -p codesigning 2>/dev/null |
        sed -n 's/.*"\(Developer ID Application[^"]*\)".*/\1/p')
    if [[ ${#candidates[@]} -eq 1 ]]; then
        IDENTITY="${candidates[0]}"
        return 0
    fi
    return 1
}

IDENTITY=""
if ! resolve_identity; then
    echo "WARN: 未找到唯一的 Developer ID Application 身份，产物将不签名。" >&2
    echo "      设置 MAC_SIGN_IDENTITY 或导入证书后可签名/公证。" >&2
fi

clean_dir "$DIST_DIR"
APP="$DIST_DIR/$APP_NAME.app"
ditto "$APP_SRC" "$APP"

main_exec="$(plutil -extract CFBundleExecutable raw -o - "$APP/Contents/Info.plist")"
if [[ -n "$IDENTITY" ]]; then
    echo "签名身份：$IDENTITY"
    signed=0
    # 先签内层 Mach-O（内嵌的 fleetfile 等），跳过主程序，留给外层 bundle 签名。
    while IFS= read -r -d '' candidate; do
        [[ "$candidate" == "$APP/Contents/MacOS/$main_exec" ]] && continue
        if file -b "$candidate" 2>/dev/null | grep -q 'Mach-O'; then
            codesign --force --options runtime --timestamp -s "$IDENTITY" "$candidate" </dev/null
            signed=$((signed + 1))
        fi
    done < <(find "$APP/Contents" -type f -print0)
    echo "内层签名完成：$signed 个 Mach-O"

    codesign --force --options runtime --timestamp -s "$IDENTITY" "$APP" </dev/null
    codesign --verify --deep --strict "$APP"
    echo "签名校验通过"
else
    echo "WARN: 产物未签名；macOS 首次打开可能需要在“隐私与安全性”中允许。" >&2
fi

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/fleetfile-dmg.XXXXXX")"
cleanup_stage() { rm -rf "$STAGE"; }
trap 'cleanup_stage; cleanup_bundle_files' EXIT

ditto "$APP" "$STAGE/$APP_NAME.app"
ln -s /Applications "$STAGE/Applications"

case "$(uname -m)" in
    arm64) MAC_ARCH=arm64 ;;
    x86_64) MAC_ARCH=x86_64 ;;
    *) MAC_ARCH="$(uname -m)" ;;
esac
DMG="$DIST_DIR/${APP_NAME}_${VERSION}_macos_${MAC_ARCH}.dmg"
create_dmg "$STAGE" "$DMG" || {
    echo "hdiutil 连续 ${DMG_CREATE_ATTEMPTS} 次未能生成 DMG" >&2
    exit 1
}
rm -rf "$STAGE"

echo
echo "构建完成："
ls -lh "$DIST_DIR"
