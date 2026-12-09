#!/bin/bash
#
# Linux 原生构建脚本（在本机或构建机上直接产出 Linux 二进制）
#
# 与跨平台脚本的区别：本脚本不做交叉编译，产物只面向当前这台 Linux 机器。
# 产物的 CPU 指令集与构建机一致，因此不适合直接分发到异构机器；
# 需要通用产物时用 scripts/build.sh 走交叉编译。

set -euo pipefail

echo "开始优化构建..."

# target-cpu=native 让编译器使用构建机 CPU 的指令集，
# 产物在同型号机器上更快，但换一台不同型号的机器可能直接崩溃。
# 本脚本面向「在目标机器上构建」的用法，因此保留该选项；
# 若要产出可分发的通用二进制，请改用 scripts/build.sh。
export RUSTFLAGS="-C target-cpu=native -C link-arg=-s"

# 使用最小体积配置构建
echo "使用 release-small 配置构建..."
cargo build --profile release-small

# 如果安装了 upx，使用它进一步压缩
if command -v upx &> /dev/null; then
    echo "使用 UPX 压缩二进制文件..."
    upx --best --lzma target/release-small/hopers
else
    echo "提示: 安装 UPX 可以进一步减少体积 (apt install upx / brew install upx)"
fi

# 显示文件大小
echo "构建完成！文件大小:"
ls -lh target/release-small/hopers

echo ""
echo "构建优化说明:"
echo "- 使用了 LTO (链接时优化)"
echo "- 优化级别设为 'z' (最小体积)"
echo "- 去除了调试符号"
echo "- 禁用了默认 features"
echo "- panic 时直接中止，减少 unwinding 代码"
echo "- 使用了 target-cpu=native，仅适用于与构建机同型号的机器"
echo ""
echo "运行命令: ./target/release-small/hopers"
