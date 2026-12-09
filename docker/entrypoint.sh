#!/bin/sh
# 容器入口脚本
#
# 解决的问题:宿主机以 root 跑 docker run 时,宿主机侧创建的挂载目录属主是
# root:root(权限 755),容器内以 hopers 用户(uid 1000)运行的应用写不进去,
# 表现为「创建数据库文件失败: Permission denied」。
#
# 做法:容器以 root 启动,本脚本先把要用到的目录属主改成 hopers,
# 再用 setpriv 降权到 hopers 执行应用。
# 应用进程本身仍是非 root,root 只在启动阶段用于修正属主。
#
# 属主修正的目标目录从配置推导,与 src/config.rs 的默认值一致;
# 环境变量优先,与 .env 注入的键名对应。
#
# 需要以 root 运行应用时(例如调试挂载卷权限),
# 设 HOPERS_RUN_AS_ROOT=1,本脚本不修正属主也不降权。
set -e

APP_USER=hopers
APP_UID=1000
APP_GID=1000

# 需要可写的目录:
#   上传目录、缓存目录、SQLite 数据目录
# SQLite 的库文件路径含在连接串里,取其所在目录
# 日志目录默认留空(只输出到控制台),留空时不处理
upload_dir="${HOPERS_STORAGE__LOCAL__UPLOAD_DIR:-uploads}"
cache_dir="${HOPERS_CACHE__CACHE_DIR:-cache}"
log_dir="${HOPERS_LOGGING__LOG_DIR:-}"

# SQLite 连接串形如 sqlite:./data/images.db,取 ./data 作为数据目录;
# 非 SQLite 后端不需要本地可写目录
database_dir=""
case "${HOPERS_DATABASE__CONNECTION_STRING:-sqlite:./data/images.db}" in
  sqlite:/*) database_dir="${HOPERS_DATABASE__CONNECTION_STRING#sqlite:}" ;;
  sqlite:*) database_dir="${HOPERS_DATABASE__CONNECTION_STRING#sqlite:}" ;;
esac
if [ -n "$database_dir" ]; then
  # 连接串给的是库文件路径,取其父目录
  database_dir=$(dirname "$database_dir")
fi

# 相对路径按容器工作目录 /app 解析,与应用的工作目录一致
workdir=/app
resolve_dir() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *) printf '%s\n' "${workdir}/$1" ;;
  esac
}

# 显式要求以 root 运行:不修正属主,也不降权
if [ "${HOPERS_RUN_AS_ROOT:-}" = "1" ]; then
  exec "$@"
fi

# 已是目标用户时无需修正属主,直接运行
# 用 --user 指定了其他用户时同理:属主不由本脚本决定
if [ "$(id -u)" = "0" ]; then
  for dir in "$upload_dir" "$cache_dir" "$database_dir" "$log_dir"; do
    [ -n "$dir" ] || continue
    path=$(resolve_dir "$dir")
    # 目录不存在时跳过:应用启动时会自行创建
    [ -d "$path" ] || continue

    # 属主已经正确时不做递归遍历:
    # 上传目录可能积累大量文件,每次启动都递归改属主会拖慢启动
    owner=$(stat -c %u "$path" 2>/dev/null || echo "")
    if [ "$owner" = "${APP_UID}" ]; then
      continue
    fi

    # 挂载点存在但权限不足时 chown 会失败,不能因此中断启动:
    # 报出来让用户知道目录权限仍有问题
    if ! chown -R "${APP_UID}:${APP_GID}" "$path" 2>/dev/null; then
      echo "警告: 无法修改 ${path} 的属主,若应用报权限错误请检查该目录的权限" >&2
    fi
  done

  # 降权到 hopers 执行应用,应用进程本身不是 root
  exec setpriv --reuid="${APP_UID}" --regid="${APP_GID}" --clear-groups "$@"
fi

exec "$@"
