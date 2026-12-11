#!/usr/bin/env bash
# ==============================================================================
# 读取 Cargo.toml 的 package.version
# ==============================================================================
#
# 版本号的单一来源是仓库根目录 Cargo.toml 的 [package] 段。
# CI 发布流程与本地构建脚本都从这里取,不在别处硬编码版本号,
# 避免镜像标签与应用实际版本对不上。
#
# 用法:
#   scripts/version.sh              # 读仓库根目录的 Cargo.toml
#   scripts/version.sh <路径>       # 读指定文件
#   git show <sha>:Cargo.toml | scripts/version.sh -
#
# 输出:版本号(一行)。解析失败或版本号含非法镜像标签字符时退出码非 0。
# ==============================================================================
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"

target="${1:-${repo_root}/Cargo.toml}"

if [ "${target}" = "-" ]; then
    manifest="$(cat)"
else
    manifest="$(cat "${target}")"
fi

# 只取 [package] 段里的 version。
# 依赖段写的是内联表(axum = { version = "0.8", ... }),行首没有 version,
# 但依赖块若写成独立段落会命中同样的键名,所以先按段定位再取键。
version="$(
    printf '%s\n' "${manifest}" | awk '
        /^\[package\][[:space:]]*$/ { in_package = 1; next }
        /^\[/ { in_package = 0 }
        in_package && /^[[:space:]]*version[[:space:]]*=/ {
            gsub(/^[[:space:]]*version[[:space:]]*=[[:space:]]*/, "")
            gsub(/^"|"$/, "")
            print
            exit
        }
    '
)"

if [ -z "${version}" ]; then
    echo "未能从 Cargo.toml 的 [package] 段解析出 version" >&2
    exit 1
fi

# 镜像标签的合法字符集:首字符不能是 . 或 -,其余允许字母、数字、点、下划线、短横线。
# 校验放在这里,构建前就能发现写坏的版本号,不必等推送时才报错。
#  版本号不做任何改写:标签必须与 Cargo.toml 里的字面值完全一致,
#  改写(如把 + 换成 -)会让标签与实际版本对不上。
#  Cargo 允许的 semver build metadata(如 1.0.0+build.5)含 +,
#  而镜像标签没有这个字符,这种版本号无法直接当标签用,只能先调整版本号写法。
if ! printf '%s' "${version}" | grep -Eq '^[A-Za-z0-9_][A-Za-z0-9._-]{0,127}$'; then
    echo "版本号 ${version} 含非法镜像标签字符" >&2
    echo "镜像标签只允许字母、数字、点、下划线与短横线,且不能以点或短横线开头" >&2
    exit 1
fi

printf '%s\n' "${version}"
