#!/usr/bin/env bash
# ==============================================================================
# HOPERS Docker 部署脚本
# ==============================================================================
#
# 职责:
#   1. 准备宿主机数据目录(容器以非 root 用户运行,目录属主必须可写)
#   2. 构建 / 拉取镜像
#   3. 通过 docker compose 启停服务,并等待健康检查通过
#
# 用法:
#   ./deploy.sh build            构建镜像(本机架构)
#   ./deploy.sh build --cross    构建 linux/amd64 镜像(供 x86_64 服务器使用)
#   ./deploy.sh pull             拉取远端镜像(服务器部署场景)
#   ./deploy.sh up               启动服务(镜像缺失时自动构建)
#   ./deploy.sh up --rebuild     强制重新构建镜像后启动
#   ./deploy.sh up --no-build    跳过构建,直接用已有镜像启动
#   ./deploy.sh down             停止并移除容器(宿主数据目录保留)
#   ./deploy.sh restart          重启容器
#   ./deploy.sh logs             跟踪日志
#   ./deploy.sh status           查看容器与健康状态
#   ./deploy.sh health           调用健康检查接口
#   ./deploy.sh help             显示帮助
#
# 可配置项(均为环境变量,不用传参):
#   DEPLOY_REPO            镜像仓库名,默认 whosly/hopers
#                          服务器部署填远端仓库全名,如 ACR 地址/whosly/hopers
#   DEPLOY_VERSION         镜像版本号,默认读源码里的 Cargo.toml 版本
#                          服务器上没有源码时必须写,如 DEPLOY_VERSION=0.5.0
#                          标签可填 latest(跟随最新构建)、版本号(如 0.5.0,发布后不再改写)
#                          或 sha-<提交号>(定位到某次提交)
#   DEPLOY_IMAGE           完整镜像名,默认由上面两项拼出
#                          需要精确控制完整标签时用它,优先级最高
#   DEPLOY_PORT            宿主机映射端口,默认 3000
#   DEPLOY_PLATFORM        构建目标平台,默认空(本机架构)
#   DEPLOY_HEALTH_TIMEOUT  健康检查等待秒数,默认 90
#   DEPLOY_MEM_LIMIT       容器内存上限,默认空(不限制)
#                          示例:DEPLOY_MEM_LIMIT=512m
#                          限制由内核施加,应用在「系统监控」页读到的上限就是它
#
# 镜像里不含页面文件:页面在编译期通过 include_str! 内嵌进二进制,
# 因此 web/ 目录不需要挂载进容器,改页面后重新构建镜像即可。
# ==============================================================================
set -euo pipefail
cd "$(dirname "$0")"

# --------------------------------------------------------------------------
# .env 读取
# --------------------------------------------------------------------------
# deploy.sh 与 docker compose 用的是同一批 DEPLOY_ 变量,但取值来源原本不同:
# compose 会自动读 .env 做插值,deploy.sh 只看进程环境变量。
# 结果是同一份 .env 在两条路径上解析出不同的镜像名与端口——
# 写在 .env 里的 DEPLOY_VERSION 会被 deploy.sh 忽略,
# 服务器上没有源码时只能退回 local,拉不到目标版本。
#
# 这里显式读 .env,优先级与 compose 一致:进程环境变量 > .env > 内置默认值。
# 只取 DEPLOY_ 前缀的键:应用自身的配置(HOPERS_*)由 compose 的 env_file
# 注入容器,不在宿主机脚本里读,免得凭据落进进程环境。
load_deploy_env() {
    local env_file="${1}"
    [ -f "${env_file}" ] || return 0

    # 进程环境里已设置的键优先,.env 只补齐没设置的
    local provided=" "
    local name
    while IFS='=' read -r name _; do
        case "${name}" in
            DEPLOY_*) provided="${provided}${name} " ;;
        esac
    done < <(env)

    local line key value
    while IFS= read -r line || [ -n "${line}" ]; do
        # 去行尾 \r(Windows 换行)与首尾空白
        line="${line%$'\r'}"
        line="${line#"${line%%[![:space:]]*}"}"
        line="${line%"${line##*[![:space:]]}"}"

        # 跳过空行与注释行
        case "${line}" in
            ''|'#'*) continue ;;
        esac

        # 兼容 export 前缀
        line="${line#export }"
        line="${line#"${line%%[![:space:]]*}"}"

        # 只认 KEY=VALUE 形式
        case "${line}" in
            *=*) ;;
            *) continue ;;
        esac
        key="${line%%=*}"
        value="${line#*=}"

        # 键名必须是合法的 DEPLOY_ 变量名
        [[ "${key}" =~ ^DEPLOY_[A-Za-z_][A-Za-z0-9_]*$ ]] || continue

        # 进程环境里已有的键不覆盖
        case "${provided}" in
            *" ${key} "*) continue ;;
        esac

        # 去掉值两侧的引号;未加引号时按首个"  #"截断行内注释
        case "${value}" in
            \"*\") value="${value#\"}"; value="${value%\"}" ;;
            \'*\') value="${value#\'}"; value="${value%\'}" ;;
            *' #'*) value="${value%' #'*}" ;;
        esac
        value="${value%"${value##*[![:space:]]}"}"

        printf -v "${key}" '%s' "${value}"
        export "${key}"
    done < "${env_file}"
}

# --------------------------------------------------------------------------
# 配置
# --------------------------------------------------------------------------
# 镜像名由仓库与版本两段拼出,分开配置是为了让版本号不必手打:
# 服务器上写 DEPLOY_VERSION=0.5.0 即可,不用连仓库全名一起重复。
#
# 仓库名:服务器部署填远端仓库全名,如 ACR 地址/whosly/hopers;
#         留空时用本地默认 whosly/hopers。
# 版本号:留空时按下列顺序取值——
#   1) 有源码时读 Cargo.toml 的 package.version(与镜像标签同一来源);
#   2) 仍取不到则用 local(本地构建产物)。
#   服务器上没有源码,此时必须显式写 DEPLOY_VERSION。
#
# DEPLOY_IMAGE 仍可整体指定镜像名,优先级最高:需要精确控制完整标签时用它。
load_deploy_env ".env"

REPO="${DEPLOY_REPO:-whosly/hopers}"
VERSION="${DEPLOY_VERSION:-}"

if [ -z "${VERSION}" ]; then
    # 版本号的单一来源是 Cargo.toml,与 CI 发布流程读同一个文件
    if [ -x "scripts/version.sh" ]; then
        VERSION="$(scripts/version.sh)" || VERSION=""
    fi
    VERSION="${VERSION:-local}"
fi

if [ -n "${DEPLOY_IMAGE:-}" ]; then
    # 显式指定的完整镜像名优先,不再拼接
    IMAGE="${DEPLOY_IMAGE}"
elif [ "${VERSION}" = "local" ]; then
    # 本地构建产物不带版本号
    IMAGE="${REPO}:local"
else
    IMAGE="${REPO}:${VERSION}"
fi

PORT="${DEPLOY_PORT:-3000}"
PLATFORM="${DEPLOY_PLATFORM:-}"
HEALTH_TIMEOUT="${DEPLOY_HEALTH_TIMEOUT:-90}"
# 容器内存上限:留空表示不限制。compose 用同一个变量设置 mem_limit,
# 这里只负责透传,不在脚本里做单位换算——compose 与 docker 认得 B/K/M/G 后缀。
MEM_LIMIT="${DEPLOY_MEM_LIMIT:-}"
COMPOSE_FILE="docker-compose.yml"

# 容器内以 hopers 用户(uid 1000)运行,宿主数据目录必须对该用户可写
CONTAINER_UID=1000
CONTAINER_GID=1000
# 数据目录统一收在 .hopers 下,与 config.toml 的默认相对路径一致
DATA_ROOT=".hopers"
DATA_DIRS=("${DATA_ROOT}/uploads" "${DATA_ROOT}/cache" "${DATA_ROOT}/data" "${DATA_ROOT}/logs" "${DATA_ROOT}/config")

# compose 文件读取这两个变量决定镜像名与端口映射
export DEPLOY_IMAGE="$IMAGE"
export DEPLOY_PORT="$PORT"
# 内存上限同样交给 compose:留空时 compose 不设 mem_limit
export DEPLOY_MEM_LIMIT="$MEM_LIMIT"

# --------------------------------------------------------------------------
# 基础函数
# --------------------------------------------------------------------------
log() {
  printf '\033[0;36m[deploy]\033[0m %s\n' "$*"
}

warn() {
  printf '\033[0;33m[deploy]\033[0m %s\n' "$*" >&2
}

die() {
  printf '\033[0;31m[deploy]\033[0m %s\n' "$*" >&2
  exit 1
}

compose() {
  docker compose -f "$COMPOSE_FILE" "$@"
}

require_docker() {
  command -v docker >/dev/null 2>&1 || die "未找到 docker,先安装 Docker Engine"
  docker info >/dev/null 2>&1 || die "docker 守护进程未运行或当前用户无权访问"
  docker compose version >/dev/null 2>&1 || die "未找到 docker compose 插件(需要 Compose V2)"
}

# --------------------------------------------------------------------------
# 数据目录
# --------------------------------------------------------------------------
prepare_data_dirs() {
  local dir
  for dir in "${DATA_DIRS[@]}"; do
    mkdir -p "$dir"
  done

  # 目录属主决定容器内能否写入:Linux 上属主不匹配会直接写失败。
  # 镜像的入口脚本在启动时也会修正属主,这里提前改好可以省掉容器内的一次遍历。
  if [[ "$(uname -s)" == "Darwin" ]]; then
    # macOS 共享目录不做 uid 校验,只需保证当前用户可写
    return 0
  fi

  if [[ "$(id -u)" -eq 0 ]]; then
    chown -R "${CONTAINER_UID}:${CONTAINER_GID}" "${DATA_DIRS[@]}"
  else
    warn "当前用户不是 root,无法修改 ${DATA_DIRS[*]} 属主"
    warn "若容器报权限错误,执行: sudo chown -R ${CONTAINER_UID}:${CONTAINER_GID} ${DATA_DIRS[*]}"
  fi
}

# --------------------------------------------------------------------------
# 子命令
# --------------------------------------------------------------------------
cmd_build() {
  local cross=0
  local arg
  for arg in "$@"; do
    case "$arg" in
      --cross) cross=1 ;;
      *) die "build 不支持的参数: $arg" ;;
    esac
  done

  if [[ "$cross" -eq 1 ]]; then
    # 跨架构产物只能给目标服务器用,本机运行时用 docker save/load 搬运
    PLATFORM="${PLATFORM:-linux/amd64}"
    log "构建镜像 ${IMAGE} (平台 ${PLATFORM},跨架构产物本机运行需 --platform ${PLATFORM})"
    docker buildx build --platform "$PLATFORM" -t "$IMAGE" --load .
  else
    log "构建镜像 ${IMAGE} (本机架构)"
    docker build -t "$IMAGE" .
  fi
}

cmd_pull() {
  log "拉取镜像 ${IMAGE}"
  compose pull
}

cmd_up() {
  local rebuild=0
  local no_build=0
  local arg
  for arg in "$@"; do
    case "$arg" in
      --rebuild) rebuild=1 ;;
      --no-build) no_build=1 ;;
      *) die "up 不支持的参数: $arg" ;;
    esac
  done

  prepare_data_dirs

  if [[ "$rebuild" -eq 1 ]]; then
    log "重新构建并启动"
    compose up -d --build
  elif [[ "$no_build" -eq 1 ]]; then
    log "使用已有镜像启动"
    compose up -d --no-build
  else
    log "启动服务(镜像缺失时自动构建)"
    compose up -d
  fi

  wait_healthy
}

cmd_down() {
  log "停止服务(宿主数据目录保留)"
  compose down
}

cmd_restart() {
  log "重启服务"
  compose restart
  wait_healthy
}

cmd_logs() {
  compose logs -f
}

cmd_status() {
  compose ps
}

cmd_health() {
  curl -fsS "http://127.0.0.1:${PORT}/health" || die "健康检查失败"
  printf '\n'
}

# 等待健康检查通过:容器起来后端口要等一会儿才可用
wait_healthy() {
  log "等待健康检查通过(最长 ${HEALTH_TIMEOUT}s)"

  local deadline=$((SECONDS + HEALTH_TIMEOUT))
  while (( SECONDS < deadline )); do
    if curl -fsS "http://127.0.0.1:${PORT}/health" >/dev/null 2>&1; then
      log "健康检查通过,访问 http://127.0.0.1:${PORT}/"
      return 0
    fi
    sleep 2
  done

  warn "健康检查超时,容器日志如下:"
  compose logs --tail 50 || true
  die "服务未在 ${HEALTH_TIMEOUT}s 内就绪"
}

cmd_help() {
  cat <<'EOF'
用法:
  ./deploy.sh build            构建镜像(本机架构)
  ./deploy.sh build --cross    构建 linux/amd64 镜像(供 x86_64 服务器使用)
  ./deploy.sh pull             拉取远端镜像(服务器部署场景)
  ./deploy.sh up               启动服务(镜像缺失时自动构建)
  ./deploy.sh up --rebuild     强制重新构建镜像后启动
  ./deploy.sh up --no-build    跳过构建,直接用已有镜像启动
  ./deploy.sh down             停止并移除容器(宿主数据目录保留)
  ./deploy.sh restart          重启容器
  ./deploy.sh logs             跟踪日志
  ./deploy.sh status           查看容器与健康状态
  ./deploy.sh health           调用健康检查接口
  ./deploy.sh help             显示帮助

可配置项(均为环境变量,不用传参):
  DEPLOY_REPO            镜像仓库名,默认 whosly/hopers
                         服务器部署填远端仓库全名,如 ACR 地址/whosly/hopers
  DEPLOY_VERSION         镜像版本号,默认读源码里的 Cargo.toml 版本
                         服务器上没有源码时必须写,如 DEPLOY_VERSION=0.5.0
                         版本标签发布后不再改写,同一个版本号始终是同一份产物
  DEPLOY_IMAGE           完整镜像名,默认由上面两项拼出
                         需要精确控制完整标签时用它,优先级最高
  DEPLOY_PORT            宿主机映射端口,默认 3000
  DEPLOY_PLATFORM        构建目标平台,默认空(本机架构)
  DEPLOY_HEALTH_TIMEOUT  健康检查等待秒数,默认 90
  DEPLOY_MEM_LIMIT       容器内存上限,默认空(不限制)
                         示例:DEPLOY_MEM_LIMIT=512m
                         限制由内核施加,应用在「系统监控」页读到的上限就是它

镜像里不含页面文件:页面在编译期通过 include_str! 内嵌进二进制,
因此 web/ 目录不需要挂载进容器,改页面后重新构建镜像即可。
EOF
}

# --------------------------------------------------------------------------
# 入口
# --------------------------------------------------------------------------
main() {
  local command="${1:-help}"
  [[ $# -gt 0 ]] && shift

  case "$command" in
    build)   require_docker; cmd_build "$@" ;;
    pull)    require_docker; cmd_pull "$@" ;;
    up)      require_docker; cmd_up "$@" ;;
    down)    require_docker; cmd_down "$@" ;;
    restart) require_docker; cmd_restart "$@" ;;
    logs)    require_docker; cmd_logs "$@" ;;
    status)  require_docker; cmd_status "$@" ;;
    health)  cmd_health "$@" ;;
    help|-h|--help) cmd_help ;;
    *) die "未知命令: ${command}(用 ./deploy.sh help 查看用法)" ;;
  esac
}

main "$@"
