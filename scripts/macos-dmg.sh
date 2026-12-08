#!/usr/bin/env bash
# hdiutil DMG 构建助手，package-mac.sh 与 notarize-mac.sh 共用。
#
# `hdiutil create -srcfolder` 会先建可读写镜像、挂载、拷入再转 UDZO。CI 上
# Spotlight 的 mdworker 可能在镜像未卸载时开始索引刚拷入（且已签名）的 bundle，
# 导致 `Resource busy`。这是时序问题而不是状态问题：稍后重试即可成功，
# `-nospotlight` 也能避免索引器碰这个卷。上次失败残留的挂载卷要先卸载。

DMG_CREATE_ATTEMPTS="${DMG_CREATE_ATTEMPTS:-5}"
DMG_CREATE_DELAY="${DMG_CREATE_DELAY:-5}"
DMG_VOLUME="${DMG_VOLUME:-FleetFile}"

# macOS 自带 bash 3.2：`set -u` 下空数组会被当成未定义，按 3.2 的写法展开。
DMG_CREATE_FLAGS=()
DMG_CREATE_FLAGS_READY=""

dmg_create_flags() {
    [[ -n "$DMG_CREATE_FLAGS_READY" ]] && return 0
    DMG_CREATE_FLAGS_READY=1
    if hdiutil create 2>&1 | grep -q -- "-nospotlight"; then
        DMG_CREATE_FLAGS+=("-nospotlight")
    fi
}

# 卸载上次尝试可能残留的同名卷。
detach_dmg_volumes() {
    local volume
    for volume in "/Volumes/$DMG_VOLUME" "/Volumes/$DMG_VOLUME 1" "/Volumes/$DMG_VOLUME 2"; do
        if [[ -d "$volume" ]]; then
            hdiutil detach "$volume" -force >/dev/null 2>&1 || true
        fi
    done
}

# create_dmg <staging folder> <destination dmg>
#
# 先写到目标旁边的临时文件，成功后再改名：目标名下永远不会留下半成品，
# 每次重试也从干净路径开始。
create_dmg() {
    local stage="$1" destination="$2"
    local directory name temporary attempt
    directory="$(dirname "$destination")"
    name="$(basename "$destination")"
    temporary="$directory/.$name.partial.dmg"
    dmg_create_flags
    for ((attempt = 1; attempt <= DMG_CREATE_ATTEMPTS; attempt++)); do
        detach_dmg_volumes
        rm -f "$temporary"
        if hdiutil create -volname "$DMG_VOLUME" -srcfolder "$stage" -ov \
            ${DMG_CREATE_FLAGS[@]+"${DMG_CREATE_FLAGS[@]}"} \
            -format UDZO "$temporary" >/dev/null; then
            mv -f "$temporary" "$destination"
            return 0
        fi
        echo "WARN: hdiutil create 第 $attempt/$DMG_CREATE_ATTEMPTS 次失败，${DMG_CREATE_DELAY}s 后重试" >&2
        sleep "$DMG_CREATE_DELAY"
    done
    rm -f "$temporary"
    detach_dmg_volumes
    return 1
}
