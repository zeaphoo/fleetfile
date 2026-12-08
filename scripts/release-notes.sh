#!/usr/bin/env bash
# 从 CHANGELOG.md 抽取某个版本的发布说明；找不到时打印兜底文案。
#
# 用法：./scripts/release-notes.sh 0.1.0 > release-notes.md
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${1:-}"
CHANGELOG="$ROOT/CHANGELOG.md"

if [[ -z "$VERSION" ]]; then
    echo "用法：$0 <version>" >&2
    exit 1
fi

if [[ ! -f "$CHANGELOG" ]]; then
    echo "FleetFile $VERSION"
    exit 0
fi

awk -v version="$VERSION" '
    BEGIN { capture = 0 }
    /^## / {
        if (capture) exit
        if ($0 ~ "^## +\\[?" version "\\]?") capture = 1
        next
    }
    capture { print }
' "$CHANGELOG" | sed -e '/./,$!d' > /tmp/fleetfile-notes.$$ || true

if [[ -s /tmp/fleetfile-notes.$$ ]]; then
    cat /tmp/fleetfile-notes.$$
else
    echo "FleetFile $VERSION"
fi
rm -f /tmp/fleetfile-notes.$$
