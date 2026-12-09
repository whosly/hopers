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
            upload_dir: "uploads".to_string(),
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
                    upload_dir: "uploads".to_string(),
                },
                s3: S3StorageConfig::default(),
                max_file_size: ByteSize::mb(10), // 10MB
            },
            database: DatabaseConfig {
                database_type: "sqlite".to_string(),
                connection_string: "sqlite:./data/images.db".to_string(),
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
                cache_dir: "cache".to_string(),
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
    pub fn load_from_file(config_path: &str) -> Result<Self, AppError> {
        let settings = config::Config::builder()
            .add_source(config::File::with_name(config_path))
            .add_source(env_source())
            .build()
            .map_err(|e| AppError::Internal(format!("配置加载失败: {}", e)))?;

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
upload_dir = "uploads"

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
# 访问密钥 ID（不设默认值，缺失即启动失败；建议用环境变量注入）
access_key_id = ""
# 访问密钥（不设默认值，缺失即启动失败；建议用环境变量注入）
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
cache_dir = "cache"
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
connection_string = "sqlite:./data/images.db"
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
# SQLite: "sqlite:./data/images.db"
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
    pub fn load_from_env_only() -> Result<Self, AppError> {
        let settings = config::Config::builder()
            .add_source(env_source())
            .build()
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
        assert_eq!(parsed.local.upload_dir, "uploads");
        assert_eq!(parsed.s3.bucket, "");
    }
}
