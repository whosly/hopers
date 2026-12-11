use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::utils::{AppError, ByteSize, Duration, ErrorCode};

/// 全局配置实例
static CONFIG: OnceLock<AppConfig> = OnceLock::new();

/// 运行时使用的配置文件路径
///
/// 配置文件不存在时（例如容器内首次启动），程序会按模板自动生成一份，
/// 此处记录生成的位置，系统设置页据此把开关回写到文件。
static CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// 配置文件路径的环境变量名
///
/// 显式指定配置文件位置时使用；不设置时按默认路径查找，
/// 容器内自动生成的配置文件落在数据目录下。
const CONFIG_FILE_ENV: &str = "HOPERS_CONFIG_FILE";

/// 容器内自动生成配置文件的默认位置
///
/// 放在数据目录的 config 子目录下：该目录已挂载到宿主机，
/// 容器重建后配置不会丢；程序只需在父目录可写即可新建文件。
const CONTAINER_CONFIG_PATH: &str = ".hopers/config/config.toml";

/// 应用配置结构体
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub storage: StorageConfig,
    pub database: DatabaseConfig,
    pub logging: LoggingConfig,
    pub cache: CacheConfig,
    pub site: SiteConfig,
    pub mail: MailConfig,
    pub auth: AuthConfig,
}

/// 站点入口配置
///
/// 这两项只控制入口展示：关闭后首页不再出现相应链接，
/// 页面本身仍可直接访问（访问控制由后续的安全措施负责）。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SiteConfig {
    /// 是否展示 API 文档入口
    pub enable_docs: bool,
    /// 是否展示后台控制台入口
    pub enable_admin: bool,
}

/// 服务器配置
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServerConfig {
    /// 监听地址
    pub host: String,
    /// 监听端口
    pub port: u16,
    /// 是否启用CORS
    ///
    /// 该值由 `cors_allowed_origins` 推导：白名单非空即启用。
    /// 保留字段是为了兼容既有配置文件与环境变量键名。
    pub enable_cors: bool,
    /// 允许跨域访问的来源，逗号分隔的绝对地址；留空表示禁用 CORS
    #[serde(default)]
    pub cors_allowed_origins: String,
    /// 请求处理超时时间
    pub request_timeout: Duration,
}

/// 存储配置
///
/// 后端类型由 `backend` 决定，业务代码只依赖抽象接口，
/// 具体实现与参数见各后端自己的配置段。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StorageConfig {
    /// 存储后端类型 (local, s3)
    pub backend: String,
    /// 本地文件系统后端配置
    #[serde(default)]
    pub local: LocalStorageConfig,
    /// S3 兼容对象存储后端配置
    #[serde(default)]
    pub s3: S3StorageConfig,
    /// 最大文件大小
    pub max_file_size: ByteSize,
}

/// 本地文件系统存储后端配置
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LocalStorageConfig {
    /// 存储根目录
    pub upload_dir: String,
}

impl Default for LocalStorageConfig {
    fn default() -> Self {
        Self {
            upload_dir: ".hopers/uploads".to_string(),
        }
    }
}

/// 凭据占位符
///
/// 配置的 `Debug` 输出会进日志文件，密钥类字段一律替换成这个占位符，
/// 保证日志里看不到明文凭据。
const REDACTED: &str = "***";

/// 把秘密字段替换成掩码
///
/// 空值保持空：空表示"没配"，与"配了但被掩码"是两种状态，
/// 排查时需要区分开。
fn redact(value: &str) -> String {
    if value.is_empty() {
        String::new()
    } else {
        REDACTED.to_string()
    }
}

/// S3 兼容对象存储后端配置
///
/// 兼容阿里云 OSS、MinIO、AWS S3 等服务：
/// 通过 endpoint 与寻址风格适配不同的 addressing 规则。
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct S3StorageConfig {
    /// 服务地址，留空则使用 AWS 默认地址
    #[serde(default)]
    pub endpoint: String,
    /// 区域
    #[serde(default)]
    pub region: String,
    /// 桶名
    #[serde(default)]
    pub bucket: String,
    /// 对象键前缀，多个部署共用桶时用于隔离
    #[serde(default)]
    pub prefix: String,
    /// 是否使用路径风格寻址（MinIO 与自建服务需要开启）
    #[serde(default)]
    pub force_path_style: bool,
    /// 访问密钥 ID
    #[serde(default)]
    pub access_key_id: String,
    /// 访问密钥
    #[serde(default)]
    pub secret_access_key: String,
}

impl std::fmt::Debug for S3StorageConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3StorageConfig")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("prefix", &self.prefix)
            .field("force_path_style", &self.force_path_style)
            .field("access_key_id", &redact(&self.access_key_id))
            .field("secret_access_key", &redact(&self.secret_access_key))
            .finish()
    }
}

/// 数据库配置
#[derive(Clone, Deserialize, Serialize)]
pub struct DatabaseConfig {
    /// 数据库类型 (sqlite, postgres, mysql)
    pub database_type: String,
    /// 数据库连接字符串
    pub connection_string: String,
    /// 最大连接数
    pub max_connections: u32,
    /// 最小连接数
    pub min_connections: u32,
    /// 连接超时时间
    pub connect_timeout: Duration,
    /// 空闲连接超时时间
    pub idle_timeout: Duration,
    /// 连接最大生存时间
    pub max_lifetime: Duration,
}

impl std::fmt::Debug for DatabaseConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DatabaseConfig")
            .field("database_type", &self.database_type)
            .field(
                "connection_string",
                &redact_connection_string(&self.connection_string),
            )
            .field("max_connections", &self.max_connections)
            .field("min_connections", &self.min_connections)
            .field("connect_timeout", &self.connect_timeout)
            .field("idle_timeout", &self.idle_timeout)
            .field("max_lifetime", &self.max_lifetime)
            .finish()
    }
}

/// 抹掉连接串里的口令
///
/// postgres/mysql 的连接串把口令放在 `用户:口令@主机` 位置，
/// 直接打印会泄露数据库账号密码。只替换口令部分，保留主机与库名，
/// 排查连接问题时仍看得出连的是哪台机器。
fn redact_connection_string(connection_string: &str) -> String {
    let Some(scheme_end) = connection_string.find("://") else {
        return connection_string.to_string();
    };
    let rest = &connection_string[scheme_end + 3..];
    let Some(at) = rest.find('@') else {
        return connection_string.to_string();
    };
    let userinfo = &rest[..at];
    let Some(colon) = userinfo.find(':') else {
        return connection_string.to_string();
    };

    format!(
        "{}://{}:{}@{}",
        &connection_string[..scheme_end],
        &userinfo[..colon],
        REDACTED,
        &rest[at + 1..]
    )
}

/// 日志配置
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoggingConfig {
    /// 日志级别
    pub level: String,
    /// 是否启用颜色
    pub enable_color: bool,
    /// 日志目录路径
    pub log_dir: String,
    /// 日志文件大小限制
    pub max_log_size: ByteSize,
}

/// 缓存配置
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CacheConfig {
    /// 静态文件缓存时间
    pub max_age: Duration,
    /// 转换结果缓存目录
    pub cache_dir: String,
    /// 启用转换结果缓存
    pub enable_transform_cache: bool,
    /// 缓存最大项目数量
    pub max_cache_entries: u64,
    /// 缓存最大总大小
    pub max_cache_size: ByteSize,
    /// 缓存项最大生存时间
    pub max_cache_age: Duration,
    /// 自动清理间隔
    pub auto_cleanup_interval: Duration,
    /// 热度评分衰减因子
    pub heat_decay_factor: f64,
    /// 最小热度评分阈值
    pub min_heat_score: f64,
    /// 空间使用阈值百分比（0.0-1.0），超过此阈值才触发基于热度的清理
    pub space_threshold_percent: f64,
}

/// 邮件发送配置
///
/// 只用于「忘记密码」的下发通道。凭据不放默认值：
/// 真实账号与授权码写在 `.env` 或环境变量里注入。
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct MailConfig {
    /// SMTP 服务器地址，留空表示不启用邮件能力
    #[serde(default)]
    pub smtp_host: String,
    /// SMTP 端口
    #[serde(default)]
    pub smtp_port: u16,
    /// 是否使用隐式 TLS（465 端口为真，587 端口为假）
    #[serde(default)]
    pub use_ssl: bool,
    /// SMTP 登录账号
    #[serde(default)]
    pub username: String,
    /// SMTP 授权码或密码
    #[serde(default)]
    pub password: String,
    /// 发件人地址
    #[serde(default)]
    pub from_address: String,
    /// 发件人显示名
    #[serde(default)]
    pub from_name: String,
    /// 密码重置链接有效期（分钟）
    #[serde(default = "default_reset_token_ttl_minutes")]
    pub reset_token_ttl_minutes: i64,
}

impl std::fmt::Debug for MailConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailConfig")
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("use_ssl", &self.use_ssl)
            .field("username", &self.username)
            .field("password", &redact(&self.password))
            .field("from_address", &self.from_address)
            .field("from_name", &self.from_name)
            .field("reset_token_ttl_minutes", &self.reset_token_ttl_minutes)
            .finish()
    }
}

/// 密码重置令牌默认有效期（分钟）
fn default_reset_token_ttl_minutes() -> i64 {
    30
}

impl MailConfig {
    /// 邮件能力是否可用
    ///
    /// 四个关键项缺一不可：主机、账号、授权码、发件地址。
    /// 任一缺失都视为未配置，调用方据此明确报错而不是静默跳过。
    pub fn is_configured(&self) -> bool {
        !self.smtp_host.is_empty()
            && !self.username.is_empty()
            && !self.password.is_empty()
            && !self.from_address.is_empty()
    }
}

/// 鉴权配置
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuthConfig {
    /// 初始管理员登录名
    pub admin_username: String,
    /// 初始管理员邮箱，找回密码的发信目标
    pub admin_email: String,
    /// 会话有效期（小时）
    pub session_ttl_hours: i64,
    /// 密码最小长度
    pub password_min_length: usize,
    /// 密码最大长度
    pub password_max_length: usize,
    /// 登录失败达到多少次后锁定账号
    pub max_failed_attempts: i32,
    /// 账号锁定时长（分钟）
    pub lock_minutes: i64,
    /// 验证码发送频率限制：同一账号在窗口内的最大次数
    pub captcha_rate_limit: usize,
    /// 验证码发送频率限制窗口（秒）
    pub captcha_rate_window_seconds: u64,
    /// 登录尝试频率限制：同一 IP 在窗口内的最大次数
    pub login_rate_limit: usize,
    /// 登录尝试频率限制窗口（秒）
    pub login_rate_window_seconds: u64,
    /// 外部访问地址，用于拼装密码重置链接
    ///
    /// 必须是带 http:// 或 https:// 的绝对地址。留空时找回密码会发信失败：
    /// 相对路径在邮件里既打不开也点不了。不采信请求 Host 头——它可伪造，
    /// 链接指向攻击者域名会泄露令牌。
    #[serde(default)]
    pub public_base_url: String,
    /// 可信代理地址列表，逗号分隔
    ///
    /// 直连地址落在列表内才采信 `X-Forwarded-For`：
    /// 否则任何客户端都能伪造这个头绕过限频。留空表示不信任任何代理。
    #[serde(default = "default_trusted_proxies")]
    pub trusted_proxies: String,
}

/// 可信代理默认地址列表
///
/// 默认信任回环与私有网段：私有网段是内部代理（负载均衡、网关）的常见位置，
/// 回环是本机 nginx。公网地址不在其中，直连公网客户端的转发头一律不采信。
fn default_trusted_proxies() -> String {
    crate::auth::client_ip::DEFAULT_TRUSTED_SPEC.to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 3000,
                enable_cors: false,
                cors_allowed_origins: String::new(),
                request_timeout: Duration::seconds(60),
            },
            storage: StorageConfig {
                backend: "local".to_string(),
                local: LocalStorageConfig {
                    upload_dir: ".hopers/uploads".to_string(),
                },
                s3: S3StorageConfig::default(),
                max_file_size: ByteSize::mb(10), // 10MB
            },
            database: DatabaseConfig {
                database_type: "sqlite".to_string(),
                connection_string: "sqlite:./.hopers/data/images.db".to_string(),
                max_connections: 20,
                min_connections: 4,
                connect_timeout: Duration::seconds(30),
                idle_timeout: Duration::minutes(5),
                max_lifetime: Duration::minutes(30),
            },
            logging: LoggingConfig {
                level: "info".to_string(),
                enable_color: true,
                // 默认写入数据目录下的 logs 子目录：控制台之外还落一份文件，
                // 容器部署时该目录已被挂载到宿主机，排查问题不用进容器
                log_dir: ".hopers/logs".to_string(),
                max_log_size: ByteSize::mb(10), // 10MB
            },
            cache: CacheConfig {
                max_age: Duration::days(365), // 1年
                cache_dir: ".hopers/cache".to_string(),
                enable_transform_cache: true,
                max_cache_entries: 1000,
                max_cache_size: ByteSize::mb(100),         // 100MB
                max_cache_age: Duration::days(30),         // 30天
                auto_cleanup_interval: Duration::hours(1), // 1小时
                heat_decay_factor: 0.9,
                min_heat_score: 0.1,
                space_threshold_percent: 0.8, // 80%使用率时才触发热度清理
            },
            site: SiteConfig {
                enable_docs: true,
                enable_admin: true,
            },
            mail: MailConfig {
                smtp_host: String::new(),
                smtp_port: 465,
                use_ssl: true,
                username: String::new(),
                password: String::new(),
                from_address: String::new(),
                from_name: "HOPERS 图床".to_string(),
                reset_token_ttl_minutes: default_reset_token_ttl_minutes(),
            },
            auth: AuthConfig {
                admin_username: "admin".to_string(),
                admin_email: String::new(),
                session_ttl_hours: 12,
                password_min_length: 10,
                password_max_length: 128,
                max_failed_attempts: 5,
                lock_minutes: 15,
                captcha_rate_limit: 5,
                captcha_rate_window_seconds: 60,
                login_rate_limit: 10,
                login_rate_window_seconds: 60,
                public_base_url: String::new(),
                trusted_proxies: default_trusted_proxies(),
            },
        }
    }
}

impl AppConfig {
    /// 从配置文件加载配置
    ///
    /// 配置来源按优先级从低到高叠加：配置文件 → `.env` 文件 → 进程环境变量。
    /// 后加的来源覆盖先前的同名项，因此进程环境变量优先级最高。
    pub fn load_from_file(config_path: &str) -> Result<Self, AppError> {
        let settings = build_settings(config_path, DOTENV_FILE, env_source())?;

        settings
            .try_deserialize()
            .map(Self::normalized)
            .map_err(|e| AppError::Internal(format!("配置解析失败: {}", e)))
    }

    /// 按字段语义修正派生值
    ///
    /// CORS 的启用状态由来源白名单推导，避免配置文件里 `enable_cors = true`
    /// 但白名单为空时退回“允许任意来源”的不安全行为。
    fn normalized(mut self) -> Self {
        let has_origins = !self.server.cors_allowed_origins.trim().is_empty();
        self.server.enable_cors = has_origins;
        self
    }

    /// 创建默认配置文件
    pub fn create_default_config_file(config_path: &str) -> Result<(), AppError> {
        // 使用内置的默认配置模板创建配置文件
        let default_config_content = r#"# HOPERS 图床服务配置文件
# 这是自动生成的默认配置文件，请根据实际需求修改
# 修改后请重新启动服务使配置生效
#
# 配置来源按优先级:进程环境变量 > .env 文件 > 本文件。
# 同一项在三处都有时取优先级最高的;.env 里没有的项用本文件的值。
# 敏感值(对象存储密钥、数据库连接串)不要写进本文件,放到 .env 或环境变量里。

# 配置单位说明:
# 字节大小: 支持 B, KB, MB, GB, TB (如: "10MB", "1GB")
# 时间长度: 支持 s, m, h, d, w, y (如: "30s", "1h", "7d")
# 大小写不敏感，支持小数，可省略单位

# ========================================
# 服务器配置
# ========================================

[server]
# 服务器监听地址
host = "0.0.0.0"
# 服务器监听端口
port = 3000
# 是否启用CORS跨域。该值由 cors_allowed_origins 推导，后台保存时自动维护
enable_cors = false
# 允许跨域访问的来源，逗号分隔的绝对地址；留空表示禁用CORS。
# 不允许通配符：凭据走 HttpOnly Cookie，通配符来源会放大令牌泄露面。
cors_allowed_origins = ""
# 请求处理超时时间
request_timeout = "1m"

# ========================================
# 存储配置
# ========================================

[storage]
# 存储后端: local（本地文件系统）, s3（S3 兼容对象存储：阿里云 OSS / MinIO / AWS S3）
backend = "local"
# 最大文件大小
max_file_size = "10MB"

# 本地文件系统后端（backend = "local" 时生效）
[storage.local]
# 存储根目录
upload_dir = ".hopers/uploads"

# S3 兼容对象存储后端（backend = "s3" 时生效）
[storage.s3]
# 服务地址，留空则使用 AWS 默认地址
endpoint = ""
# 区域
region = ""
# 桶名
bucket = ""
# 对象键前缀，多个部署共用桶时用于隔离
prefix = ""
# 是否使用路径风格寻址（MinIO 与自建服务需要开启）
force_path_style = false
# 访问密钥 ID（不设默认值，缺失即启动失败；真实值放在 .env 或环境变量里注入）
access_key_id = ""
# 访问密钥（不设默认值，缺失即启动失败；真实值放在 .env 或环境变量里注入）
secret_access_key = ""

# ========================================
# 日志配置  
# ========================================

[logging]
# 日志级别: trace, debug, info, warn, error
level = "info"
# 是否启用日志颜色
enable_color = true
# 日志目录路径。相对路径按程序工作目录解析,容器内即 /app 下同名目录。
# 留空表示只输出到控制台,不落文件。
log_dir = ".hopers/logs"
# 日志文件大小限制（0表示仅按天轮转）
max_log_size = "10MB"

# ========================================
# 缓存配置
# ========================================

[cache]
# 静态文件缓存时间
max_age = "1y"
# 转换结果缓存目录
cache_dir = ".hopers/cache"
# 启用转换结果缓存
enable_transform_cache = true
# 缓存最大项目数量
max_cache_entries = 10000
# 缓存最大总大小
max_cache_size = "100MB"
# 缓存项最大生存时间
max_cache_age = "30d"
# 自动清理间隔
auto_cleanup_interval = "1h"
# 热度评分衰减因子（0.0-1.0）
heat_decay_factor = 0.98
# 最小热度评分阈值
min_heat_score = 0.1
# 空间使用阈值百分比（0.0-1.0），超过此阈值才触发基于热度的清理
space_threshold_percent = 0.8

# ========================================
# 数据库配置
# ========================================

[database]
# 数据库类型: sqlite, postgres, mysql
database_type = "sqlite"
# 数据库连接字符串
connection_string = "sqlite:./.hopers/data/images.db"
# 最大连接数
max_connections = 20
# 最小连接数
min_connections = 4
# 连接超时时间
connect_timeout = "30s"
# 空闲连接超时时间
idle_timeout = "5m"
# 连接最大生存时间
max_lifetime = "30m"

# 数据库连接字符串示例：
# SQLite: "sqlite:./.hopers/data/images.db"
# PostgreSQL: "postgres://username:password@localhost:5432/images"
# MySQL: "mysql://username:password@localhost:3306/images"

# ========================================
# 站点入口配置
# ========================================

[site]
# 是否展示 API 文档入口（关闭后首页不再显示「API 文档」链接，页面仍可直接访问）
enable_docs = true
# 是否展示后台控制台入口（关闭后首页不再显示「进入控制台」链接，页面仍可直接访问）
enable_admin = true

# ========================================
# 邮件配置（用于找回密码下发重置链接）
# ========================================
# 凭据类项（username / password / from_address）不写默认值：
# 真实值放在 .env 或环境变量里注入，缺失即不启用邮件能力。

[mail]
# SMTP 服务器地址，留空表示不启用邮件能力
smtp_host = ""
# SMTP 端口：465 为隐式 TLS，587 为 STARTTLS
smtp_port = 465
# 是否使用隐式 TLS（465 端口填 true，587 端口填 false）
use_ssl = true
# SMTP 登录账号
username = ""
# SMTP 授权码或密码
password = ""
# 发件人地址
from_address = ""
# 发件人显示名
from_name = "HOPERS 图床"
# 密码重置链接有效期（分钟）
reset_token_ttl_minutes = 30

# ========================================
# 鉴权配置
# ========================================

[auth]
# 初始管理员登录名（首次启动自动创建该账号）
admin_username = "admin"
# 初始管理员邮箱，找回密码的发信目标；留空表示不启用找回密码
admin_email = ""
# 会话有效期（小时）
session_ttl_hours = 12
# 密码最小长度
password_min_length = 10
# 密码最大长度
password_max_length = 128
# 登录连续失败达到多少次后锁定账号
max_failed_attempts = 5
# 账号锁定时长（分钟）
lock_minutes = 15
# 验证码发送限频：同一账号在窗口内的最大次数
captcha_rate_limit = 5
# 验证码发送限频窗口（秒）
captcha_rate_window_seconds = 60
# 登录尝试限频：同一 IP 在窗口内的最大次数
login_rate_limit = 10
# 登录尝试限频窗口（秒）
login_rate_window_seconds = 60
# 外部访问地址，用于拼装密码重置链接。必须带 http:// 或 https://。
# 留空时找回密码不会发信：相对路径在邮件里打不开也点不了；
# 不采信请求 Host 头，因为它可以被伪造，会让重置令牌泄露给攻击者域名。
public_base_url = ""
# 可信代理地址列表，逗号分隔，支持单个地址与 CIDR 网段
# 直连地址落在列表内才采信 X-Forwarded-For；留空表示不信任任何代理
trusted_proxies = "127.0.0.1,::1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16"
"#;

        std::fs::write(config_path, default_config_content)
            .map_err(|e| AppError::Internal(format!("创建默认配置文件失败: {}", e)))?;

        Ok(())
    }

    /// 从环境变量加载配置
    ///
    /// 容器内没有配置文件时走这条路径，`.env` 文件同样参与叠加，
    /// 优先级低于进程环境变量。
    pub fn load_from_env_only() -> Result<Self, AppError> {
        let settings = build_settings("", DOTENV_FILE, env_source())
            .map_err(|e| AppError::Internal(format!("环境变量配置加载失败: {}", e)))?;

        // 尝试从环境变量解析，如果失败则使用默认配置
        settings
            .try_deserialize()
            .or_else(|_| {
                // 如果环境变量不完整，使用默认配置并用环境变量覆盖
                let default_config = Self::default();

                // 手动覆盖环境变量中存在的配置项
                match config::Config::try_from(&default_config) {
                    Ok(default_settings) => config::Config::builder()
                        .add_source(default_settings)
                        .add_source(env_source())
                        .build()
                        .and_then(|c| c.try_deserialize::<Self>())
                        .or(Ok::<Self, config::ConfigError>(default_config)),
                    Err(e) => {
                        eprintln!("使用默认配置（环境变量覆盖失败）: {}", e);
                        Ok::<Self, config::ConfigError>(default_config)
                    }
                }
            })
            .map(Self::normalized)
            .map_err(|e| AppError::Internal(format!("配置解析失败: {}", e)))
    }

    /// 初始化全局配置
    pub fn init(config_path: Option<&str>) -> Result<(), AppError> {
        let config = if let Some(config_file) = config_path {
            // 明确指定了配置文件路径，尝试加载
            record_config_path(config_file);
            Self::load_from_file(config_file)?
        } else {
            // 未指定配置文件，尝试默认路径，失败则使用环境变量
            match Self::load_from_file("config") {
                Ok(config) => {
                    record_config_path("config");
                    config
                }
                Err(_) => {
                    // 检查是否在容器环境中（通过检查常见的容器环境变量或/.dockerenv文件）
                    let is_container = std::env::var("HOPERS_SERVER_HOST").is_ok()
                        || std::env::var("CONTAINER").is_ok()
                        || std::env::var("KUBERNETES_SERVICE_HOST").is_ok()
                        || std::path::Path::new("/.dockerenv").exists()
                        || (std::path::Path::new("/proc/1/cgroup").exists()
                            && std::fs::read_to_string("/proc/1/cgroup")
                                .is_ok_and(|content| content.contains("docker")));

                    if is_container {
                        // 容器环境：以环境变量为主，同时自动生成一份配置文件。
                        // 配置文件是「系统设置-站点入口」开关的写入目标，
                        // 没有它就只能改环境变量，功能上等于被禁用。
                        eprintln!("🐳 检测到容器环境，使用环境变量配置启动");
                        Self::init_in_container()?
                    } else {
                        // 非容器环境，创建默认配置文件后退出
                        let config_file_path = "config.toml";

                        eprintln!("⚠️  未找到配置文件: {}", config_file_path);
                        eprintln!("📝 正在创建默认配置文件...");

                        Self::create_default_config_file(config_file_path).map_err(|e| {
                            AppError::Internal(format!("创建默认配置文件失败: {}", e))
                        })?;

                        eprintln!("✅ 已创建默认配置文件: {}", config_file_path);
                        eprintln!("📋 配置文件包含所有必需设置和详细说明");
                        eprintln!("🔧 请根据实际需求修改配置文件，然后重新启动服务");
                        eprintln!("💡 主要配置项:");
                        eprintln!("   - [server] 服务器端口和地址设置");
                        eprintln!("   - [database] 数据库类型和连接配置");
                        eprintln!("   - [storage] 文件存储目录和大小限制");
                        eprintln!("   - [cache] 缓存策略和清理设置");
                        eprintln!("   - [logging] 日志级别和输出设置");

                        return Err(AppError::Internal(
                            "已创建默认配置文件，请修改后重新启动".to_string(),
                        ));
                    }
                }
            }
        };

        CONFIG
            .set(config)
            .map_err(|_| AppError::Internal("配置已被初始化".to_string()))?;

        Ok(())
    }

    /// 容器环境下的配置初始化
    ///
    /// 容器里没有人维护配置文件，但「系统设置-站点入口」的开关需要一个可写回
    /// 的目标，否则该功能在容器里等于被禁用。这里生成一份默认配置，
    /// 加载时它作为最低优先级的来源（环境变量仍然优先）：
    /// 环境变量决定的值照旧生效，文件里独有的值（如站点开关）也能读出来，
    /// 开关改完能存住，下次启动也读得到。
    fn init_in_container() -> Result<Self, AppError> {
        let config_path = std::env::var(CONFIG_FILE_ENV)
            .ok()
            .filter(|p| !p.trim().is_empty())
            .unwrap_or_else(|| CONTAINER_CONFIG_PATH.to_string());

        // 配置文件所在目录可能还没建出来，先建目录再写文件
        if let Some(dir) = Path::new(&config_path).parent()
            && !dir.as_os_str().is_empty()
        {
            std::fs::create_dir_all(dir).map_err(|e| {
                AppError::Internal(format!("创建配置目录 {} 失败: {}", dir.display(), e))
            })?;
        }

        if !Path::new(&config_path).exists() {
            match Self::create_default_config_file(&config_path) {
                Ok(()) => eprintln!("✅ 已自动生成配置文件: {}", config_path),
                Err(e) => eprintln!("⚠️  自动生成配置文件失败（站点入口开关将不可写回）: {}", e),
            }
        }

        // 生成失败时降级为纯环境变量模式：功能可用，只是开关不能落盘
        if !Path::new(&config_path).exists() {
            return Self::load_from_env_only();
        }

        record_config_path(&config_path);

        // 配置文件读不出来时不阻断启动：容器里环境变量仍能配出可用的服务
        match Self::load_from_file(&config_path) {
            Ok(config) => Ok(config),
            Err(e) => {
                eprintln!("⚠️  读取配置文件失败，改用环境变量配置: {}", e);
                Self::load_from_env_only()
            }
        }
    }

    /// 获取全局配置
    pub fn get() -> &'static AppConfig {
        CONFIG
            .get()
            .expect("配置未初始化，请先调用 AppConfig::init()")
    }

    /// 获取服务器监听地址
    pub fn server_address(&self) -> String {
        format!("{}:{}", self.server.host, self.server.port)
    }

    /// 获取缓存控制头
    pub fn cache_control_header(&self) -> String {
        format!("public, max-age={}", self.cache.max_age.as_seconds())
    }
}

/// 环境变量配置源
///
/// 前缀 `HOPERS_`，嵌套项用双下划线分隔：
/// `HOPERS_SERVER__PORT=8080` 覆盖 `server.port`，
/// `HOPERS_SITE__ENABLE_DOCS=false` 覆盖 `site.enable_docs`。
fn env_source() -> config::Environment {
    config::Environment::with_prefix("HOPERS")
        .prefix_separator("_")
        .separator("__")
}

/// `.env` 文件名
///
/// 只在程序所在的工作目录下查找，与 `config.toml` 的查找方式一致。
const DOTENV_FILE: &str = ".env";

/// 按优先级叠加配置来源
///
/// 顺序为配置文件 → `.env` 文件 → 环境变量，后加的来源覆盖先前的同名项：
/// 同一个键三处都有时取环境变量，其次 `.env`，最后配置文件。
///
/// `config_path` 为空时跳过配置文件，用于容器内没有配置文件的情况。
fn build_settings(
    config_path: &str,
    dotenv_path: &str,
    env: config::Environment,
) -> Result<config::Config, AppError> {
    let mut builder = config::Config::builder();

    if !config_path.is_empty() {
        builder = builder.add_source(config::File::with_name(config_path));
    }

    // .env 文件不存在时跳过：它只承载敏感配置，不存在属于正常情况
    if let Some(source) = dotenv_source(dotenv_path)? {
        builder = builder.add_source(source);
    }

    builder
        .add_source(env)
        .build()
        .map_err(|e| AppError::Internal(format!("配置加载失败: {}", e)))
}

/// 把 `.env` 文件解析成配置源
///
/// 键名沿用与进程环境变量相同的约定（前缀 `HOPERS_`，嵌套项双下划线分隔），
/// 所以同一份 `.env` 既能被本进程读取，也能直接交给 docker-compose 的
/// `env_file` 或 `docker run --env-file`。
///
/// 这里用 `Environment::source` 传入键值表而不是写入进程环境：
/// 写入会覆盖同名环境变量，且让「哪个来源提供了这个值」无法分辨。
///
/// 文件不存在返回 `Ok(None)`（`.env` 只承载敏感配置，缺失属于正常情况）；
/// 解析失败返回错误，避免静默忽略写错的键名。
fn dotenv_source(path: &str) -> Result<Option<config::Environment>, AppError> {
    let mut values = config::Map::new();

    let iter = match dotenvy::from_path_iter(path) {
        Ok(iter) => iter,
        Err(dotenvy::Error::Io(err)) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(err) => {
            return Err(AppError::Internal(format!("读取 {} 失败: {}", path, err)));
        }
    };

    for entry in iter {
        match entry {
            Ok((key, value)) => {
                values.insert(key, value);
            }
            Err(err) => {
                return Err(AppError::Internal(format!("解析 {} 失败: {}", path, err)));
            }
        }
    }

    Ok(Some(
        config::Environment::with_prefix("HOPERS")
            .prefix_separator("_")
            .separator("__")
            // 空值视为未设置：模板里的凭据项默认留空，
            // 若空值也参与覆盖，复制模板到 .env 会把 config.toml 里的值清空
            .ignore_empty(true)
            .source(Some(values)),
    ))
}

/// 记录运行时使用的配置文件路径
///
/// 传入的路径不带扩展名时（`config`），按 TOML 约定补成 `config.toml`。
fn record_config_path(path: &str) {
    let given = Path::new(path);
    let resolved = if given.extension().is_some() {
        given.to_path_buf()
    } else {
        let mut with_toml = given.to_path_buf();
        with_toml.set_extension("toml");
        if with_toml.exists() || !given.exists() {
            with_toml
        } else {
            given.to_path_buf()
        }
    };

    let _ = CONFIG_PATH.set(resolved);
}

/// 运行时使用的配置文件路径
///
/// 以环境变量方式启动时没有配置文件，返回 `None`。
pub fn config_file_path() -> Option<&'static Path> {
    CONFIG_PATH.get().map(PathBuf::as_path)
}

/// 配置写锁
///
/// 站点开关与运行时配置共用同一把锁，避免两个 PATCH 并发时
/// 一个读到的旧内容覆盖另一个刚写入的值。
static CONFIG_WRITE_LOCK: Mutex<()> = Mutex::new(());

/// 被进程环境变量或 `.env` 覆盖的配置键
static OVERRIDDEN_KEYS: OnceLock<HashSet<String>> = OnceLock::new();

/// 可由后台修改并立即生效的配置值
#[derive(Debug, Clone)]
pub struct RuntimeConfigValues {
    /// CORS 允许来源，逗号分隔；留空表示禁用
    pub cors_allowed_origins: String,
    /// 单文件上传上限，形如 `10MB`
    pub max_file_size: String,
    /// 转换缓存最大条目数
    pub max_cache_entries: u64,
    /// 转换缓存最大容量，形如 `100MB`
    pub max_cache_size: String,
}

/// 单个配置段的待写键值
struct SectionUpdate<'a> {
    section: &'a str,
    values: Vec<(&'a str, String)>,
}

/// 返回由外部环境变量固定的配置键
///
/// 这些键写回 `config.toml` 也不会改变运行值，接口与页面都按覆盖态处理。
pub fn overridden_keys() -> &'static HashSet<String> {
    OVERRIDDEN_KEYS.get_or_init(|| {
        let mut keys = HashSet::new();

        for (name, value) in std::env::vars() {
            if value.trim().is_empty() {
                continue;
            }
            if let Some(key) = map_env_key(&name) {
                keys.insert(key);
            }
        }

        if let Ok(entries) = dotenvy::from_path_iter(DOTENV_FILE) {
            for entry in entries.flatten() {
                if entry.1.trim().is_empty() {
                    continue;
                }
                if let Some(key) = map_env_key(&entry.0) {
                    keys.insert(key);
                }
            }
        }

        keys
    })
}

/// 把 `HOPERS_SERVER__HOST` 映射成 `server.host`
fn map_env_key(name: &str) -> Option<String> {
    let rest = name.strip_prefix("HOPERS_")?;
    if !rest.contains("__") {
        return None;
    }
    Some(rest.replace("__", ".").to_lowercase())
}

/// 把站点开关回写到配置文件
///
/// 只改写 `[site]` 段内的两个布尔项，文件其余内容（含注释）原样保留。
pub fn write_site_flags(enable_docs: bool, enable_admin: bool) -> Result<(), AppError> {
    let path = config_file_path().ok_or_else(|| {
        AppError::with_detail(
            ErrorCode::ConfigNotWritable,
            "当前没有可写的配置文件，无法保存站点入口开关",
        )
    })?;

    let _guard = CONFIG_WRITE_LOCK
        .lock()
        .map_err(|_| AppError::with_detail(ErrorCode::ConfigWriteFailed, "配置写锁被污染"))?;
    let content = std::fs::read_to_string(path)?;
    let updates = [SectionUpdate {
        section: "site",
        values: vec![
            ("enable_docs", enable_docs.to_string()),
            ("enable_admin", enable_admin.to_string()),
        ],
    }];
    let updated = update_config_sections(&content, &updates);
    write_config_atomic(path, &updated)
}

/// 回写可由后台修改的运行时配置
///
/// `enable_cors` 由白名单推导，不单独接受输入，避免页面与运行值出现两种真相。
pub fn write_runtime_config(values: &RuntimeConfigValues) -> Result<(), AppError> {
    let path = config_file_path()
        .ok_or_else(|| AppError::with_detail(ErrorCode::ConfigNotWritable, "运行时没有配置文件"))?;

    let _guard = CONFIG_WRITE_LOCK
        .lock()
        .map_err(|_| AppError::with_detail(ErrorCode::ConfigWriteFailed, "配置写锁被污染"))?;
    let content = std::fs::read_to_string(path)?;
    let enable_cors = !values.cors_allowed_origins.trim().is_empty();
    let updates = [
        SectionUpdate {
            section: "server",
            values: vec![
                ("enable_cors", enable_cors.to_string()),
                (
                    "cors_allowed_origins",
                    format_toml_string(&values.cors_allowed_origins),
                ),
            ],
        },
        SectionUpdate {
            section: "storage",
            values: vec![("max_file_size", format_toml_string(&values.max_file_size))],
        },
        SectionUpdate {
            section: "cache",
            values: vec![
                ("max_cache_entries", values.max_cache_entries.to_string()),
                ("max_cache_size", format_toml_string(&values.max_cache_size)),
            ],
        },
    ];
    let updated = update_config_sections(&content, &updates);
    write_config_atomic(path, &updated)
}

/// 原子替换配置文件
///
/// 先写临时文件再 rename，避免进程中断留下半截配置；写锁保证并发写互不覆盖。
fn write_config_atomic(path: &Path, content: &str) -> Result<(), AppError> {
    let temp = path.with_extension("toml.tmp");
    if let Err(err) = std::fs::write(&temp, content) {
        let _ = std::fs::remove_file(&temp);
        return Err(AppError::with_detail(
            ErrorCode::ConfigWriteFailed,
            format!("写入临时配置失败: {err}"),
        ));
    }
    if let Err(err) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(AppError::with_detail(
            ErrorCode::ConfigWriteFailed,
            format!("替换配置文件失败: {err}"),
        ));
    }
    Ok(())
}

/// 按段更新配置文本
///
/// 已存在的键就地替换并保留行尾注释，缺失的键补在段尾，缺失的段追加到文件末尾。
fn update_config_sections(content: &str, updates: &[SectionUpdate<'_>]) -> String {
    let mut pending: HashMap<String, Vec<(&str, String)>> = HashMap::new();
    for update in updates {
        pending.insert(update.section.to_string(), update.values.clone());
    }

    let mut result: Vec<String> = Vec::new();
    let mut current_section: Option<String> = None;
    let mut seen_sections = HashSet::new();
    let mut seen_keys: HashMap<String, HashSet<String>> = HashMap::new();

    for line in content.split_inclusive('\n') {
        let trimmed = line.trim();
        let is_section = trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2;
        let mut owned = line.to_string();

        if is_section {
            if let Some(section) = current_section.take() {
                append_missing_keys(&mut result, &section, &mut pending, &seen_keys);
            }
            let name = trimmed[1..trimmed.len() - 1].trim().to_string();
            current_section = Some(name.clone());
            seen_sections.insert(name);
        } else if let Some(section) = &current_section
            && let Some((key, eq)) = config_key_position(line)
        {
            seen_keys
                .entry(section.clone())
                .or_default()
                .insert(key.clone());

            if let Some(values) = pending.get_mut(section.as_str())
                && let Some((_, value)) = values.iter().find(|(name, _)| *name == key)
            {
                let rest = &line[eq + 1..];
                let (_, comment) = split_toml_comment(rest);
                let newline = if !comment.is_empty() || !rest.ends_with('\n') {
                    ""
                } else {
                    "\n"
                };
                let indent = &line[..line.len() - line.trim_start().len()];
                owned = format!("{indent}{key} = {value}{comment}{newline}");
            }
        }

        result.push(owned);
    }

    if let Some(section) = current_section {
        append_missing_keys(&mut result, &section, &mut pending, &seen_keys);
    }

    for (section, values) in pending {
        if values.is_empty() || seen_sections.contains(&section) {
            continue;
        }
        if let Some(last) = result.last_mut()
            && !last.ends_with('\n')
        {
            last.push('\n');
        }
        result.push(format!("\n[{section}]\n"));
        for (key, value) in values {
            result.push(format!("{key} = {value}\n"));
        }
    }

    result.concat()
}

/// 把当前段内缺失的键补到段尾
fn append_missing_keys(
    result: &mut Vec<String>,
    section: &str,
    pending: &mut HashMap<String, Vec<(&str, String)>>,
    seen_keys: &HashMap<String, HashSet<String>>,
) {
    let Some(values) = pending.get_mut(section) else {
        return;
    };
    let missing: Vec<(String, String)> = values
        .iter()
        .filter(|(key, _)| {
            !seen_keys
                .get(section)
                .is_some_and(|keys| keys.contains(*key))
        })
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect();

    if missing.is_empty() {
        return;
    }
    if let Some(last) = result.last_mut()
        && !last.ends_with('\n')
    {
        last.push('\n');
    }
    for (key, value) in missing {
        result.push(format!("{key} = {value}\n"));
    }
    values.retain(|(key, _)| {
        seen_keys
            .get(section)
            .is_some_and(|keys| keys.contains(*key))
    });
}

/// 解析配置行中的键名与等号位置
fn config_key_position(line: &str) -> Option<(String, usize)> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
        return None;
    }
    let offset = line.len() - trimmed.len();
    let eq = trimmed.find('=')? + offset;
    let key = line[..eq].trim();
    if key.is_empty() {
        return None;
    }
    Some((key.to_string(), eq))
}

/// 拆出 TOML 行尾注释
///
/// 引号内的 `#` 不是注释；只在 `#` 前是空白时才切分。
fn split_toml_comment(text: &str) -> (&str, &str) {
    let mut in_quote = false;
    let mut escaped = false;

    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quote && character == '\\' {
            escaped = true;
            continue;
        }
        if character == '"' {
            in_quote = !in_quote;
            continue;
        }
        if character == '#'
            && !in_quote
            && text[..index]
                .chars()
                .last()
                .is_some_and(char::is_whitespace)
        {
            let mut start = index;
            while start > 0
                && text[..start]
                    .chars()
                    .last()
                    .is_some_and(char::is_whitespace)
            {
                start -= 1;
            }
            return (text[..start].trim_end(), &text[start..]);
        }
    }

    (text.trim_end(), "")
}

/// 字符串值写入 TOML 时加引号并转义
fn format_toml_string(value: &str) -> String {
    format!("{value:?}")
}

/// 站点段写回的薄封装，供同模块测试复用
#[cfg(test)]
fn update_site_section(content: &str, enable_docs: bool, enable_admin: bool) -> String {
    let updates = [SectionUpdate {
        section: "site",
        values: vec![
            ("enable_docs", enable_docs.to_string()),
            ("enable_admin", enable_admin.to_string()),
        ],
    }];
    update_config_sections(content, &updates)
}

/// 解析配置行的键名与缩进，供同模块测试复用
#[cfg(test)]
fn parse_config_key(line: &str) -> Option<(String, String)> {
    let (key, eq) = config_key_position(line)?;
    let indent = &line[..line.len() - line.trim_start().len()];
    let _ = eq;
    Some((key, indent.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"# 服务配置
[server]
host = "0.0.0.0"
port = 3000

# 缓存配置
[cache]
enable_transform_cache = true
"#;

    /// 为每个用例准备独立的临时目录
    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hopers-config-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        dir
    }

    /// 写一个配置文件，返回去掉扩展名的路径前缀（config crate 按此约定查找）
    fn write_config(dir: &std::path::Path, content: &str) -> String {
        let path = dir.join("config.toml");
        std::fs::write(&path, content).expect("写入配置文件失败");
        path.to_string_lossy().into_owned()
    }

    /// 写一个 `.env` 文件，返回其路径
    fn write_dotenv(dir: &std::path::Path, content: &str) -> String {
        let path = dir.join(".env");
        std::fs::write(&path, content).expect("写入 .env 失败");
        path.to_string_lossy().into_owned()
    }

    /// 构造一个不带任何环境变量的来源，避免受运行测试的进程环境影响
    fn empty_env_source() -> config::Environment {
        config::Environment::with_prefix("HOPERS")
            .prefix_separator("_")
            .separator("__")
            .source(Some(config::Map::new()))
    }

    /// 按段取出配置值
    ///
    /// `AppConfig` 的每个字段都是必填，测试片段凑不齐整份配置，
    /// 因此只反序列化关心的那一段。
    fn section<T: serde::de::DeserializeOwned>(settings: &config::Config, path: &str) -> T {
        settings
            .get(path)
            .unwrap_or_else(|e| panic!("读取 {} 段失败: {}", path, e))
    }

    /// 只含断言所需字段的服务器段
    #[derive(Debug, serde::Deserialize)]
    struct ServerProbe {
        #[serde(default)]
        host: String,
        port: u16,
        #[serde(default)]
        enable_cors: Option<bool>,
        #[serde(default)]
        request_timeout: Option<Duration>,
    }

    /// 只含断言所需字段的 S3 段
    #[derive(Debug, serde::Deserialize)]
    struct S3Probe {
        #[serde(default)]
        access_key_id: String,
        #[serde(default)]
        secret_access_key: String,
    }

    /// 只含断言所需字段的存储段
    #[derive(Debug, serde::Deserialize)]
    struct StorageProbe {
        max_file_size: ByteSize,
    }

    /// 只含断言所需字段的站点段
    #[derive(Debug, serde::Deserialize)]
    struct SiteProbe {
        enable_docs: bool,
    }

    /// 只含断言所需字段的缓存段
    #[derive(Debug, serde::Deserialize)]
    struct CacheProbe {
        max_age: Duration,
        heat_decay_factor: f64,
    }

    /// `.env` 中的键覆盖配置文件里的同名项
    #[test]
    fn dotenv_overrides_config_file() {
        let dir = temp_dir("dotenv-overrides");
        let config_path = write_config(
            &dir,
            r#"
[server]
port = 3000

[storage.s3]
access_key_id = "from-config"
"#,
        );
        let dotenv_path = write_dotenv(
            &dir,
            "HOPERS_SERVER__PORT=8080\nHOPERS_STORAGE__S3__ACCESS_KEY_ID=from-dotenv\n",
        );

        let settings =
            build_settings(&config_path, &dotenv_path, empty_env_source()).expect("配置加载失败");

        let server: ServerProbe = section(&settings, "server");
        let s3: S3Probe = section(&settings, "storage.s3");
        assert_eq!(server.port, 8080);
        assert_eq!(s3.access_key_id, "from-dotenv");
    }

    /// 监听地址可由 `.env` 切换：对外暴露用 0.0.0.0，只允许本机访问用 127.0.0.1
    #[test]
    fn dotenv_switches_server_host() {
        let dir = temp_dir("dotenv-host");
        let config_path = write_config(
            &dir,
            r#"
[server]
host = "0.0.0.0"
port = 3000
"#,
        );

        // 默认沿用配置文件里的监听地址
        let dotenv_path = write_dotenv(&dir, "HOPERS_SERVER__PORT=8080\n");
        let settings =
            build_settings(&config_path, &dotenv_path, empty_env_source()).expect("配置加载失败");
        let server: ServerProbe = section(&settings, "server");
        assert_eq!(server.host, "0.0.0.0");

        // `.env` 指定时改用它
        let dotenv_path = write_dotenv(
            &dir,
            "HOPERS_SERVER__HOST=127.0.0.1\nHOPERS_SERVER__PORT=8080\n",
        );
        let settings =
            build_settings(&config_path, &dotenv_path, empty_env_source()).expect("配置加载失败");
        let server: ServerProbe = section(&settings, "server");
        assert_eq!(server.host, "127.0.0.1");
    }

    /// `.env` 里没有的键沿用配置文件里的值
    #[test]
    fn falls_back_to_config_file_for_keys_absent_in_dotenv() {
        let dir = temp_dir("dotenv-fallback");
        let config_path = write_config(
            &dir,
            r#"
[server]
port = 3000

[storage.s3]
access_key_id = "from-config"
secret_access_key = "secret-from-config"
"#,
        );
        let dotenv_path = write_dotenv(&dir, "HOPERS_STORAGE__S3__ACCESS_KEY_ID=from-dotenv\n");

        let settings =
            build_settings(&config_path, &dotenv_path, empty_env_source()).expect("配置加载失败");

        let server: ServerProbe = section(&settings, "server");
        let s3: S3Probe = section(&settings, "storage.s3");
        // .env 覆盖的项取 .env 的值
        assert_eq!(s3.access_key_id, "from-dotenv");
        // .env 未覆盖的项沿用配置文件
        assert_eq!(s3.secret_access_key, "secret-from-config");
        assert_eq!(server.port, 3000);
    }

    /// `.env` 里的空值视为未设置，不覆盖配置文件里的值
    #[test]
    fn treats_empty_dotenv_value_as_unset() {
        let dir = temp_dir("dotenv-empty");
        let config_path = write_config(
            &dir,
            r#"
[storage.s3]
access_key_id = "from-config"
"#,
        );
        let dotenv_path = write_dotenv(&dir, "HOPERS_STORAGE__S3__ACCESS_KEY_ID=\n");

        let settings =
            build_settings(&config_path, &dotenv_path, empty_env_source()).expect("配置加载失败");

        let s3: S3Probe = section(&settings, "storage.s3");
        assert_eq!(s3.access_key_id, "from-config");
    }

    /// 进程环境变量优先于 `.env`
    #[test]
    fn env_variable_takes_precedence_over_dotenv() {
        let dir = temp_dir("dotenv-env-priority");
        let config_path = write_config(
            &dir,
            r#"
[server]
port = 3000
"#,
        );
        let dotenv_path = write_dotenv(&dir, "HOPERS_SERVER__PORT=8080\n");

        // 用指定的键值表模拟进程环境变量
        let mut env_values = config::Map::new();
        env_values.insert("HOPERS_SERVER__PORT".to_string(), "9090".to_string());
        let env = config::Environment::with_prefix("HOPERS")
            .prefix_separator("_")
            .separator("__")
            .source(Some(env_values));

        let settings = build_settings(&config_path, &dotenv_path, env).expect("配置加载失败");

        let server: ServerProbe = section(&settings, "server");
        assert_eq!(server.port, 9090);
    }

    /// `.env` 文件不存在时不影响加载
    #[test]

    fn missing_dotenv_file_is_ignored() {
        let dir = temp_dir("dotenv-missing");
        let config_path = write_config(
            &dir,
            r#"
[server]
port = 3000
"#,
        );
        let missing = dir.join("no-such.env").to_string_lossy().into_owned();

        let settings =
            build_settings(&config_path, &missing, empty_env_source()).expect("配置加载失败");

        let server: ServerProbe = section(&settings, "server");
        assert_eq!(server.port, 3000);
    }

    /// 仓库里的 `.env.example` 必须能被 dotenv 正常解析
    ///
    /// 值里有空格时必须加引号，否则 dotenv 解析直接失败：
    /// 失败会让整个服务起不来，而报错信息里只有行号，很难联想到是哪个键。
    ///
    /// `.env` 只在本地存在（已 gitignore，不入库），存在时一并校验；
    /// 不存在直接跳过——CI 环境没有这个文件，缺失属于正常情况。
    #[test]
    fn repo_dotenv_files_are_parseable() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));

        // 模板入库，必须存在且可解析
        assert_dotenv_parses(&root.join(".env.example"), ".env.example");

        // 本地私密文件，不存在时跳过
        let local = root.join(".env");
        if local.exists() {
            assert_dotenv_parses(&local, ".env");
        }
    }

    /// 断言 dotenv 文件能解析，且键名合法
    ///
    /// 键分两类：`HOPERS_` 前缀的是应用配置项，会被反序列化进配置结构；
    /// `DEPLOY_` 前缀的是编排层变量（镜像名、端口、内存上限等），
    /// 由 deploy.sh 与 compose 读取，不进配置结构，因此不受前缀约束。
    fn assert_dotenv_parses(path: &std::path::Path, name: &str) {
        let content = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("读取 {} 失败: {}", path.display(), e));

        let iter = dotenvy::from_path_iter(path)
            .unwrap_or_else(|e| panic!("读取 {} 失败: {}", path.display(), e));

        let mut parsed = 0usize;
        for entry in iter {
            match entry {
                Ok((key, _)) => {
                    assert!(
                        key.starts_with("HOPERS_") || key.starts_with("DEPLOY_"),
                        "{} 里的键 {} 既不带 HOPERS_ 前缀也不带 DEPLOY_ 前缀",
                        name,
                        key
                    );
                    parsed += 1;
                }
                Err(err) => panic!("{} 解析失败: {}", name, err),
            }
        }

        assert!(parsed > 0, "{} 没有解析出任何配置项", name);
        assert!(
            content.contains("HOPERS_"),
            "{} 里有键但正文没有 HOPERS_ 前缀，说明文件内容异常",
            name
        );
    }

    /// `.env` 里的布尔值与数值按配置结构反序列化
    #[test]
    fn parses_typed_values_from_dotenv() {
        let dir = temp_dir("dotenv-typed");
        let config_path = write_config(
            &dir,
            r#"
[server]
port = 3000
enable_cors = true
request_timeout = "1m"

[site]
enable_docs = true

[storage]
max_file_size = "10MB"

[cache]
max_age = "1y"
heat_decay_factor = 0.98
"#,
        );
        let dotenv_path = write_dotenv(
            &dir,
            "HOPERS_SERVER__PORT=8080\n\
             HOPERS_SERVER__ENABLE_CORS=false\n\
             HOPERS_SERVER__REQUEST_TIMEOUT=30s\n\
             HOPERS_SITE__ENABLE_DOCS=false\n\
             HOPERS_STORAGE__MAX_FILE_SIZE=20MB\n\
             HOPERS_CACHE__MAX_AGE=7d\n\
             HOPERS_CACHE__HEAT_DECAY_FACTOR=0.5\n",
        );

        let settings =
            build_settings(&config_path, &dotenv_path, empty_env_source()).expect("配置加载失败");

        let server: ServerProbe = section(&settings, "server");
        let site: SiteProbe = section(&settings, "site");
        let storage: StorageProbe = section(&settings, "storage");
        let cache: CacheProbe = section(&settings, "cache");

        assert_eq!(server.port, 8080);
        assert_eq!(server.enable_cors, Some(false));
        assert_eq!(server.request_timeout.map(|d| d.as_seconds()), Some(30));
        assert!(!site.enable_docs);
        assert_eq!(storage.max_file_size.as_bytes(), 20 * 1024 * 1024);
        assert_eq!(cache.max_age.as_seconds(), 7 * 24 * 3600);
        assert!((cache.heat_decay_factor - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn creates_site_section_when_missing() {
        let updated = update_site_section(SAMPLE, false, true);

        assert!(updated.contains("[site]"));
        assert!(updated.contains("enable_docs = false"));
        assert!(updated.contains("enable_admin = true"));
        // 原有内容保持不变
        assert!(updated.contains("port = 3000"));
        assert!(updated.contains("enable_transform_cache = true"));
    }

    #[test]
    fn overwrites_existing_site_section() {
        let original = "\
[site]
# 站点入口
enable_docs = true
enable_admin = true

[cache]
max_age = \"1y\"
";
        let updated = update_site_section(original, false, false);

        assert!(updated.contains("enable_docs = false"));
        assert!(updated.contains("enable_admin = false"));
        // 注释与其他段不受影响
        assert!(updated.contains("# 站点入口"));
        assert!(updated.contains("[cache]"));
        assert!(updated.contains("max_age = \"1y\""));
        // 段内不出现重复键
        assert_eq!(updated.matches("enable_docs =").count(), 1);
        assert_eq!(updated.matches("enable_admin =").count(), 1);
    }

    #[test]
    fn keeps_indentation_and_adds_missing_key() {
        let original = "\
[site]
  enable_docs = true
";
        let updated = update_site_section(original, true, false);

        assert!(updated.contains("  enable_docs = true"));
        assert!(updated.contains("enable_admin = false"));
    }

    #[test]
    fn parses_config_key_line() {
        assert_eq!(
            parse_config_key("enable_docs = true # 注释\n"),
            Some(("enable_docs".to_string(), String::new()))
        );
        assert_eq!(
            parse_config_key("  enable_admin=false\n"),
            Some(("enable_admin".to_string(), "  ".to_string()))
        );
        assert_eq!(parse_config_key("# 只有注释\n"), None);
        assert_eq!(parse_config_key("[site]\n"), None);
    }

    /// 自动生成的默认配置文件本身要能被配置加载器读出来
    ///
    /// 容器内没有人工维护的配置文件，程序按模板生成后直接用它当配置来源：
    /// 生成的文件读不出来，服务就只能退回环境变量模式，站点开关不可写回。
    #[test]
    fn generated_default_config_is_loadable() {
        let dir = temp_dir("generated-config");
        let path = dir.join("config.toml");

        AppConfig::create_default_config_file(&path.to_string_lossy()).expect("生成默认配置失败");

        let settings = build_settings(&path.to_string_lossy(), "", empty_env_source())
            .expect("默认配置加载失败");

        let server: ServerProbe = section(&settings, "server");
        let site: SiteProbe = section(&settings, "site");

        assert_eq!(server.port, 3000);
        assert!(site.enable_docs);
    }

    /// 站点开关写回默认配置后，改动能被重新读出
    ///
    /// 覆盖「写回文件 → 下次启动读回」这条链路：
    /// 只有写入的文件内容正确，重启后开关才会保持用户设置的值。
    #[test]
    fn site_flags_survive_write_back() {
        let dir = temp_dir("site-write-back");
        let path = dir.join("config.toml");

        AppConfig::create_default_config_file(&path.to_string_lossy()).expect("生成默认配置失败");

        let updated = update_site_section(
            &std::fs::read_to_string(&path).expect("读取默认配置失败"),
            false,
            true,
        );
        std::fs::write(&path, updated).expect("写回配置失败");

        let settings = build_settings(&path.to_string_lossy(), "", empty_env_source())
            .expect("写回后的配置加载失败");

        let site: SiteProbe = section(&settings, "site");

        assert!(!site.enable_docs);
    }

    /// 存储配置分成三段，`[storage.local]` 与 `[storage.s3]` 各自独立，
    /// 解析时不能把一段的键混进另一段。
    #[test]
    fn parses_split_storage_sections() {
        let toml = r#"
[storage]
backend = "s3"
max_file_size = "20MB"

[storage.local]
upload_dir = "data/uploads"

[storage.s3]
endpoint = "http://127.0.0.1:9000"
region = "us-east-1"
bucket = "images"
prefix = "hopers"
force_path_style = true
access_key_id = "akid"
secret_access_key = "secret"
"#;

        let settings = config::Config::builder()
            .add_source(config::File::from_str(toml, config::FileFormat::Toml))
            .build()
            .expect("配置解析失败");

        let parsed: StorageConfig = settings.get("storage").expect("读取存储段失败");

        assert_eq!(parsed.backend, "s3");
        assert_eq!(parsed.local.upload_dir, "data/uploads");
        assert_eq!(parsed.s3.endpoint, "http://127.0.0.1:9000");
        assert_eq!(parsed.s3.bucket, "images");
        assert_eq!(parsed.s3.prefix, "hopers");
        assert!(parsed.s3.force_path_style);
        assert_eq!(parsed.max_file_size.as_bytes(), 20 * 1024 * 1024);
    }

    /// 缺少存储后端配置时用默认值兜底，
    /// 保证旧配置文件在新增分段后仍能启动。
    #[test]
    fn falls_back_to_default_storage_sections() {
        let toml = r#"
[storage]
backend = "local"
max_file_size = "10MB"
"#;

        let settings = config::Config::builder()
            .add_source(config::File::from_str(toml, config::FileFormat::Toml))
            .build()
            .expect("配置解析失败");

        let parsed: StorageConfig = settings.get("storage").expect("读取存储段失败");

        assert_eq!(parsed.backend, "local");
        assert_eq!(parsed.local.upload_dir, ".hopers/uploads");
        assert_eq!(parsed.s3.bucket, "");
    }

    /// 配置的调试输出会进日志文件，里面不能出现明文凭据
    #[test]
    fn debug_output_redacts_secrets() {
        let mail = MailConfig {
            smtp_host: "smtp.example.com".to_string(),
            smtp_port: 465,
            use_ssl: true,
            username: "service@example.com".to_string(),
            password: "smtp-secret".to_string(),
            from_address: "service@example.com".to_string(),
            from_name: "HOPERS".to_string(),
            reset_token_ttl_minutes: 30,
        };
        let s3 = S3StorageConfig {
            endpoint: "http://127.0.0.1:9000".to_string(),
            region: "cn-hangzhou".to_string(),
            bucket: "images".to_string(),
            prefix: "hopers".to_string(),
            force_path_style: true,
            access_key_id: "ak-id".to_string(),
            secret_access_key: "ak-secret".to_string(),
        };
        let database = DatabaseConfig {
            database_type: "postgres".to_string(),
            connection_string: "postgres://dbuser:db-secret@127.0.0.1:5432/hopers".to_string(),
            max_connections: 20,
            min_connections: 4,
            connect_timeout: Duration::seconds(30),
            idle_timeout: Duration::minutes(5),
            max_lifetime: Duration::minutes(30),
        };

        let rendered = format!("{:#?}\n{:#?}\n{:#?}", mail, s3, database);

        assert!(
            !rendered.contains("smtp-secret"),
            "邮件授权码泄露: {}",
            rendered
        );
        assert!(
            !rendered.contains("ak-secret"),
            "对象存储密钥泄露: {}",
            rendered
        );
        assert!(
            !rendered.contains("ak-id"),
            "对象存储密钥 ID 泄露: {}",
            rendered
        );
        assert!(
            !rendered.contains("db-secret"),
            "数据库口令泄露: {}",
            rendered
        );
        // 非敏感字段保留，方便排查时确认连的是哪台机器
        assert!(rendered.contains("127.0.0.1:5432"));
        assert!(rendered.contains("smtp.example.com"));
    }

    /// 未配置的凭据保持空值，便于区分"没配"与"配了但被掩码"
    #[test]
    fn debug_output_keeps_empty_secret_empty() {
        let mail = MailConfig::default();
        let rendered = format!("{:#?}", mail);
        assert!(
            !rendered.contains(REDACTED),
            "空凭据不该出现掩码: {}",
            rendered
        );
    }

    /// 运行时配置写回必须保留注释，并给字符串值加 TOML 引号
    #[test]
    fn runtime_write_back_preserves_comments_and_quotes() {
        let original = "\
[server]
enable_cors = true # keep cors
cors_allowed_origins = \"\"

[storage]
max_file_size = \"10MB\"

[cache]
max_cache_entries = 1000
max_cache_size = \"100MB\" # keep size
";
        let updates = [
            SectionUpdate {
                section: "server",
                values: vec![
                    ("enable_cors", "true".to_string()),
                    (
                        "cors_allowed_origins",
                        format_toml_string("https://example.com"),
                    ),
                ],
            },
            SectionUpdate {
                section: "storage",
                values: vec![("max_file_size", format_toml_string("20MB"))],
            },
            SectionUpdate {
                section: "cache",
                values: vec![
                    ("max_cache_entries", "2000".to_string()),
                    ("max_cache_size", format_toml_string("50MB")),
                ],
            },
        ];

        let updated = update_config_sections(original, &updates);
        assert!(updated.contains("enable_cors = true # keep cors"));
        assert!(updated.contains("cors_allowed_origins = \"https://example.com\""));
        assert!(updated.contains("max_file_size = \"20MB\""));
        assert!(updated.contains("max_cache_entries = 2000"));
        assert!(updated.contains("max_cache_size = \"50MB\" # keep size"));
    }

    /// 缺失的键与段要补齐，既有内容保持不变
    #[test]
    fn runtime_write_back_adds_missing_keys_and_sections() {
        let original = "[site]\nenable_docs = true\n";
        let updates = [SectionUpdate {
            section: "server",
            values: vec![("cors_allowed_origins", format_toml_string(""))],
        }];

        let updated = update_config_sections(original, &updates);
        assert!(updated.contains("[site]"));
        assert!(updated.contains("enable_docs = true"));
        assert!(updated.contains("[server]"));
        assert!(updated.contains("cors_allowed_origins = \"\""));
    }
}
