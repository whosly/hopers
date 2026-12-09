# 多阶段构建 Dockerfile for HOPERS
# 第一阶段：构建环境
# FROM rust:1.87-slim AS builder
FROM rust:1-bookworm AS builder

# 安装构建依赖
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# 设置工作目录
WORKDIR /app

# 复制项目文件
# prototypes/ 是编译期输入：页面资源通过 include_str! 内嵌进二进制，
# 缺少它编译会直接失败
COPY Cargo.toml Cargo.lock ./
COPY src/ ./src/
COPY prototypes/ ./prototypes/

# 构建应用程序（Release模式）
# --locked 保证依赖版本与 Cargo.lock 一致，避免每次构建拉取到不同版本
RUN cargo build --release --locked

# 第二阶段：运行环境
FROM debian:bookworm-slim AS runtime

# 安装运行时依赖
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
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
RUN mkdir -p /app/uploads /app/cache /app/data \
    && chown -R hopers:hopers /app

# 设置环境变量标识容器环境
ENV CONTAINER=true

# 切换到非root用户
USER hopers

# 暴露端口
EXPOSE 3000

# 启动应用
CMD ["./hopers"] 