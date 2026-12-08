#!/usr/bin/env bash
# 各平台打包脚本共用的步骤：UI 构建、服务端构建、资源注入与环境检查。
#
# 由 package-{linux,mac,windows}.sh source；不直接执行。

# shellcheck disable=SC2034
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# 临时注入的 bundle.resources（二进制 + Web UI + LICENSE），打包结束即删除。
BUNDLE_CONFIG="$ROOT/app/.bundle-resources.json"
# 打包时临时复制到 app/ 的服务端二进制（Tauri 从资源目录里找它）。
BUNDLE_BINARY_NAME="fleetfile"
case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) BUNDLE_BINARY_NAME="fleetfile.exe" ;;
esac

require_commands() {
    local missing=0 name
    for name in "$@"; do
        if ! command -v "$name" >/dev/null 2>&1; then
            echo "缺少命令: $name" >&2
            missing=1
        fi
    done
    [[ "$missing" == 0 ]] || exit 1
}

require_tauri_cli() {
    if ! cargo tauri --version >/dev/null 2>&1; then
        echo "缺少 tauri-cli；请执行: cargo install tauri-cli --locked" >&2
        exit 1
    fi
}

build_web() {
    [[ "${SKIP_UI_BUILD:-0}" == "1" ]] && return
    if [[ ! -d "$ROOT/web/node_modules" ]]; then
        (cd "$ROOT/web" && pnpm install --frozen-lockfile)
    fi
    (cd "$ROOT/web" && pnpm build)
    [[ -f "$ROOT/web/dist/index.html" ]] || {
        echo "缺少 web/dist/index.html" >&2
        exit 1
    }
}

build_server() {
    [[ "${SKIP_SERVER_BUILD:-0}" == "1" ]] || (cd "$ROOT" && cargo build --release -p fleetfile)
    local profile_dir="${CARGO_TARGET_DIR:-$ROOT/target}/release"
    local source="$profile_dir/fleetfile"
    [[ -f "$source.exe" ]] && source="$source.exe"
    [[ -f "$source" ]] || {
        echo "缺少服务端二进制：$source" >&2
        exit 1
    }
    cp -f "$source" "$ROOT/app/$BUNDLE_BINARY_NAME"
    chmod +x "$ROOT/app/$BUNDLE_BINARY_NAME" 2>/dev/null || true
    echo "已复制 $source -> app/$BUNDLE_BINARY_NAME"
}

# 生成临时 config：安装包内资源目录布局
#   <resources>/fleetfile    服务端二进制（Windows 为 fleetfile.exe）
#   <resources>/web/         Web UI（web/dist 的内容）
#   <resources>/LICENSE
write_bundle_config() {
    node - "$ROOT" "$BUNDLE_BINARY_NAME" "$BUNDLE_CONFIG" <<'JS'
const fs = require("fs")
const [root, binary, out] = process.argv.slice(2)
const exists = (p) => fs.existsSync(p)
const resources = {}
resources[`${root}/app/${binary}`] = binary
resources[`${root}/web/dist`] = "web"
if (exists(`${root}/LICENSE`)) resources[`${root}/LICENSE`] = "LICENSE"
if (exists(`${root}/CHANGELOG.md`)) resources[`${root}/CHANGELOG.md`] = "CHANGELOG.md"
fs.writeFileSync(out, JSON.stringify({ bundle: { resources } }, null, 2))
JS
    echo "已写入 $BUNDLE_CONFIG"
}

cleanup_bundle_files() {
    rm -f "$BUNDLE_CONFIG" "$ROOT/app/$BUNDLE_BINARY_NAME"
}

# 无论成功失败都清掉 app/ 下的打包临时文件。
trap cleanup_bundle_files EXIT

clean_dir() {
    rm -rf "$1"
    mkdir -p "$1"
}

# collect_artifacts <来源目录> <目标目录> <glob>...
collect_artifacts() {
    local from="$1" dest="$2" pattern file found=0
    shift 2
    for pattern in "$@"; do
        for file in "$from"/$pattern; do
            [[ -e "$file" ]] || continue
            cp -f "$file" "$dest/"
            found=1
        done
    done
    if [[ "$found" == 0 ]]; then
        echo "未生成安装包：$from（模式：$*）" >&2
        ls -R "$from" >&2 2>/dev/null || true
        exit 1
    fi
}
