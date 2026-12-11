#!/usr/bin/env bash
# ==============================================================================
# 同步 Cargo.lock 里根包自身的版本号
# ==============================================================================
#
# 背景:
# Cargo.lock 除了记录依赖树,还记录了根包(本项目)自己的版本号。
# Cargo.toml 的 package.version 与 Cargo.lock 里这条记录不一致时,
# cargo 判定「锁文件需要更新」,而 --locked 禁止任何锁文件变动,
# 于是构建直接失败:
#   error: cannot update the lock file ... because --locked was passed to prevent this
#
# 依赖树本身并没有变化——变的只是根包自己那一行版本号。
# 所以这里只做定点替换:把 Cargo.lock 里根包那条记录的 version 改成
# Cargo.toml 里的值,一个依赖版本都不动。
#
# 为什么不用 cargo update:
#   cargo update -p hopers / --workspace / --precise 都会连带升级依赖包
#   (实测会把 heck 0.3.0 升回 0.4.1),这会让 --locked 失去意义:
#   锁文件本该保证依赖可复现,自动升级等于把锁定的版本交给网络决定。
#   cargo build(不带 --locked)同样会升级依赖。
#   定点替换只动根包那一行,--locked 对依赖的保护完整保留。
#
# 用法:
#   scripts/sync-lock-version.sh              # 同步仓库根目录的 Cargo.toml 与 Cargo.lock
#   scripts/sync-lock-version.sh <manifest> <lock>
#
# 行为:
#   版本号一致时不做任何改动,直接退出 0。
#   Cargo.lock 里找不到根包记录时报错退出(不静默跳过,否则 --locked 会在后面才失败,
#   报错信息离原因更远)。
# ==============================================================================
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"

manifest="${1:-${repo_root}/Cargo.toml}"
lock="${2:-${repo_root}/Cargo.lock}"

# 根包名取自 Cargo.toml 的 [package] 段,不写死:
# 包名改了这里也要跟着对,写死会让改名后静默同步到错误的记录上。
package_name="$(
    printf '%s\n' "$(cat "${manifest}")" | awk '
        /^\[package\][[:space:]]*$/ { in_package = 1; next }
        /^\[/ { in_package = 0 }
        in_package && /^[[:space:]]*name[[:space:]]*=/ {
            gsub(/^[[:space:]]*name[[:space:]]*=[[:space:]]*/, "")
            gsub(/^"|"$/, "")
            print
            exit
        }
    '
)"

if [ -z "${package_name}" ]; then
    echo "未能从 ${manifest} 的 [package] 段解析出 name" >&2
    exit 1
fi

version="$(scripts/version.sh "${manifest}")"

# 读出根包那条记录当前的版本号。
# Cargo.lock 的结构是若干 [[package]] 块,每块以 name = "..." 开头,
# version 紧随其后。这里只处理根包自己的那一块:
#   [[package]]
#   name = "hopers"
#   version = "0.4.0"
#
# 只认第一处匹配:同名记录重复出现时(真实 Cargo.lock 不会出现,
# 但脚本不该依赖这个前提)以第一处为准,后面的记录不动。
current_version="$(
    awk -v pkg="${package_name}" '
        /^\[\[package\]\]/ {
            in_pkg = 0
            next
        }
        /^name[[:space:]]*=/ {
            raw = $0
            gsub(/^name[[:space:]]*=[[:space:]]*/, "", raw)
            gsub(/^"|"$/, "", raw)
            # 只认第一处同名记录,后面的不参与判断
            if (raw == pkg && !done) { in_pkg = 1 }
            next
        }
        in_pkg && /^version[[:space:]]*=/ {
            gsub(/^version[[:space:]]*=[[:space:]]*/, "")
            gsub(/^"|"$/, "")
            print
            done = 1
            exit
        }
    ' "${lock}"
)"

if [ -z "${current_version}" ]; then
    echo "未能从 ${lock} 中找到包 ${package_name} 的版本记录" >&2
    exit 1
fi

if [ "${current_version}" = "${version}" ]; then
    echo "Cargo.lock 中 ${package_name} 的版本已是 ${version},无需改动"
    exit 0
fi

# 定点替换:只改根包那一块里的 version 行,且只改第一处匹配。
# 用 awk 重写整个文件而不是 sed -i:
# sed -i 在 macOS 与 GNU 上行为不同(备份后缀、-i 语义),脚本要跨平台跑。
tmp_lock="$(mktemp "${lock}.XXXXXX")"
trap 'rm -f "${tmp_lock}"' EXIT

awk -v pkg="${package_name}" -v ver="${version}" '
    /^\[\[package\]\]/ {
        in_pkg = 0
        print
        next
    }
    /^name[[:space:]]*=/ {
        raw = $0
        gsub(/^name[[:space:]]*=[[:space:]]*/, "", raw)
        gsub(/^"|"$/, "", raw)
        # 只认第一处:已改过就不再匹配后面的同名记录
        if (raw == pkg && !done) { in_pkg = 1 }
        print
        next
    }
    in_pkg && /^version[[:space:]]*=/ {
        # 保留原有的缩进与键名写法,只换值
        match($0, /^[[:space:]]*version[[:space:]]*=[[:space:]]*/)
        prefix = substr($0, 1, RLENGTH)
        print prefix "\"" ver "\""
        in_pkg = 0
        done = 1
        next
    }
    { print }
' "${lock}" > "${tmp_lock}"

mv "${tmp_lock}" "${lock}"
trap - EXIT

echo "已同步 Cargo.lock:${package_name} ${current_version} -> ${version}(依赖版本未动)"
