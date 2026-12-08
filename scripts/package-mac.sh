#!/usr/bin/env bash
# 构建 macOS 桌面应用（.app + dmg）。
#
# 签名：设置 MAC_SIGN_IDENTITY（或 APPLE_SIGNING_IDENTITY）且 keychain 里已有
# 证书时由 Tauri 自动签名；不设置则出未签名包（Gatekeeper 会拦，仅本地自用）。
# 公证：签名后执行 scripts/notarize-mac.sh。
set -euo pipefail

# shellcheck source=./package-common.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/package-common.sh"

DIST_DIR="${DIST_DIR:-$ROOT/dist/mac}"
TAURI_BUNDLES="${TAURI_BUNDLES:-app,dmg}"

require_commands cargo node pnpm
require_tauri_cli
[[ "$(uname -s)" == Darwin ]] || {
    echo "package-mac.sh 只能在 macOS 上运行" >&2
    exit 1
}

VERSION="$("$ROOT/scripts/check-desktop-version.sh")"
echo "FleetFile $VERSION → $DIST_DIR"

build_web
build_server
write_bundle_config

export APPLE_SIGNING_IDENTITY="${APPLE_SIGNING_IDENTITY:-${MAC_SIGN_IDENTITY:-}}"
if [[ -z "$APPLE_SIGNING_IDENTITY" ]]; then
    echo "警告：未设置 MAC_SIGN_IDENTITY，产物为未签名版本" >&2
fi

(
    cd "$ROOT/app"
    cargo tauri build \
        --config "$BUNDLE_CONFIG" \
        --bundles "$TAURI_BUNDLES"
)

BUNDLE_DIR="$ROOT/app/target/release/bundle"
clean_dir "$DIST_DIR"
for target in ${TAURI_BUNDLES//,/ }; do
    case "$target" in
        dmg) collect_artifacts "$BUNDLE_DIR/dmg" "$DIST_DIR" '*.dmg' ;;
        app) collect_artifacts "$BUNDLE_DIR/macos" "$DIST_DIR" '*.app' ;;
    esac
done

echo
echo "构建完成："
ls -lh "$DIST_DIR"
