#!/usr/bin/env bash
# 公证并 staple 已签名的 macOS .app / .dmg。
#
# 凭据（二选一）：
#   App Store Connect API key: MAC_NOTARY_API_KEY_ID + MAC_NOTARY_API_ISSUER_ID
#                              + MAC_NOTARY_API_KEY_P8_BASE64
#   Apple ID:                  MAC_NOTARY_APPLE_ID + MAC_NOTARY_PASSWORD + MAC_NOTARY_TEAM_ID
#
# 用法：./scripts/notarize-mac.sh [dist/mac 目录]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="${1:-${DIST_DIR:-$ROOT/dist/mac}}"

command -v xcrun >/dev/null 2>&1 || {
    echo "缺少 xcrun（只能在 macOS 上公证）" >&2
    exit 1
}

ARTIFACTS=()
while IFS= read -r file; do
    ARTIFACTS+=("$file")
done < <(find "$DIST_DIR" -maxdepth 1 \( -name '*.dmg' -o -name '*.app' \) | sort)

if [[ ${#ARTIFACTS[@]} -eq 0 ]]; then
    echo "在 $DIST_DIR 找不到 .dmg / .app" >&2
    exit 1
fi

notary_args=()
if [[ -n "${MAC_NOTARY_API_KEY_ID:-}" && -n "${MAC_NOTARY_API_ISSUER_ID:-}" && -n "${MAC_NOTARY_API_KEY_P8_BASE64:-}" ]]; then
    key_path="$RUNNER_TEMP/AuthKey_${MAC_NOTARY_API_KEY_ID}.p8"
    if [[ -z "${RUNNER_TEMP:-}" ]]; then
        key_path="$(mktemp -t AuthKey_XXXXXX).p8"
    fi
    printf '%s' "$MAC_NOTARY_API_KEY_P8_BASE64" | base64 -d > "$key_path"
    notary_args=(--key "$key_path" --key-id "$MAC_NOTARY_API_KEY_ID" --issuer "$MAC_NOTARY_API_ISSUER_ID")
elif [[ -n "${MAC_NOTARY_APPLE_ID:-}" && -n "${MAC_NOTARY_PASSWORD:-}" && -n "${MAC_NOTARY_TEAM_ID:-}" ]]; then
    notary_args=(--apple-id "$MAC_NOTARY_APPLE_ID" --password "$MAC_NOTARY_PASSWORD" --team-id "$MAC_NOTARY_TEAM_ID")
else
    echo "未配置公证凭据（MAC_NOTARY_*），跳过公证" >&2
    exit 0
fi

submit() {
    local path="$1"
    echo "公证：$path"
    if [[ "$path" == *.app ]]; then
        local zip
        zip="$(mktemp -t notarize).zip"
        /usr/bin/ditto -c -k --keepParent "$path" "$zip"
        xcrun notarytool submit "$zip" "${notary_args[@]}" --wait
        rm -f "$zip"
    else
        xcrun notarytool submit "$path" "${notary_args[@]}" --wait
    fi
    xcrun stapler staple "$path"
    xcrun stapler validate "$path"
}

for artifact in "${ARTIFACTS[@]}"; do
    submit "$artifact"
done

echo "公证完成。"
