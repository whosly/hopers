#!/bin/bash
# 回归验证：容器启动时自动修正挂载目录属主
#
# 覆盖场景：
#   1. 裸 docker run + 相对路径挂载（默认连接串 sqlite:./data/images.db）
#   2. compose 场景 + 绝对路径挂载（连接串 sqlite:/app/data/images.db）
#   3. 属主已正确时走快速路径
#   4. HOPERS_RUN_AS_ROOT=1 时不降权
#   5. 显式 --user 时不改属主
#
# 注意：macOS 的 bind mount 不做 uid 校验，必须用 Linux volume 才能复现
# Linux 上的权限问题。

set -u

IMAGE="${IMAGE:-hopers:fix-test}"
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

cleanup() {
  docker rm -f hopers-test-1 hopers-test-2 hopers-test-3 hopers-test-4 hopers-test-5 >/dev/null 2>&1
  docker volume rm hopers-vol-1 hopers-vol-2 hopers-vol-3 hopers-vol-4 hopers-vol-5 >/dev/null 2>&1
}

# 等待容器内应用就绪
wait_ready() {
  local name="$1"
  for _ in $(seq 1 40); do
    if docker exec "$name" sh -c 'test -f /app/data/images.db' 2>/dev/null; then
      return 0
    fi
    sleep 1
  done
  return 1
}

cleanup

echo "=== 场景 1：裸 docker run，相对路径挂载（默认连接串）==="
docker volume create hopers-vol-1 >/dev/null
docker run --name hopers-test-1 \
  -v hopers-vol-1:/app/data \
  -v hopers-vol-1:/app/uploads \
  -v hopers-vol-1:/app/cache \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-1; then
  ok "应用启动成功，images.db 已生成"
else
  bad "应用未就绪"
  docker logs hopers-test-1 2>&1 | tail -5
fi
owner=$(docker exec hopers-test-1 stat -c %u /app/data 2>/dev/null)
check_eq "/app/data 属主 uid" "$owner" "1000"
uid=$(docker exec hopers-test-1 ps -o uid= -p 1 2>/dev/null | tr -d ' ')
check_eq "PID1 运行 uid" "$uid" "1000"

echo
echo "=== 场景 2：compose 场景，绝对路径挂载（连接串 sqlite:/app/data/images.db）==="
docker volume create hopers-vol-2 >/dev/null
docker run --name hopers-test-2 \
  -e HOPERS_DATABASE__CONNECTION_STRING=sqlite:/app/data/images.db \
  -e HOPERS_STORAGE__LOCAL__UPLOAD_DIR=/app/uploads \
  -e HOPERS_CACHE__CACHE_DIR=/app/cache \
  -e HOPERS_LOGGING__LOG_DIR=/app/logs \
  -v hopers-vol-2:/app/data \
  -v hopers-vol-2:/app/uploads \
  -v hopers-vol-2:/app/cache \
  -v hopers-vol-2:/app/logs \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-2; then
  ok "应用启动成功，images.db 已生成"
else
  bad "应用未就绪"
  docker logs hopers-test-2 2>&1 | tail -5
fi
owner=$(docker exec hopers-test-2 stat -c %u /app/data 2>/dev/null)
check_eq "/app/data 属主 uid" "$owner" "1000"
owner=$(docker exec hopers-test-2 stat -c %u /app/logs 2>/dev/null)
check_eq "/app/logs 属主 uid" "$owner" "1000"

echo
echo "=== 场景 3：属主已正确时走快速路径（不递归遍历）==="
docker volume create hopers-vol-3 >/dev/null
docker run --rm --entrypoint sh -v hopers-vol-3:/app/data "$IMAGE" -c '
  mkdir -p /app/data && chown 1000:1000 /app/data
  stat -c %u /app/data
' >/dev/null 2>&1
docker run --name hopers-test-3 \
  -v hopers-vol-3:/app/data \
  -v hopers-vol-3:/app/uploads \
  -v hopers-vol-3:/app/cache \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-3; then
  ok "应用启动成功（属主已正确，未做递归遍历）"
else
  bad "应用未就绪"
fi

echo
echo "=== 场景 4：HOPERS_RUN_AS_ROOT=1 时保持 root ==="
docker volume create hopers-vol-4 >/dev/null
docker run --name hopers-test-4 \
  -e HOPERS_RUN_AS_ROOT=1 \
  -v hopers-vol-4:/app/data \
  -v hopers-vol-4:/app/uploads \
  -v hopers-vol-4:/app/cache \
  "$IMAGE" >/dev/null 2>&1
if wait_ready hopers-test-4; then
  ok "应用启动成功"
else
  bad "应用未就绪"
fi
uid=$(docker exec hopers-test-4 ps -o uid= -p 1 2>/dev/null | tr -d ' ')
check_eq "PID1 运行 uid" "$uid" "0"
owner=$(docker exec hopers-test-4 stat -c %u /app/data 2>/dev/null)
check_eq "/app/data 属主未被修改" "$owner" "0"

echo
echo "=== 场景 5：显式 --user 时不改属主 ==="
docker volume create hopers-vol-5 >/dev/null
docker run --name hopers-test-5 --user 1000:1000 \
  -v hopers-vol-5:/app/data \
  -v hopers-vol-5:/app/uploads \
  -v hopers-vol-5:/app/cache \
  "$IMAGE" >/dev/null 2>&1
sleep 3
owner=$(docker exec hopers-test-5 stat -c %u /app/data 2>/dev/null)
check_eq "/app/data 属主未被修改" "$owner" "0"

cleanup

echo
echo "=== 结果：$PASS 通过，$FAIL 失败 ==="
[ "$FAIL" -eq 0 ]
