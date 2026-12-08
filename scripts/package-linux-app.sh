#!/usr/bin/env bash
# 构建 Linux 桌面应用（deb + rpm + AppImage），并内嵌 fleetfile 与 Web UI。
set -euo pipefail

# shellcheck source=./package-common.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/package-common.sh"

DIST_DIR="${DIST_DIR:-$ROOT/dist/linux-app}"
TAURI_BUNDLES="${TAURI_BUNDLES:-deb,rpm,appimage}"

require_commands cargo node pnpm dpkg-deb rpmbuild patchelf file
require_tauri_cli

VERSION="$("$ROOT/scripts/check-desktop-version.sh")"
echo "FleetFile $VERSION → $DIST_DIR"

build_web
build_server
write_bundle_config

(
    cd "$ROOT/app"
    APPIMAGE_EXTRACT_AND_RUN=1 cargo tauri build \
        --config "$BUNDLE_CONFIG" \
        --bundles "$TAURI_BUNDLES"
)

BUNDLE_DIR="$ROOT/app/target/release/bundle"
clean_dir "$DIST_DIR"
for target in ${TAURI_BUNDLES//,/ }; do
    case "$target" in
        deb) collect_artifacts "$BUNDLE_DIR/deb" "$DIST_DIR" '*.deb' ;;
        rpm) collect_artifacts "$BUNDLE_DIR/rpm" "$DIST_DIR" '*.rpm' ;;
        appimage) collect_artifacts "$BUNDLE_DIR/appimage" "$DIST_DIR" '*.AppImage' ;;
    esac
done

echo
echo "构建完成："
ls -lh "$DIST_DIR"
