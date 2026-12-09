use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::utils::{AppError, ByteSize, Duration};

/// 全局配置实例
static CONFIG: OnceLock<AppConfig> = OnceLock::new();

/// 运行时使用的配置文件路径
///
/// 以环境变量方式启动（容器内）时没有配置文件，此处为空，
/// 系统设置页也就无法把开关回写到文件。
static CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// 应用配置结构体
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub storage: StorageConfig,
    pub database: DatabaseConfig,
    pub logging: LoggingConfig,
    pub cache: CacheConfig,
    pub site: SiteConfig,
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
    pub enable_cors: bool,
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

/// S3 兼容对象存储后端配置
///
/// 兼容阿里云 OSS、MinIO、AWS S3 等服务：
/// 通过 endpoint 与寻址风格适配不同的 addressing 规则。
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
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

/// 数据库配置
#[derive(Debug, Clone, Deserialize, Serialize)]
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

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 3000,
                enable_cors: true,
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
                log_dir: "".to_string(),        // 默认只输出到控制台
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
            .map_err(|e| AppError::Internal(format!("配置解析失败: {}", e)))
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
# 是否启用CORS跨域
enable_cors = true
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
# 日志目录路径（留空表示只输出到控制台）
log_dir = ""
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
                        // 容器环境，使用环境变量配置（如果有的话），否则使用默认配置
                        eprintln!("🐳 检测到容器环境，使用环境变量配置启动");
                        Self::load_from_env_only()?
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

/// 把站点开关回写到配置文件
///
/// 只改写 `[site]` 段内的两个布尔项，文件其余内容（含注释）原样保留。
pub fn write_site_flags(enable_docs: bool, enable_admin: bool) -> Result<(), AppError> {
    let path = config_file_path().ok_or_else(|| {
        AppError::Internal("当前以环境变量方式启动，没有配置文件可供写入".to_string())
    })?;

    let content = std::fs::read_to_string(path)?;
    let updated = update_site_section(&content, enable_docs, enable_admin);
    std::fs::write(path, updated)?;

    Ok(())
}

/// 更新配置文件 `[site]` 段中的开关值
///
/// 只处理 `[site]` 段：段内已存在的键就地改写，缺失的键补在段尾，
/// 整个段缺失时追加到文件末尾。注释与其他配置项保持原样。
fn update_site_section(content: &str, enable_docs: bool, enable_admin: bool) -> String {
    let wanted = [("enable_docs", enable_docs), ("enable_admin", enable_admin)];
    let lines: Vec<String> = content.split_inclusive('\n').map(str::to_string).collect();

    let site_start = lines.iter().position(|line| line.trim() == "[site]");

    // 取出 [site] 段内的行，段尾为下一个以 '[' 开头的行
    let (section, tail_start) = match site_start {
        Some(start) => {
            let end = lines
                .iter()
                .enumerate()
                .skip(start + 1)
                .find(|(_, line)| line.trim_start().starts_with('['))
                .map(|(index, _)| index)
                .unwrap_or(lines.len());
            (lines[start + 1..end].to_vec(), end)
        }
        None => (Vec::new(), lines.len()),
    };
    let mut section = section;

    for (key, value) in wanted {
        let mut found = false;
        for line in section.iter_mut() {
            if let Some((existing, indent)) = parse_config_key(line)
                && existing == key
            {
                *line = format!("{indent}{key} = {value}\n");
                found = true;
                break;
            }
        }
        if !found {
            section.push(format!("{key} = {value}\n"));
        }
    }

    let mut result: Vec<String> = Vec::with_capacity(lines.len() + section.len() + 2);
    match site_start {
        Some(start) => {
            result.extend_from_slice(&lines[..start + 1]);
            result.extend(section);
            result.extend_from_slice(&lines[tail_start..]);
        }
        None => {
            result.extend_from_slice(&lines);
            // 追加位置在文件末尾，先保证前一行有换行符
            if let Some(last) = result.last_mut()
                && !last.ends_with('\n')
            {
                last.push('\n');
            }
            result.push("\n[site]\n".to_string());
            result.extend(section);
        }
    }

    result.concat()
}

/// 解析形如 `enable_docs = true` 的配置行
///
/// 返回键名与行首缩进；不是键值行时返回 `None`。
fn parse_config_key(line: &str) -> Option<(String, String)> {
    // 行尾注释不参与解析
    let body = line.split('#').next()?.trim_end();
    let (key, _) = body.split_once('=')?;
    let key = key.trim();
    if key.is_empty() {
        return None;
    }

    let indent = &body[..body.len() - body.trim_start().len()];
    Some((key.to_string(), indent.to_string()))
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
}
