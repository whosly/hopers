# 多阶段构建 Dockerfile for HOPERS
# 第一阶段：构建环境
#
# 基础镜像锁到与本地一致的 nightly 日期版本：
# 本地开发、镜像构建、CI 三处必须用同一个编译器，
# 否则 CI 的测试结论不能代表镜像里实际跑起来的产物。
# 版本号的单一来源是 rust-toolchain.toml，基础镜像标签与之对应。
FROM rustlang/rust:nightly-2026-09-10 AS builder

# 安装构建依赖
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# 设置工作目录
WORKDIR /app

# 复制项目文件
# rust-toolchain.toml 决定实际使用的工具链版本：
# 基础镜像已内置同版本工具链，这里带上该文件是为了让版本只有一个来源，
# 改版本时不必再手工同步 Dockerfile 的镜像标签。
# web/ 是编译期输入：页面资源通过 include_str! 内嵌进二进制，
# 缺少它编译会直接失败。运行镜像不含这些文件。
# scripts/ 只带构建期要用的两个脚本：读版本号、同步锁文件里的根包版本。
COPY rust-toolchain.toml ./
COPY Cargo.toml Cargo.lock ./
COPY src/ ./src/
COPY web/ ./web/
COPY scripts/version.sh scripts/sync-lock-version.sh ./scripts/

# 同步锁文件里根包自身的版本号。
# Cargo.lock 除了依赖树还记着根包自己的版本，改了 Cargo.toml 的版本号
# 而没同步它，cargo 会判定锁文件需要更新，--locked 随即拒绝构建。
# 同步只动根包那一行版本号，依赖版本一个不改，--locked 的保护因此完整保留；
# 这样版本号只需在 Cargo.toml 里改一处，不用手工维护 Cargo.lock。
RUN chmod +x scripts/version.sh scripts/sync-lock-version.sh \
    && scripts/sync-lock-version.sh

# 构建应用程序（Release模式）
# --locked 保证依赖版本与 Cargo.lock 一致，避免每次构建拉取到不同版本
RUN cargo build --release --locked

# 第二阶段：运行环境
# 运行阶段必须与构建阶段同代发行版：
# 基础镜像 rustlang/rust:nightly-2026-09-10 基于 Debian 13 (trixie, glibc 2.41)，
# 运行镜像若停在 bookworm (glibc 2.36)，链接期要到的 GLIBC_2.38 符号在运行时不存在，
# 镜像能构建成功但一启动就报 "version `GLIBC_2.38' not found"。
FROM debian:trixie-slim AS runtime

# 镜像自描述标签：版本号与提交号由构建参数注入。
# 部署后用 docker inspect 就能确认跑的是哪个版本，不必翻构建日志。
# VERSION 的单一来源是 Cargo.toml 的 package.version，
# CI 与本地构建脚本都从那里取值后传进来。
ARG VERSION=unknown
ARG REVISION=unknown
LABEL org.opencontainers.image.title="hopers" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}" \
      org.opencontainers.image.source="https://github.com/whosly/hopers"

# 安装运行时依赖
# trixie 里 openssl 的运行时包名是 libssl3t64，libssl3 已不存在
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3t64 \
    curl \
    && rm -rf /var/lib/apt/lists/* \
    && apt-get clean

# 创建非root用户
RUN useradd -m -u 1000 hopers

# 设置工作目录
WORKDIR /app

# 从构建阶段复制二进制文件
COPY --from=builder /app/target/release/hopers /app/hopers

# 创建必要的目录
# 数据目录统一收在 .hopers 下,与 config.toml 的默认相对路径一致
# config 是容器内自动生成配置文件的落点,站点入口开关回写到这里
# 挂载覆盖后目录属主来自宿主机,镜像内的准备只覆盖直接 docker run 的场景
RUN mkdir -p /app/.hopers/uploads /app/.hopers/cache /app/.hopers/data /app/.hopers/logs /app/.hopers/config \
    && chown -R hopers:hopers /app

# 入口脚本:修正挂载目录属主后降权运行应用
# 属主修正在容器内完成,宿主机不需要为每个部署单独 chown,
# docker pull 后直接 docker run 即可用
COPY docker/entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod +x /usr/local/bin/entrypoint.sh

# 设置环境变量标识容器环境
ENV CONTAINER=true

# 暴露端口
EXPOSE 3000

# 入口脚本以 root 启动:只用于修正挂载目录属主,
# 随后用 setpriv 降权到 hopers 执行应用,应用进程本身不是 root。
# 不在此处写 USER hopers,否则入口脚本没有权限修正属主。
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]

# 启动应用
CMD ["./hopers"]
