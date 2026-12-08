#!/usr/bin/env bash
# 校验桌面壳与 workspace 的版本一致；给 tag 时还要求 tag == v<version>。
#
# 用法：
#   ./scripts/check-desktop-version.sh            # 只校验清单，打印裸版本
#   ./scripts/check-desktop-version.sh v0.1.0     # 额外校验 tag
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TAG="${1:-}"

if [[ -n "$TAG" && "$TAG" != v* ]]; then
    echo "标签必须形如 v<version>，收到：$TAG" >&2
    exit 1
fi

json_version() {
    node -e 'const fs=require("fs");const j=JSON.parse(fs.readFileSync(process.argv[1],"utf8"));process.stdout.write(j.version||"")' "$1"
}

workspace_version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"
app_version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/app/Cargo.toml" | head -n1)"
conf_version="$(json_version "$ROOT/app/tauri.conf.json")"
root_version="$(json_version "$ROOT/package.json")"
xapp_version="$(json_version "$ROOT/xapp/package.json")"

if [[ -z "$workspace_version" || -z "$app_version" || -z "$conf_version" || -z "$root_version" || -z "$xapp_version" ]]; then
    echo "无法读取版本号：workspace='$workspace_version' app='$app_version' tauri.conf='$conf_version' package.json='$root_version' xapp='$xapp_version'" >&2
    exit 1
fi

if [[ "$workspace_version" != "$app_version" \
    || "$workspace_version" != "$conf_version" \
    || "$workspace_version" != "$root_version" \
    || "$workspace_version" != "$xapp_version" ]]; then
    echo "版本不一致：" >&2
    echo "  Cargo.toml(workspace) = $workspace_version" >&2
    echo "  app/Cargo.toml        = $app_version" >&2
    echo "  app/tauri.conf.json   = $conf_version" >&2
    echo "  package.json          = $root_version" >&2
    echo "  xapp/package.json     = $xapp_version" >&2
    exit 1
fi

if [[ -n "$TAG" && "$TAG" != "v$workspace_version" ]]; then
    echo "标签与版本不一致：tag=$TAG，期望 v$workspace_version" >&2
    exit 1
fi

echo "$workspace_version"
