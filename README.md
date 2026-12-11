# HOPERS - Rust图床服务

<div align="center">
</div>

![HOPERS Logo](https://img.shields.io/badge/HOPERS-Rust%20Image%20File%20Server-blue?style=for-the-badge&logo=rust)

<p>
  <img src="https://img.shields.io/badge/Rust-1.85+-orange.svg?style=flat-square" alt="Rust Version">
  <img src="https://img.shields.io/badge/License-Apache License 2.0-blue.svg?style=flat-square" alt="License">
  <img src="https://img.shields.io/badge/Status-Production%20Ready-green.svg?style=flat-square" alt="Status">
  <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20macOS%20%7C%20Windows-lightgrey.svg?style=flat-square" alt="Platform">
</p>

**高性能 Rust 图床服务 • 支持实时转换和智能缓存**

---

<div align="center">
本项目 100% 由 AI 生成。每一行代码、每一个架构决策的实现、每一次提交都由 AI 完成。人类开发者担任决策者和产品经理角色——定义「做什么」，不定义「怎么做」。

</div>

---

## 特性

- **高性能** - Rust编写，内存安全，高并发处理
- **多格式支持** - 支持JPEG、PNG、GIF、WebP、AVIF、ICO 6种主流图片格式
- **实时转换** - 通过URL参数进行图片尺寸、格式、质量转换
- **智能缓存** - 自动缓存转换结果，支持LRU清理策略
- **去重存储** - SHA256哈希去重，避免重复存储
- **目录管理** - 逻辑目录树，多级嵌套；图片可归档到目录，也可随时移回根目录
- **管理面板** - 内置Web管理界面，支持缓存管理、配置和系统监控

## 系统架构

```mermaid
flowchart TD
    %% 客户端
    Client["🌍 HTTP客户端<br/>Web/Mobile/API"]
    
    %% 接入层
    Nginx["🔄 Nginx反向代理<br/>负载均衡·SSL·缓存"]
    Server["🦀 HOPERS服务器<br/>Rust + Axum框架"]
    
    %% Web框架层
    Middleware["🛡️ 中间件层<br/>CORS·日志·限流·认证"]
    Router["🚦 路由层<br/>RESTful API路由"]
    
    %% 处理器层 - 分开排列避免重叠
    ImageH["🖼️ ImageHandler<br/>图片上传·访问·转换"]
    CacheH["⚡ CacheHandler<br/>缓存管理·清理·统计"]
    HealthH["💚 HealthHandler<br/>健康检查·系统监控"]
    StaticH["📁 StaticHandler<br/>静态资源·管理面板"]
    
    %% 服务层 - 分层排列
    ImageS["📸 ImageService<br/>图片业务逻辑"]
    TransformS["🔄 TransformService<br/>格式转换·尺寸调整"]
    CacheS["🧠 CacheService<br/>智能缓存策略"]
    
    %% 工具层
    Utils["🛠️ FormatUtils<br/>格式检测·验证"]
    Transform["⚙️ StaticTransform<br/>图像处理引擎"]
    
    %% 仓储层
    ImageRepo["📊 ImageRepository<br/>图片元数据管理"]
    CacheRepo["🗃️ CacheRepository<br/>缓存索引管理"]
    BaseRepo["🏛️ BaseRepository<br/>通用数据访问"]
    
    %% 数据存储
    SQLite[("🗃️ SQLite<br/>默认轻量级数据库")]
    PostgreSQL[("🐘 PostgreSQL<br/>高性能生产数据库")]
    MySQL[("🐬 MySQL<br/>兼容性数据库")]
    
    %% 文件存储
    Uploads["📤 原图存储<br/>.hopers/uploads<br/>SHA256分层"]
    Cache["⚡ 缓存存储<br/>.hopers/cache<br/>转换结果"]
    
    %% 状态管理
    AppState["🌟 AppState<br/>全局状态管理器"]
    DBPool["🏊 DatabasePool<br/>数据库连接池"]
    Config["⚙️ AppConfig<br/>配置热加载管理"]
    
    %% 垂直主流程 - 避免交叉
    Client --> Nginx
    Nginx --> Server
    Server --> Middleware
    Middleware --> Router
    
    %% 路由到处理器 - 分散连接
    Router --> ImageH
    Router --> CacheH
    Router --> HealthH
    Router --> StaticH
    
    %% 处理器到服务层 - 明确分工
    ImageH --> ImageS
    ImageH --> TransformS
    CacheH --> CacheS
    
    %% 服务层到工具层 - 水平连接
    ImageS --> Utils
    TransformS --> Transform
    
    %% 服务层到仓储层 - 直接对应
    ImageS --> ImageRepo
    CacheS --> CacheRepo
    
    %% 仓储继承关系
    ImageRepo --> BaseRepo
    CacheRepo --> BaseRepo
    
    %% 数据存储连接 - 分开避免重叠
    BaseRepo --> SQLite
    BaseRepo --> PostgreSQL
    BaseRepo --> MySQL
    
    %% 文件存储连接 - 独立路径
    ImageS -.-> Uploads
    CacheS -.-> Cache
    
    %% 状态管理连接 - 侧边路径
    AppState --> DBPool
    AppState --> Config
    DBPool -.-> BaseRepo
    
    %% 样式定义 - 增强可读性
    style Client fill:#e3f2fd,stroke:#1976d2,stroke-width:3px
    style Nginx fill:#f1f8e9,stroke:#689f38,stroke-width:2px
    style Server fill:#fce4ec,stroke:#c2185b,stroke-width:3px
    
    style Middleware fill:#fff3e0,stroke:#f57c00,stroke-width:2px
    style Router fill:#fff3e0,stroke:#f57c00,stroke-width:2px
    
    style ImageH fill:#e8f5e8,stroke:#388e3c,stroke-width:2px
    style CacheH fill:#e8f5e8,stroke:#388e3c,stroke-width:2px
    style HealthH fill:#e8f5e8,stroke:#388e3c,stroke-width:2px
    style StaticH fill:#e8f5e8,stroke:#388e3c,stroke-width:2px
    
    style ImageS fill:#f3e5f5,stroke:#7b1fa2,stroke-width:2px
    style TransformS fill:#f3e5f5,stroke:#7b1fa2,stroke-width:2px
    style CacheS fill:#f3e5f5,stroke:#7b1fa2,stroke-width:2px
    
    style Utils fill:#e1f5fe,stroke:#0277bd,stroke-width:2px
    style Transform fill:#e1f5fe,stroke:#0277bd,stroke-width:2px
    
    style ImageRepo fill:#e0f2f1,stroke:#00695c,stroke-width:2px
    style CacheRepo fill:#e0f2f1,stroke:#00695c,stroke-width:2px
    style BaseRepo fill:#e0f2f1,stroke:#00695c,stroke-width:3px
    
    style SQLite fill:#fff8e1,stroke:#f9a825,stroke-width:2px
    style PostgreSQL fill:#fff8e1,stroke:#f9a825,stroke-width:2px
    style MySQL fill:#fff8e1,stroke:#f9a825,stroke-width:2px
    
    style Uploads fill:#fafafa,stroke:#424242,stroke-width:2px
    style Cache fill:#fafafa,stroke:#424242,stroke-width:2px
    
    style AppState fill:#e8eaf6,stroke:#3f51b5,stroke-width:3px
    style DBPool fill:#e8eaf6,stroke:#3f51b5,stroke-width:2px
    style Config fill:#e8eaf6,stroke:#3f51b5,stroke-width:2px
```

### 存储模型

图片按内容哈希（SHA-256）寻址，这是本项目的既定架构决策，不随上传文件名变化：

| 维度 | 规则 |
|------|------|
| 数据库主键 | 内容哈希，64 位十六进制 |
| 对象键 | `<hash[0..2]>/<hash[2..4]>/<hash>.<ext>`，按哈希前 4 位两级分片 |
| 落盘路径 | 本地后端为 `.hopers/uploads/<对象键>`；对象存储后端为桶内 `<前缀>/<对象键>` |
| 扩展名 | 由文件内容嗅探出的真实 MIME 推导，不信任客户端提供的扩展名 |
| 访问标识 | URL 使用哈希，转换参数以 `@` 追加在哈希之后 |
| 原始文件名 | 作为元信息存于 `images.original_name` 列，仅用于展示与按文件名搜索，不参与寻址 |

由此带来的性质：同一份内容只存一份，重复上传自动去重；文件名可随意修改而不影响已有链接；目录是逻辑结构，与磁盘路径解耦。

### 存储后端

原图存放在哪里由配置决定，业务代码不感知底层实现：

| 后端 | 配置值 | 适用场景 |
|------|--------|----------|
| 本地文件系统 | `local` | 单机部署、数据随实例走 |
| S3 兼容对象存储 | `s3` | 阿里云 OSS、MinIO、AWS S3 等 |

```toml
[storage]
backend = "s3"
max_file_size = "10MB"

[storage.s3]
endpoint = "https://oss-cn-hangzhou.aliyuncs.com"
region = "oss-cn-hangzhou"
bucket = "my-images"
prefix = "images"
force_path_style = true
access_key_id = ""
secret_access_key = ""
```

对象键的生成规则与本地存储一致（`<hash[0..2]>/<hash[2..4]>/<hash>.<ext>`），因此切换后端不影响对象键的形态。转换结果缓存始终落在本地，原因与限制见 [存储后端设计](docs/存储后端设计.md)。

## 快速开始

### 本地运行

```bash
# 克隆项目
git clone https://github.com/whosly/hopers
cd hopers

# 运行
cargo run --release
```

首次启动会自动创建管理员账号 `admin`，初始密码是强随机值，**只在启动日志里输出一次**（上面的终端输出里，往下翻找「初始密码」）。取到后到 `/admin/login` 登录并改密。

### Docker 运行

用 `deploy.sh` 编排（推荐）：它负责准备数据目录、启停容器并等待健康检查通过。

```bash
./deploy.sh up        # 构建并启动（镜像缺失时自动构建）
./deploy.sh status    # 查看容器与健康状态
./deploy.sh logs      # 跟踪日志
./deploy.sh down      # 停止容器（宿主数据目录保留）
```

镜像名由仓库与版本两段拼出，分别用 `DEPLOY_REPO` 与 `DEPLOY_VERSION` 指定。版本号不用手打完整镜像串：

```bash
DEPLOY_REPO=crpi-xxxx.cn-hangzhou.personal.cr.aliyuncs.com/whosly/hopers \
DEPLOY_VERSION=latest \
DEPLOY_PORT=8080 ./deploy.sh pull && DEPLOY_PORT=8080 ./deploy.sh up --no-build
```

`DEPLOY_VERSION` 留空时，有源码就读 `Cargo.toml` 的版本号（与镜像标签同一来源），没有源码则回退到 `local`。部署服务器上通常没有源码，这时要显式写版本号。需要精确控制完整标签时用 `DEPLOY_IMAGE` 整体指定，优先级最高。

`DEPLOY_` 开头的配置项既可以用命令行环境变量传，也可以写进仓库根目录的 `.env`；两处都读，进程环境变量优先。`.env` 不存在属于正常情况，此时全部用默认值。

也可以直接用 docker compose：

```bash
docker compose up -d
docker compose logs -f
```

不用编排时的最小启动方式：

```bash
docker pull crpi-5erijyxypah62cv9.cn-hangzhou.personal.cr.aliyuncs.com/whosly/hopers:latest

# 配置 HOPERS_AUTH__PUBLIC_BASE_URL 的目的是启用找回密码
docker run --pull always -d  --name hopers \
  -p 13000:3000 \
  -e HOPERS_AUTH__PUBLIC_BASE_URL=http://你的对外地址:13000 \
  -v ./.hopers/uploads:/app/.hopers/uploads \
  -v ./.hopers/cache:/app/.hopers/cache \
  -v ./.hopers/data:/app/.hopers/data \
  -v ./.hopers/logs:/app/.hopers/logs \
  -v ./.hopers/config:/app/.hopers/config \
  crpi-5erijyxypah62cv9.cn-hangzhou.personal.cr.aliyuncs.com/whosly/hopers:latest
```

`HOPERS_AUTH__PUBLIC_BASE_URL` 只在找回密码时需要，但必须配：留空或不是绝对地址时找回密码接口直接失败，不会发出链接。容器方式用上面的 `-e` 注入即可，不要求宿主机有 `.env` 文件。

容器首次启动时会在 `.hopers/config/` 下自动生成一份 `config.toml`，「系统设置」页的站点入口开关可以直接保存。也可以把对外地址写进这份文件的 `[auth]` 段 `public_base_url`，改完重启容器。

```toml
[auth]
public_base_url = "http://你的对外地址:13000"
```

数据目录需要事先存在，Docker 不会自动创建挂载点时目录属主由镜像的入口脚本修正。

### 内存上限

三种容器启动方式都能限制容器的最大内存。限额由内核施加（cgroup），超出后容器被 OOM Killer 终止；应用在「系统监控」页读到的内存上限就是这个值。`DEPLOY_MEM_LIMIT` 只作用于 `docker compose` 与 `deploy.sh`；`cargo run` 直接运行在宿主机上，不读取这个变量，监控页会回退显示宿主机总内存。监控页的「内存上限」是限额本身，「可用内存」明细才是限额减去进程常驻内存；「进程虚拟内存」是地址空间大小，不代表实际占用。

| 启动方式 | 配置方式 | 示例 |
|---|---|---|
| `deploy.sh` | `DEPLOY_MEM_LIMIT` 环境变量 | `DEPLOY_MEM_LIMIT=512m ./deploy.sh up` |
| `docker compose` | 同一个环境变量 | `DEPLOY_MEM_LIMIT=512m docker compose up -d` |
| `docker run` | `--memory` 参数 | `docker run --memory=512m ...` |

单位支持 `B` / `K` / `M` / `G`（如 `512m`、`2g`）。不设置表示不限制，容器可用内存跟随宿主机。

`DEPLOY_MEM_LIMIT` 也可以写进 `.env`，`deploy.sh` 与 `docker compose` 都会读取该变量：

```dotenv
# 容器内存上限,留空表示不限制
DEPLOY_MEM_LIMIT=512m
```

数据目录统一收在 `.hopers` 下：`uploads`（原图）、`cache`（转换缓存）、`data`（SQLite 库）、`logs`（日志）、`config`（自动生成的配置文件）。容器内路径与宿主机同名，`.hopers/uploads` 这样的相对路径在两边解析到同一个位置，改配置时不用记两套路径。

首次启动会自动创建管理员账号 `admin`，初始密码是强随机值，**只在启动日志里输出一次**：

```bash
docker logs hopers 2>&1 | grep "初始密码"
```

取到后到 `/admin/login` 登录，进「账号信息」页改密。账号只在第一次创建，后续重启不会重新生成密码。详见「登录与权限」。

应用进程以非 root 用户（uid 1000）运行。宿主机的 `.hopers` 下各目录若由 root 创建，属主是 `root:root`，容器内的非 root 进程写不进去，会报「创建数据库文件失败: Permission denied」。镜像的入口脚本会在启动时把挂载目录的属主改成 uid 1000，再降权运行应用，因此宿主机不需要为每个部署单独执行 `chown`，`docker pull` 后直接 `docker run` 即可。需要让应用以 root 运行时加 `-e HOPERS_RUN_AS_ROOT=1`。配置通过 `HOPERS_` 前缀的环境变量注入，嵌套项用双下划线分隔（如 `HOPERS_STORAGE__LOCAL__UPLOAD_DIR=/app/.hopers/uploads`）；单下划线只会形成顶层键，不会命中配置项。敏感值（对象存储密钥、数据库连接串）写在 `.env` 里，由 compose 注入容器。

若报「创建数据库文件失败: Permission denied」，先确认镜像版本：`docker inspect --format '{{.Id}}' <镜像>` 看是否为最新构建。属主修正依赖入口脚本从连接串推导数据目录，推导失败时 `/app/.hopers/data` 不会被修正，报错即为此症状。`scripts/verify-entrypoint.sh` 可在本地复现该场景（需 Linux volume，macOS 的 bind mount 不做 uid 校验）。

宿主机 nginx 做反向代理时，配置模板在 `docker/nginx/nginx.conf`，拷到宿主机 nginx 配置目录后按实际域名与端口改。页面与 CSS/JS 在编译期内嵌进二进制，由应用自身的 `/assets/*` 路由提供，nginx 不需要单独转发静态资源。

### 自动构建与推送

`.github/workflows/docker-image.yml` 在代码推到 `main` 分支后自动构建镜像并推送到阿里云 ACR（容器镜像服务个人版）：

1. 跑格式检查、静态检查与单元测试，不通过则中止；
2. 分别在 amd64 与 arm64 原生 runner 上构建镜像，各自启动容器做健康检查与页面抽查；
3. 校验通过后推送架构标签（`<标签基名>-amd64` 与 `<标签基名>-arm64`）；
4. 把两个架构的产物合成一个 manifest list，推送多架构标签（`<标签基名>`）。

标签基名有三类：

| 基名 | 何时产出 | 语义 |
|---|---|---|
| `latest` | 每次默认分支构建 | 指向最新产物，会随每次构建移动 |
| `<版本号>`（如 `0.4.0`） | 默认分支构建，远端还没有该版本时 | 版本标签，取自 `Cargo.toml` 的 `package.version`，发布后不再改写 |
| `sha-<提交号>` | 每次构建 | 指向该次提交，供按提交定位与回滚 |

版本号只从 `Cargo.toml` 的 `package.version` 取，CI 发布流程与本地构建脚本读同一个文件，标签不会与应用实际版本对不上。

改版本号只需改 `Cargo.toml` 一处，不必手工维护 `Cargo.lock`。`Cargo.lock` 除了依赖树还记着根包自己的版本，两边不一致时 cargo 会判定锁文件需要更新，`--locked` 随即拒绝构建。构建前会跑 `scripts/sync-lock-version.sh` 定点同步 `Cargo.lock` 里根包那一行版本号，依赖版本一个不动，`--locked` 对依赖的锁定保护完整保留。该脚本同时在 CI 的测试步骤与镜像构建里执行。

版本标签不可改写：同一个版本号始终指向同一个镜像，按版本部署与回滚因此可预期。远端已有该版本时跳过发布，不会覆盖——需要出新内容就提升 `Cargo.toml` 里的版本号。版本变更后若首次构建失败导致标签没推上去，重跑工作流即可补上（远端此时还没有该版本）。

原先的 `main` 标签已移除。已用 `:main` 部署的机器需要改成拉 `:latest` 或对应版本号，否则该机器上的镜像不会再更新。

`latest` 是 manifest list，同时包含 `linux/amd64` 与 `linux/arm64` 两个条目。Docker 拉取时按宿主架构自动挑选对应的那一份，x86_64 服务器与 Mac 用户拉同一个标签即可，不需要分别指定。Mac 上没有 macOS 版本的容器镜像：Docker 不提供 macOS 容器运行时，容器共享宿主内核，Mac 上的 Docker Desktop 跑的是一层 Linux 虚拟机。

需要单独拉某个架构时用架构标签，例如排查 arm64 专属问题时：

```bash
docker pull crpi-5erijyxypah62cv9.cn-hangzhou.personal.cr.aliyuncs.com/whosly/hopers:latest-arm64
```

两个架构用各自的原生 runner 构建，不用 QEMU 模拟：本项目依赖 `ring` 与 `aws-lc-sys`，含汇编与 C 代码，模拟编译慢且容易在汇编环节出问题。GitHub 的 arm64 原生 runner 标签是 `ubuntu-24.04-arm`，该标签在公开仓库免费，私有仓库需要付费的 larger runner。

页面资源在编译期通过 `include_str!` 内嵌进二进制，改 `web/` 下的页面也会重建镜像。

本地开发、镜像构建、CI 三处使用同一个编译器，版本锁在仓库根目录的 `rust-toolchain.toml`。锁到具体日期而不是笼统的 `nightly`：nightly 按日期发布，同一个版本号会横跨整个月、不同日期的 commit 不同，rustfmt 的格式化规则也可能随版本变化，会让「本地通过、CI 失败」这类误报出现。升级时改 `rust-toolchain.toml` 的日期，并同步确认 Dockerfile 的基础镜像标签与工作流的 `toolchain` 输入。

ACR 不识别 OCI 1.1 的空描述符（`application/vnd.oci.empty.v1+json`），而 `provenance` 与 `sbom` 生成的 attestation manifest 会引用它，推送时会被拒（`unknown manifest class`），所以构建步骤关掉了这两项。关掉后每个架构产出的是干净的普通 image manifest，合成多架构清单时也不会混入 `unknown/unknown` 平台的附属条目。

合成多架构清单用 `docker buildx imagetools create`，不用 `docker manifest create --amend`：后者会复用本机的清单缓存，缓存命中时合出来的条目指向上一轮的旧摘要，且在 Docker 29 的 containerd 镜像存储下会拒绝把 index 类型的成员放进清单。

运行镜像与构建镜像必须同代发行版。构建基础镜像基于 Debian 13 (trixie)，运行镜像若停在 Debian 12 (bookworm)，镜像能构建成功但启动即报 `GLIBC_2.38 not found`。

首次启用前需要在 ACR 控制台创建命名空间与镜像仓库（个人版不会随推送自动创建），在「仓库管理 → 访问凭证」设置固定密码，再在 GitHub 仓库的 Actions Secrets 中配置 `ACR_USERNAME` 与 `ACR_PASSWORD`。个人版不支持临时凭据，只支持固定密码，因此建议用独立 RAM 子账号承载并定期轮换。

服务器拉取前登录一次，凭据落在服务器的 `~/.docker/config.json`：

```bash
docker login crpi-5erijyxypah62cv9.cn-hangzhou.personal.cr.aliyuncs.com -u <用户名>
```

之后即可拉取并更新：

```bash
DEPLOY_REPO=crpi-5erijyxypah62cv9.cn-hangzhou.personal.cr.aliyuncs.com/whosly/hopers \
DEPLOY_VERSION=latest \
DEPLOY_PORT=8080 ./deploy.sh pull && DEPLOY_PORT=8080 ./deploy.sh up --no-build
```

按版本部署时把版本号换成目标版本（如 `0.4.0`）：

```bash
DEPLOY_REPO=crpi-5erijyxypah62cv9.cn-hangzhou.personal.cr.aliyuncs.com/whosly/hopers \
DEPLOY_VERSION=0.4.0 \
DEPLOY_PORT=8080 ./deploy.sh pull && DEPLOY_PORT=8080 ./deploy.sh up --no-build
```

版本标签发布后不再改写，同一个版本号始终是同一份产物。按版本回滚时把 `DEPLOY_VERSION` 换成目标版本号；需要回到某次具体提交时用 `sha-<提交号>`，重新拉取即可。

## 使用示例

### 上传图片

```bash
curl -F "file=@image.jpg" http://localhost:3000/upload
```

### 图片访问

```bash
# 原图
http://localhost:3000/images/a1b2c3d4...

# 转换 - 宽度800px
http://localhost:3000/images/a1b2c3d4...@w800

# 复杂转换 - 尺寸+格式+质量
http://localhost:3000/images/a1b2c3d4...@w800_h600_jpeg_q90
```

### 转换参数

| 参数 | 说明 | 示例 |
|------|------|------|
| `w{数字}` | 最大宽度 | `w800` |
| `h{数字}` | 最大高度 | `h600` |
| `{格式}` | 目标格式 | `jpeg`, `png`, `webp`, `avif`, `ico` |
| `q{数字}` | 质量1-100 | `q90` |
| `na[w/b/#hex]` | 去透明+背景色 | `naw`(白), `nab`(黑), `na#ff0000` |

## 目录管理

目录是逻辑结构：图片始终按内容哈希存放在存储后端的指定位置，归档关系单独记录，因此同一张图片可以同时属于多个目录，存储上不会产生副本。根目录存放未归档的图片，同时可以包含一级子目录。

上传时记录的原始文件名保留在 `images.original_name` 列，后台列表与详情会展示；`/api/images/query` 的 `search` 参数同时匹配哈希与原始文件名。存量图片上传时没有记录过文件名，该字段为空，后台显示为占位符。

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | `/api/folders` | 获取目录树，含各目录图片数与子目录数 |
| POST | `/api/folders` | 新建目录，字段 `name`、`parent_id`（根目录传 `null`） |
| GET | `/api/folders/list` | 获取目录平铺列表 |
| PATCH | `/api/folders/{id}` | 重命名目录，字段 `name` |
| DELETE | `/api/folders/{id}` | 删除目录及其子目录，目录内图片回到根目录 |
| POST | `/api/images/move` | 移动图片到目录，字段 `hashes`、`folder_id`（传 `null` 表示回到根目录） |

查询图片时可用 `folder_id` 限定目录，用 `in_root=true` 取未归档图片：

```bash
# 新建目录
curl -X POST http://localhost:3000/api/folders \
  -H "Content-Type: application/json" \
  -d '{"name":"产品截图","parent_id":null}'

# 移动图片到目录
curl -X POST http://localhost:3000/api/images/move \
  -H "Content-Type: application/json" \
  -d '{"hashes":["a1b2c3d4"],"folder_id":1}'

# 查询目录内的图片 / 未归档的图片
curl "http://localhost:3000/api/images/query?folder_id=1"
curl "http://localhost:3000/api/images/query?in_root=true"
```

上传时带上 `folder_id` 字段可直接把图片存入指定目录：

```bash
curl -F "file=@image.jpg" -F "folder_id=1" http://localhost:3000/upload
```

## 配置

本地运行时会自动创建 `config.toml` 配置文件，包含所有配置项的详细说明。修改配置后重启服务即可生效（站点入口两个开关除外，保存即生效）。

容器部署时同样会自动生成配置文件，落在数据目录的 `config` 子目录下（默认 `.hopers/config/config.toml`），这样「系统设置」页的开关有可写回的目标。

配置有三个来源，同一个键在三处都有时取优先级最高的：

| 优先级 | 来源 | 用途 |
|---|---|---|
| 最高 | 进程环境变量 | 容器编排注入、临时覆盖 |
| 中 | `.env` 文件 | 存放凭据密钥等敏感值，不进版本库 |
| 最低 | `config.toml` | 常规配置与默认值 |

键名在环境变量与 `.env` 里通用，与 `config.toml` 的段落一一对应：前缀 `HOPERS_`，嵌套项用双下划线分隔，`[storage.s3]` 段下的项用两个双下划线。

| `config.toml` | 环境变量 / `.env` 键名 |
|---|---|
| `[server]` `host` | `HOPERS_SERVER__HOST` |
| `[server]` `port` | `HOPERS_SERVER__PORT` |
| `[site]` `enable_admin` | `HOPERS_SITE__ENABLE_ADMIN` |
| `[storage.s3]` `access_key_id` | `HOPERS_STORAGE__S3__ACCESS_KEY_ID` |
| `[database]` `connection_string` | `HOPERS_DATABASE__CONNECTION_STRING` |

```bash
export HOPERS_SERVER__PORT=8080
export HOPERS_SITE__ENABLE_DOCS=false
export HOPERS_STORAGE__S3__ACCESS_KEY_ID=...
export HOPERS_STORAGE__S3__SECRET_ACCESS_KEY=...
```

服务是否对外暴露由 `server.host` 决定：`0.0.0.0` 可从其他机器访问，`127.0.0.1` 只允许本机。该值随环境变化，放在 `.env` 里切换，不必改入库的 `config.toml`：

```dotenv
# 对外提供服务
HOPERS_SERVER__HOST=0.0.0.0
```

`.env` 文件在程序的工作目录下查找，键名与上面一致，因此同一份文件既能交给本进程读取，也能直接用于 `docker-compose` 的 `env_file` 或 `docker run --env-file`。复制 `.env.example` 为 `.env` 后填入真实值：

```bash
cp .env.example .env
```

`.env` 已被 `.gitignore` 排除，不会进版本库；`.env.example` 是模板，入库供他人复制。模板与真实文件保持同构：增删配置项先改模板再同步真实文件。`.env` 里留空的键视为未设置，仍取 `config.toml` 里的值。

对象存储的密钥不写默认值，缺失即启动失败；真实值只放 `.env` 或环境变量，不落进配置文件。

用 docker compose 部署时，`.env` 里的值会注入容器；compose 文件里的默认值形如 `${HOPERS_SERVER__PORT:-3000}`，`.env` 中有对应键时以 `.env` 为准。

## 日志

### 输出位置

| 目标 | 路径 | 格式 | 说明 |
|------|------|------|------|
| 控制台 | 标准输出 | 紧凑格式（compact） | 容器里由 `docker logs` 查看 |
| 文件 | `logging.log_dir` 目录 | JSON 行 | 目录为空时只输出到控制台 |

`logging.log_dir` 默认为 `.hopers/logs`（相对程序工作目录），容器内即 `/app/.hopers/logs`。日志文件名按天轮转：`hopers.<日期>.log`；同一天内超过 `logging.max_log_size`（默认 10MB）再按大小切出 `hopers.<日期>.<序号>.log`。

```bash
# 容器内看控制台日志
docker logs -f hopers

# 看落盘的 JSON 日志
tail -f .hopers/logs/hopers.$(date -u +%F).log
```

### 控制台格式

每行一条，字段依次为时间戳、级别、消息正文：

```text
2026-12-10T08:37:37.787219Z  INFO 启动图床服务...
2026-12-10T08:37:37.788145Z  INFO 200  GET | 127.0.0.1       |    2ms | /health
```

访问日志的字段含义：

| 字段 | 说明 |
|------|------|
| 状态码 | HTTP 响应状态码 |
| 方法 | 请求方法 |
| 客户端 IP | 由统一解析器得到，代理场景下取可信转发头 |
| 耗时 | 单位随量级在 `ms` / `µs` / `ns` 之间切换 |
| 路径 | 请求 URI |

列之间用 `|` 分隔，状态码与方法右对齐、客户端 IP 左对齐，便于按列查看。耗时不足 1ms 时输出 `µs`，不足 1µs 时输出 `ns`。

颜色由 `logging.enable_color` 控制，且只在标准输出是终端时生效：输出被重定向到文件、管道或日志采集器时不输出颜色序列，避免转义码干扰日志内容。

### 文件格式

每行一个 JSON 对象，便于用 `jq` 等工具处理：

```json
{"timestamp":"2026-12-10T08:37:37.787219Z","level":"INFO","fields":{"message":"启动图床服务..."},"target":"hopers::server"}
```

`level` 是日志级别，`fields.message` 是正文，`target` 是产生日志的模块。文件里不含颜色转义码。

### 配置项

| `config.toml` | 环境变量 | 默认值 | 说明 |
|---|---|---|---|
| `logging.level` | `HOPERS_LOGGING__LEVEL` | `info` | 级别：trace / debug / info / warn / error |
| `logging.enable_color` | `HOPERS_LOGGING__ENABLE_COLOR` | `true` | 是否允许着色，标准输出不是终端时自动关闭 |
| `logging.log_dir` | `HOPERS_LOGGING__LOG_DIR` | `.hopers/logs` | 日志目录，留空表示只输出到控制台 |
| `logging.max_log_size` | `HOPERS_LOGGING__MAX_LOG_SIZE` | `10MB` | 单文件大小上限，0 表示只按天轮转 |

## 站点入口开关

`config.toml` 的 `[site]` 段决定首页展示哪些入口：

| 配置项 | 说明 |
|------|------|
| `enable_docs` | 是否展示 API 文档入口；关闭后首页不再显示「API 文档」链接 |
| `enable_admin` | 是否展示后台控制台入口；关闭后首页不再显示「进入控制台」链接 |

开关只收起入口链接，对应页面仍可直接访问（控制台本身需要登录才能进入）。开关可在「系统设置」页调整，保存后立即生效并写回 `config.toml`；也可以直接改配置文件后重启服务。

容器部署时，程序会在数据目录下自动生成一份 `config.toml`（默认 `.hopers/config/config.toml`），因此「系统设置」页的开关可以正常保存。配置来源的优先级不变：环境变量 > `.env` > `config.toml`。需要用环境变量强制固定开关时，设置 `HOPERS_SITE__ENABLE_DOCS` 与 `HOPERS_SITE__ENABLE_ADMIN`；此时环境变量会覆盖页面上保存的值。

| 方法 | 路径 | 说明 |
|------|------|------|
| PATCH | `/api/config/site` | 调整站点入口开关，字段 `enable_docs`、`enable_admin` |

```bash
curl -X PATCH http://localhost:3000/api/config/site \
  -H "Content-Type: application/json" \
  -d '{"enable_docs":true,"enable_admin":false}'
```

「系统设置」还可以修改四项运行时配置，保存后立即生效并写回 `config.toml`：

| 配置项 | 配置键 | 说明 |
|---|---|---|
| CORS 允许来源 | `server.cors_allowed_origins` | 逗号分隔的绝对地址，留空禁用；不接受通配符 |
| 单文件上限 | `storage.max_file_size` | 支持 B/KB/MB/GB；进程内硬上限至少 100MB，启动时把该键配得更大则硬上限随之提高，运行中不得超过启动值 |
| 缓存最大条目数 | `cache.max_cache_entries` | 写入前检查；调低后立即按热度裁剪历史缓存 |
| 缓存最大容量 | `cache.max_cache_size` | 写入前检查；调低后立即按热度裁剪历史缓存 |

```bash
curl -X PATCH http://localhost:3000/api/config/runtime \
  -H "Content-Type: application/json" \
  -d '{
    "cors_allowed_origins": "https://example.com, https://admin.example.com",
    "max_file_size": "10MB",
    "max_cache_entries": 10000,
    "max_cache_size": "100MB"
  }'
```

旧配置里 `enable_cors = true` 但没有来源白名单时按禁用处理，避免继承“允许任意来源”的行为。由 `HOPERS_` 环境变量固定的键会在页面置灰，接口返回 `5001`，因为写 `config.toml` 不会改变运行值。配置写回采用临时文件加原子替换，保留原有注释与其他配置段。

## 页面入口

| 路径 | 说明 | 需要登录 |
|------|------|------|
| `/` | 产品白皮书首页（对外宣传页） | 否 |
| `/docs` | API 文档 | 否 |
| `/admin` | 控制台总览 | 是 |
| `/admin/images` | 图片管理 | 是 |
| `/admin/cache` | 缓存管理 | 是 |
| `/admin/monitor` | 系统监控 | 是 |
| `/admin/settings` | 系统设置 | 是 |
| `/admin/account` | 账号信息与修改密码 | 是 |
| `/admin/login` | 登录页 | 否 |
| `/admin/forgot-password` | 找回密码 | 否 |
| `/admin/reset-password` | 重置密码 | 否 |

> 前端页面源码位于项目根目录 `web/`，编译时通过 `include_str!` 内嵌进二进制，运行镜像内不含页面文件。
>
> 页面原型位于 `prototypes/`，是静态 HTML，双击即可离线打开评审。原型是需求的表达形式，开发页面前先读 `prototypes/overview.html`；实现与原型不一致时先查原型怎么定。用法见 `prototypes/README.md`。

## 登录与权限

控制台的页面与后台接口都需要登录：会话令牌放在 `HttpOnly` Cookie 里，服务端只存令牌哈希。登录需要图形验证码，登录连续失败达到阈值后账号会被锁定一段时间。

首次启动会自动创建管理员账号，初始密码是强随机值，**只在启动日志里输出一次**，不落盘。日志里的原文长这样：

```text
WARN 已创建初始管理员账号: admin，初始密码: @Ks_Ke+o8##8Mc5r$nq3（仅本次显示，请立即登录并修改）
```

按部署方式取密码：

```bash
# Docker 容器
docker logs hopers 2>&1 | grep "初始密码"

# deploy.sh 编排（compose logs 不带 -f，打印完即退出）
docker compose logs 2>&1 | grep "初始密码"

# 本地直接运行
cargo run --release 2>&1 | grep "初始密码"
```

容器重启、镜像更新、重复执行 `deploy.sh up` 都不会重新生成密码：账号只在第一次创建。密码丢了走「找回密码」，需要三样东西：配好 SMTP（`HOPERS_MAIL__*`）、给管理员账号填邮箱（`HOPERS_AUTH__ADMIN_EMAIL`，重置链接发到这个邮箱）、配好对外访问地址（`HOPERS_AUTH__PUBLIC_BASE_URL`）。

`HOPERS_AUTH__PUBLIC_BASE_URL` 必须是带 `http://` 或 `https://` 的绝对地址，例如 `https://img.example.com` 或本地调试用的 `http://localhost:3000`。留空或只填主机名时不会发信：相对路径在邮件里既打不开也点不了。不采信请求 Host 头，因为它可以被伪造，链接指向攻击者域名会泄露重置令牌。邮件同时提供 HTML 正文，重置链接可直接点击，也保留纯文本地址供复制。

这个键三种来源都能配，按场景选一种即可：本地直接运行时写 `config.toml` 的 `[auth] public_base_url`；`docker run` 用 `-e HOPERS_AUTH__PUBLIC_BASE_URL=...`，或用 `--env-file` 指向任意 env 文件（文件名不必是 `.env`）；docker compose 在 `.env` 里设置 `HOPERS_AUTH__PUBLIC_BASE_URL`。环境变量优先级高于 `config.toml`。

管理员邮箱以 `HOPERS_AUTH__ADMIN_EMAIL` 为准，每次启动都会同步到管理员账号：改了配置重启即生效，日志里出现「已将管理员邮箱同步为配置值」。配置留空时不覆盖已有邮箱，避免把能用来找回密码的地址清掉。手工改库里的邮箱会在下次启动被配置值覆盖。

| 接口 | 说明 |
|------|------|
| `GET /api/auth/captcha` | 获取图形验证码 |
| `POST /api/auth/login` | 登录，返回会话 Cookie |
| `POST /api/auth/logout` | 退出登录 |
| `GET /api/auth/account` | 当前账号信息与权限点 |
| `POST /api/auth/password/forgot` | 发起找回密码（发邮件） |
| `POST /api/auth/password/reset` | 用邮件令牌重置密码 |
| `POST /api/auth/password/change` | 修改当前账号密码 |

图床的对外能力（`/upload`、`/images/{hash}`、`/api/images/query` 等）不受登录限制：那是产品对外的契约。后台的运维接口（`/api/system/*`、`/api/cache/*`、`/api/config/*`、`/api/monitor/*`）需要登录。

找回密码依赖 SMTP，配置在 `.env` 或环境变量里（`HOPERS_MAIL__SMTP_HOST` 等）；未配置时接口明确报「发信失败」，不会静默跳过。

## 系统监控

「系统监控」菜单（`/admin/monitor`）按 tab 分四块呈现：

| tab | 内容 |
|---|---|
| 系统信息 | CPU 核数与进程占用、进程内存占用（RSS）、可用内存、内存上限与使用率、进程与系统运行时长 |
| 服务状态 | 数据库、存储后端、缓存目录、SMTP 通道的可用性 |
| 请求统计 | 按接口类别（系统接口、后台页面、认证接口、缓存接口等）统计成功与失败次数、平均耗时 |
| 数据统计 | 图片数与占用、文件夹数、缓存数与占用、账号数、会话数 |

内存上限取容器 cgroup 限额；没有容器限额时取系统物理内存，并在响应里用 `limit_source` 标明来源。

## 支持格式

| 格式 | 扩展名 | 读取 | 写入 | URL转换 | 质量控制 |
|------|--------|------|------|---------|----------|
| **JPEG** | .jpg, .jpeg | ✅ | ✅ | ✅ | ✅ |
| **PNG** | .png | ✅ | ✅ | ✅ | ✅ |
| **GIF** | .gif | ✅ | ✅ | ✅ | ❌ |
| **WebP** | .webp | ✅ | ✅ | ✅ | ✅ |
| **AVIF** | .avif | ✅ | ✅ | ✅ | ❌ |
| **ICO** | .ico | ✅ | ✅ | ✅ | ❌ |

### 转换能力说明

- **完全支持**: 可读取、写入、URL参数转换
- ❌ **仅存储**: 支持上传存储原图，不支持参数转换
- **动画处理**: GIF/WebP动画转换时自动提取第一帧
- **质量控制**: JPEG、PNG、WebP支持质量参数优化
- **智能压缩**: PNG根据质量参数智能选择压缩级别和滤波器

---

<div align="center">
This project is 100% generated by AI. Every line of code, every implementation of an architectural decision, and every commit was made by AI. The human developer acts as decision-maker and product owner — defining "what" to build, not "how" to build it.
</div> 