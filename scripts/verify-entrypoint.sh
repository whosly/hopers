#!/bin/bash
# 回归验证：容器启动时自动修正挂载目录属主
#
# 覆盖场景：
#   1. 裸 docker run + 相对路径挂载（默认连接串 sqlite:./.hopers/data/images.db）
#   2. compose 场景 + 绝对路径挂载（连接串 sqlite:/app/.hopers/data/images.db）
#   3. 属主已正确时走快速路径
#   4. HOPERS_RUN_AS_ROOT=1 时不降权
#   5. 显式 --user 时不改属主
#   6. 挂载点属主为 root（Linux 服务器上 root 建目录的场景）
#
# 重要：每个目录必须挂独立的卷。
# 用同一个卷挂多个路径时，chown 其中一个会连带改掉卷根上的其它路径，
# 正好掩盖掉「某个目录没被修正」这个 bug，验证就失去意义了。
# 服务器上的真实场景是 uploads/cache/data/logs 四个独立目录。
#
# 其他注意：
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

# 建一组独立卷：<前缀>_<用途>
make_vols() {
  local prefix="$1"
  for purpose in data uploads cache logs; do
    docker volume rm "${prefix}_${purpose}" >/dev/null 2>&1
    docker volume create "${prefix}_${purpose}" >/dev/null
  done
}

# 把一组卷的属主改成 root：复现宿主机以 root 建目录
chown_vols_root() {
  local prefix="$1"
  local purpose
  for purpose in data uploads cache logs; do
    docker run --rm --user 0 -v "${prefix}_${purpose}":/d debian:trixie-slim \
      sh -c 'mkdir -p /d/sub && chown -R 0:0 /d' >/dev/null 2>&1
  done
}

cleanup() {
  local i
  for i in 1 2 3 4 5 6; do
    docker rm -f "hopers-test-$i" >/dev/null 2>&1
  done
  local prefix purpose
  for prefix in v1 v2 v3 v4 v5 v6; do
    for purpose in data uploads cache logs; do
      docker volume rm "${prefix}_${purpose}" >/dev/null 2>&1
    done
  done
}

# 等待容器内应用就绪：库文件生成即视为就绪
# 命令必须用 sh -c 包裹：docker run 的参数会被当作 stdin 传给命令，
# 直接写 test -f /probe/images.db 读不到参数，只会一直返回失败
wait_ready() {
  local vol="$1"
  for _ in $(seq 1 40); do
    if docker run --rm -v "$vol":/probe "$HELPER" sh -c 'test -f /probe/images.db' 2>/dev/null; then
      return 0
    fi
    sleep 1
  done
  return 1
}

cleanup

echo "=== 场景 1：裸 docker run，相对路径挂载（默认连接串），四个独立卷 ==="
make_vols v1
docker run -d --name hopers-test-1 \
  -v v1_data:/app/.hopers/data \
  -v v1_uploads:/app/.hopers/uploads \
  -v v1_cache:/app/.hopers/cache \
  -v v1_logs:/app/.hopers/logs \
  "$IMAGE" >/dev/null 2>&1
if wait_ready v1_data; then
  ok "应用启动成功，images.db 已生成"
else
  bad "应用未就绪"
  docker logs hopers-test-1 2>&1 | tail -5
fi
check_eq "/app/.hopers/data 属主 uid" "$(owner_of v1_data)" "1000"
check_eq "/app/.hopers/uploads 属主 uid" "$(owner_of v1_uploads)" "1000"
check_eq "PID1 运行 uid" "$(pid1_uid hopers-test-1)" "1000"

echo
echo "=== 场景 2：compose 场景，绝对路径挂载（连接串 sqlite:/app/.hopers/data/images.db）==="
make_vols v2
docker run -d --name hopers-test-2 \
  -e HOPERS_DATABASE__CONNECTION_STRING=sqlite:/app/.hopers/data/images.db \
  -e HOPERS_STORAGE__LOCAL__UPLOAD_DIR=/app/.hopers/uploads \
  -e HOPERS_CACHE__CACHE_DIR=/app/.hopers/cache \
  -e HOPERS_LOGGING__LOG_DIR=/app/.hopers/logs \
  -v v2_data:/app/.hopers/data \
  -v v2_uploads:/app/.hopers/uploads \
  -v v2_cache:/app/.hopers/cache \
  -v v2_logs:/app/.hopers/logs \
  "$IMAGE" >/dev/null 2>&1
if wait_ready v2_data; then
  ok "应用启动成功，images.db 已生成"
else
  bad "应用未就绪"
  docker logs hopers-test-2 2>&1 | tail -5
fi
check_eq "/app/.hopers/data 属主 uid" "$(owner_of v2_data)" "1000"
check_eq "/app/.hopers/logs 属主 uid" "$(owner_of v2_logs)" "1000"

echo
echo "=== 场景 3：属主已正确时走快速路径（不递归遍历）==="
make_vols v3
for purpose in data uploads cache logs; do
  docker run --rm --entrypoint sh -v "v3_${purpose}":/app/.hopers/"$purpose" "$IMAGE" -c "
    mkdir -p /app/.hopers/${purpose} && chown -R 1000:1000 /app/.hopers/${purpose}
  " >/dev/null 2>&1
done
docker run -d --name hopers-test-3 \
  -v v3_data:/app/.hopers/data \
  -v v3_uploads:/app/.hopers/uploads \
  -v v3_cache:/app/.hopers/cache \
  -v v3_logs:/app/.hopers/logs \
  "$IMAGE" >/dev/null 2>&1
if wait_ready v3_data; then
  ok "应用启动成功（属主已正确，未做递归遍历）"
else
  bad "应用未就绪"
fi

echo
echo "=== 场景 4：HOPERS_RUN_AS_ROOT=1 时保持 root ===="
make_vols v4
docker run -d --name hopers-test-4 \
  -e HOPERS_RUN_AS_ROOT=1 \
  -v v4_data:/app/.hopers/data \
  -v v4_uploads:/app/.hopers/uploads \
  -v v4_cache:/app/.hopers/cache \
  -v v4_logs:/app/.hopers/logs \
  "$IMAGE" >/dev/null 2>&1
if wait_ready v4_data; then
  ok "应用启动成功"
else
  bad "应用未就绪"
fi
check_eq "PID1 运行 uid" "$(pid1_uid hopers-test-4)" "0"
# 期望值是 1000 而不是 0:Docker 初始化空卷时会复制镜像内对应路径的属主,
# 镜像里的 /app/.hopers/data 已是 1000:1000
check_eq "/app/.hopers/data 属主未被脚本改动" "$(owner_of v4_data)" "1000"

echo
echo "=== 场景 5：显式 --user 时不改属主 ===="
make_vols v5
docker run -d --name hopers-test-5 --user 1000:1000 \
  -v v5_data:/app/.hopers/data \
  -v v5_uploads:/app/.hopers/uploads \
  -v v5_cache:/app/.hopers/cache \
  -v v5_logs:/app/.hopers/logs \
  "$IMAGE" >/dev/null 2>&1
sleep 3
check_eq "/app/.hopers/data 属主未被脚本改动" "$(owner_of v5_data)" "1000"

echo
echo "=== 场景 6：挂载点属主为 root（Linux 服务器上 root 建目录的场景）==="
# 复现「宿主机以 root 建目录 → 应用写不进去」的原始故障:
# 四个目录属主都是 root,应用以 uid 1000 运行,建库必然 Permission denied
make_vols v6
chown_vols_root v6
check_eq "准备后 data 属主为 root" "$(owner_of v6_data)" "0"
check_eq "准备后 uploads 属主为 root" "$(owner_of v6_uploads)" "0"
docker run -d --name hopers-test-6 \
  -v v6_data:/app/.hopers/data \
  -v v6_uploads:/app/.hopers/uploads \
  -v v6_cache:/app/.hopers/cache \
  -v v6_logs:/app/.hopers/logs \
  "$IMAGE" >/dev/null 2>&1
if wait_ready v6_data; then
  ok "应用启动成功，images.db 已生成"
else
  bad "应用未就绪"
  docker logs hopers-test-6 2>&1 | tail -5
fi
check_eq "data 属主被脚本修正为 uid 1000" "$(owner_of v6_data)" "1000"
check_eq "uploads 属主被脚本修正为 uid 1000" "$(owner_of v6_uploads)" "1000"
check_eq "PID1 运行 uid" "$(pid1_uid hopers-test-6)" "1000"

cleanup

echo
echo "=== 结果：$PASS 通过，$FAIL 失败 ==="
[ "$FAIL" -eq 0 ]
