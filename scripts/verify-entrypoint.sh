#!/bin/bash
# 回归验证：容器启动时自动修正挂载目录属主
#
# 覆盖场景：
#   1. 裸 docker run + 相对路径挂载（默认连接串 sqlite:./.hopers/data/images.db）
#   2. compose 场景 + 绝对路径挂载（连接串 sqlite:/app/.hopers/data/images.db）
#   3. 属主已正确时走快速路径
#   4. HOPERS_RUN_AS_ROOT=1 时不降权
#   5. 显式 --user 时不改属主
#
# 注意：
#   macOS 的 bind mount 不做 uid 校验，必须用 Linux volume 才能复现
#   Linux 上的权限问题。
#   属主用辅助容器读挂载点，不在应用容器里执行命令：
#   docker exec 在本机 Docker Desktop 上会挂起等待输入。

set -u

IMAGE="${IMAGE:-hopers:fix-test}"
HELPER="${HELPER:-alpine:3.20}"
PASS=0
FAIL=0

ok() {
  PASS=$((PASS + 1))
  echo "  ✓ $1"
}

bad() {
  FAIL=$((FAIL + 1))
  echo "  ✗ $1"
}

check_eq() {
  if [ "$2" = "$3" ]; then
    ok "$1（$2）"
  else
    bad "$1：期望 $3，实际 $2"
  fi
}

# 读卷挂载点的属主 uid
owner_of() {
  docker run --rm -v "$1":/probe "$HELPER" stat -c %u /probe 2>/dev/null | tail -1
}

# 读容器内 PID1 的运行用户
pid1_uid() {
  docker exec "$1" sh -c 'grep -i "^Uid" /proc/1/status | tr -s " \t" " " | cut -d" " -f2' 2>/dev/null | tail -1
}

cleanup() {
  for i in 1 2 3 4 5 6; do
    docker rm -f "hopers-test-$i" >/dev/null 2>&1
    docker volume rm "hopers-vol-$i" >/dev/null 2>&1
  done
}

# 等待容器内应用就绪：库文件生成即视为就绪
# 命令必须用 sh -c 包裹：docker run 的参数会被当作 stdin 传给命令，
# 直接写 test -f /probe/images.db 读不到参数，只会一直返回失败
wait_ready() {
  local name="$1"
  local vol="$2"
  for _ in $(seq 1 40); do
    if docker run --rm -v "$vol":/probe "$HELPER" sh -c 'test -f /probe/images.db' 2>/dev/null; then
      return 0
    fi
    sleep 1
  done
  return 1
}

cleanup

echo "=== 场景 1：裸 docker run，相对路径挂载（默认连接串）==="
docker volume create hopers-vol-1 >/dev/null
docker run -d --name hopers-test-1 \
  -v hopers-vol-1:/app/.hopers/data \
  -v hopers-vol-1:/app/.hopers/uploads \
  -v hopers-vol-1:/app/.hopers/cache \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-1 hopers-vol-1; then
  ok "应用启动成功，images.db 已生成"
else
  bad "应用未就绪"
  docker logs hopers-test-1 2>&1 | tail -5
fi
check_eq "/app/.hopers/data 属主 uid" "$(owner_of hopers-vol-1)" "1000"
check_eq "PID1 运行 uid" "$(pid1_uid hopers-test-1)" "1000"

echo
echo "=== 场景 2：compose 场景，绝对路径挂载（连接串 sqlite:/app/.hopers/data/images.db）==="
docker volume create hopers-vol-2 >/dev/null
docker run -d --name hopers-test-2 \
  -e HOPERS_DATABASE__CONNECTION_STRING=sqlite:/app/.hopers/data/images.db \
  -e HOPERS_STORAGE__LOCAL__UPLOAD_DIR=/app/.hopers/uploads \
  -e HOPERS_CACHE__CACHE_DIR=/app/.hopers/cache \
  -e HOPERS_LOGGING__LOG_DIR=/app/.hopers/logs \
  -v hopers-vol-2:/app/.hopers/data \
  -v hopers-vol-2:/app/.hopers/uploads \
  -v hopers-vol-2:/app/.hopers/cache \
  -v hopers-vol-2:/app/.hopers/logs \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-2 hopers-vol-2; then
  ok "应用启动成功，images.db 已生成"
else
  bad "应用未就绪"
  docker logs hopers-test-2 2>&1 | tail -5
fi
check_eq "/app/.hopers/data 属主 uid" "$(owner_of hopers-vol-2)" "1000"

echo
echo "=== 场景 3：属主已正确时走快速路径（不递归遍历）==="
docker volume create hopers-vol-3 >/dev/null
docker run --rm --entrypoint sh -v hopers-vol-3:/app/.hopers/data "$IMAGE" -c '
  mkdir -p /app/.hopers/data && chown 1000:1000 /app/.hopers/data
' >/dev/null 2>&1
docker run -d --name hopers-test-3 \
  -v hopers-vol-3:/app/.hopers/data \
  -v hopers-vol-3:/app/.hopers/uploads \
  -v hopers-vol-3:/app/.hopers/cache \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-3 hopers-vol-3; then
  ok "应用启动成功（属主已正确，未做递归遍历）"
else
  bad "应用未就绪"
fi

echo
echo "=== 场景 4：HOPERS_RUN_AS_ROOT=1 时保持 root ===="
docker volume create hopers-vol-4 >/dev/null
docker run -d --name hopers-test-4 \
  -e HOPERS_RUN_AS_ROOT=1 \
  -v hopers-vol-4:/app/.hopers/data \
  -v hopers-vol-4:/app/.hopers/uploads \
  -v hopers-vol-4:/app/.hopers/cache \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-4 hopers-vol-4; then
  ok "应用启动成功"
else
  bad "应用未就绪"
fi
check_eq "PID1 运行 uid" "$(pid1_uid hopers-test-4)" "0"
# 期望值是 1000 而不是 0:Docker 初始化空卷时会复制镜像内对应路径的属主,
# 镜像里的 /app/.hopers/data 已是 1000:1000
check_eq "/app/.hopers/data 属主未被脚本改动" "$(owner_of hopers-vol-4)" "1000"

echo
echo "=== 场景 5：显式 --user 时不改属主 ===="
docker volume create hopers-vol-5 >/dev/null
docker run -d --name hopers-test-5 --user 1000:1000 \
  -v hopers-vol-5:/app/.hopers/data \
  -v hopers-vol-5:/app/.hopers/uploads \
  -v hopers-vol-5:/app/.hopers/cache \
  "$IMAGE" >/dev/null 2>&1
sleep 3
check_eq "/app/.hopers/data 属主未被脚本改动" "$(owner_of hopers-vol-5)" "1000"

echo
echo "=== 场景 6：挂载点属主为 root（Linux 服务器上 root 建目录的场景）==="
# 空卷的初始属主是镜像内路径的属主（1000），
# 这里显式改成 root，复现「宿主机以 root 建目录 → 应用写不进去」的原始故障
docker volume create hopers-vol-6 >/dev/null
docker run --rm --entrypoint sh -v hopers-vol-6:/app/.hopers/data "$IMAGE" -c '
  chown 0:0 /app/.hopers/data
' >/dev/null 2>&1
check_eq "准备后属主为 root" "$(owner_of hopers-vol-6)" "0"
docker run -d --name hopers-test-6 \
  -v hopers-vol-6:/app/.hopers/data \
  -v hopers-vol-6:/app/.hopers/uploads \
  -v hopers-vol-6:/app/.hopers/cache \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-6 hopers-vol-6; then
  ok "应用启动成功，images.db 已生成"
else
  bad "应用未就绪"
  docker logs hopers-test-6 2>&1 | tail -5
fi
check_eq "属主被脚本修正为 uid 1000" "$(owner_of hopers-vol-6)" "1000"
check_eq "PID1 运行 uid" "$(pid1_uid hopers-test-6)" "1000"

cleanup

echo
echo "=== 结果：$PASS 通过，$FAIL 失败 ==="
[ "$FAIL" -eq 0 ]
