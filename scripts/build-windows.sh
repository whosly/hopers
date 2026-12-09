#!/bin/bash
#
# Windows 交叉编译脚本（在 Linux/macOS 上产出 Windows 可执行文件）

set -euo pipefail

echo "开始交叉编译 Windows 版本..."

# 检查是否安装了Windows目标
if ! rustup target list --installed | grep -q "x86_64-pc-windows-gnu"; then
    echo "安装 Windows 交叉编译目标..."
    rustup target add x86_64-pc-windows-gnu
fi

# 检查是否安装了mingw-w64
if ! command -v x86_64-w64-mingw32-gcc &> /dev/null; then
    echo "请先安装 mingw-w64:"
    echo "Ubuntu/Debian: sudo apt install mingw-w64"
    echo "CentOS/RHEL: sudo yum install mingw64-gcc"
    echo "Arch: sudo pacman -S mingw-w64-gcc"
    exit 1
fi

# 设置交叉编译环境变量
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++

# 从 RUSTFLAGS 中剔除 target-cpu 选项
#
# target-cpu 决定编译期启用的 CPU 指令集，跨编译时必须由目标架构决定：
#   native   解析成宿主 CPU，与目标架构不兼容时编译失败；
#   generic  剥掉目标基线特性，aarch64 上会让 ring 的编译期断言失败。
# 不设 target-cpu 时 Rust 用目标三元组自身的基线，交叉编译与原生构建一致。
# 用户自己设的其余 RUSTFLAGS 保留。
strip_target_cpu() {
    local flags="${RUSTFLAGS:-}"
    if [[ "$flags" == *target-cpu=* ]]; then
        flags="$(echo "$flags" | sed 's/-C[[:space:]]*target-cpu=[^ ]*//g')"
        export RUSTFLAGS="$flags"
    fi
}

# 交叉编译不能使用 target-cpu=native：native 解析成宿主 CPU，
# 与 x86_64 目标不兼容时编译直接失败。
#
# 也不设 target-cpu=generic：目标三元组自身的基线已是最保守可用的选择，
# 产物可在所有 x86_64 Windows 机器上运行。
strip_target_cpu

# 使用最小体积配置构建Windows版本
echo "使用 release-small 配置构建 Windows 版本..."
cargo build --profile release-small --target x86_64-pc-windows-gnu

if [ $? -ne 0 ]; then
    echo "构建失败！"
    exit 1
fi

# 显示文件大小
echo ""
echo "构建完成！文件大小:"
ls -lh target/x86_64-pc-windows-gnu/release-small/hopers.exe

# 如果安装了 upx，尝试压缩
if command -v upx &> /dev/null; then
    echo ""
    echo "使用 UPX 压缩 Windows 二进制文件..."
    upx --best --lzma target/x86_64-pc-windows-gnu/release-small/hopers.exe
    echo "压缩后文件大小:"
    ls -lh target/x86_64-pc-windows-gnu/release-small/hopers.exe
else
    echo ""
    echo "提示: 安装 UPX 可以进一步减少体积 (apt install upx / brew install upx)"
fi

echo ""
echo "Windows 版本构建完成！"
echo "文件位置: target/x86_64-pc-windows-gnu/release-small/hopers.exe"
echo ""
echo "可以将此文件复制到 Windows 系统上运行" 