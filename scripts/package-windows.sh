#!/usr/bin/env bash
# 构建 Windows 桌面应用（NSIS 安装包 + MSI）。需要在 Git Bash / MSYS 下运行。
set -euo pipefail

# shellcheck source=./package-common.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/package-common.sh"

DIST_DIR="${DIST_DIR:-$ROOT/dist/windows}"
TAURI_BUNDLES="${TAURI_BUNDLES:-nsis,msi}"

require_commands cargo node pnpm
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
        --bundles "$TAURI_BUNDLES"
)

BUNDLE_DIR="$ROOT/app/target/release/bundle"
clean_dir "$DIST_DIR"
for target in ${TAURI_BUNDLES//,/ }; do
    case "$target" in
        nsis) collect_artifacts "$BUNDLE_DIR/nsis" "$DIST_DIR" '*.exe' ;;
        msi) collect_artifacts "$BUNDLE_DIR/msi" "$DIST_DIR" '*.msi' ;;
    esac
done

echo
echo "构建完成："
ls -lh "$DIST_DIR"
