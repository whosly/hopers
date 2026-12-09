# Windows PowerShell 构建脚本（在 Windows 上本机编译）
#
# 与跨平台脚本的区别：本脚本不做交叉编译，产物只面向当前这台 Windows 机器。
# 产物的 CPU 指令集与构建机一致，因此不适合分发到异构机器；
# 需要通用产物时用 scripts/build.sh 走交叉编译。

Write-Host "开始优化构建..." -ForegroundColor Green

# target-cpu=native 让编译器使用构建机 CPU 的指令集，
# 产物在同型号机器上更快，但换一台不同型号的机器可能直接崩溃。
# 本脚本面向「在目标机器上构建」的用法，因此保留该选项；
# 若要产出可分发的通用二进制，请改用 scripts/build.sh。
$env:RUSTFLAGS = "-C target-cpu=native -C link-arg=-s"

# 使用最小体积配置构建
Write-Host "使用 release-small 配置构建..." -ForegroundColor Yellow
& cargo build --profile release-small

if ($LASTEXITCODE -ne 0) {
    Write-Host "构建失败！" -ForegroundColor Red
    exit 1
}

# 检查是否安装了 upx
$upxPath = Get-Command upx -ErrorAction SilentlyContinue
if ($upxPath) {
    Write-Host "使用 UPX 压缩二进制文件..." -ForegroundColor Cyan
    & upx --best --lzma target\release-small\hopers.exe
} else {
    Write-Host "提示: 安装 UPX 可以进一步减少体积" -ForegroundColor Yellow
    Write-Host "下载地址: https://github.com/upx/upx/releases" -ForegroundColor Yellow
    Write-Host "或使用 scoop: scoop install upx" -ForegroundColor Yellow
    Write-Host "或使用 chocolatey: choco install upx" -ForegroundColor Yellow
}

# 显示文件大小
Write-Host ""
Write-Host "构建完成！文件大小:" -ForegroundColor Green
$fileInfo = Get-Item target\release-small\hopers.exe -ErrorAction SilentlyContinue
if ($fileInfo) {
    $sizeKB = [math]::Round($fileInfo.Length / 1KB, 2)
    $sizeMB = [math]::Round($fileInfo.Length / 1MB, 2)
    Write-Host "$($fileInfo.Name): $($fileInfo.Length) 字节 ($sizeKB KB / $sizeMB MB)" -ForegroundColor White
} else {
    Write-Host "文件未找到" -ForegroundColor Red
}

Write-Host ""
Write-Host "构建优化说明:" -ForegroundColor Green
Write-Host "- 使用了 LTO (链接时优化)" -ForegroundColor Gray
Write-Host "- 优化级别设为 'z' (最小体积)" -ForegroundColor Gray
Write-Host "- 去除了调试符号" -ForegroundColor Gray
Write-Host "- panic 时直接中止，减少 unwinding 代码" -ForegroundColor Gray
Write-Host "- 使用了 target-cpu=native，仅适用于与构建机同型号的机器" -ForegroundColor Gray
Write-Host ""
Write-Host "运行命令: target\release-small\hopers.exe" -ForegroundColor Cyan
