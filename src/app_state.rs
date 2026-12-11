use axum::http::HeaderValue;
use std::sync::Arc;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tracing::{error, info};

use crate::config::AppConfig;
use crate::database::{DatabasePool, MigrationManager};
use crate::storage::SharedStorage;
use crate::utils::{AppError, ErrorCode};

/// 站点入口开关
///
/// 开关值来自 `config.toml` 的 `[site]` 段，启动时读取；
/// 系统设置页可以修改，修改后立即生效，同时回写配置文件。
/// 用原子变量承载，是因为它们要在请求处理过程中被频繁读取，
/// 且会被设置页并发修改。
#[derive(Debug)]
pub struct SiteSwitches {
    /// API 文档页是否开放
    docs: AtomicBool,
    /// 后台控制台是否开放
    admin: AtomicBool,
}

impl SiteSwitches {
    /// 按配置初始化开关
    pub fn from_config(config: &AppConfig) -> Self {
        Self {
            docs: AtomicBool::new(config.site.enable_docs),
            admin: AtomicBool::new(config.site.enable_admin),
        }
    }

    /// API 文档页是否开放
    pub fn docs_enabled(&self) -> bool {
        self.docs.load(Ordering::Relaxed)
    }

    /// 后台控制台是否开放
    pub fn admin_enabled(&self) -> bool {
        self.admin.load(Ordering::Relaxed)
    }

    /// 设置 API 文档页开关
    pub fn set_docs_enabled(&self, enabled: bool) {
        self.docs.store(enabled, Ordering::Relaxed);
    }

    /// 设置后台控制台开关
    pub fn set_admin_enabled(&self, enabled: bool) {
        self.admin.store(enabled, Ordering::Relaxed);
    }
}

/// 上传体积的进程级安全上限
///
/// 后台调整的单文件上限不得超过这个值；需要更高上限时改配置文件并重启，
/// 避免运行时把请求体上限无限抬高，拖垮进程内存。
const UPLOAD_HARD_CAP_BYTES: u64 = 100 * 1024 * 1024;

/// 可由后台调整并立即生效的运行时配置
///
/// 这些值不替换 `OnceLock<AppConfig>`：配置文件是持久化真相，运行时状态是
/// 当前进程的生效值。写入顺序固定为「先落盘，再改运行时状态」。
#[derive(Debug)]
pub struct RuntimeConfig {
    cors_enabled: AtomicBool,
    cors_allowed_origins: RwLock<Arc<[HeaderValue]>>,
    max_file_size: AtomicU64,
    max_file_size_hard_cap: u64,
    max_cache_entries: AtomicU64,
    max_cache_size: AtomicU64,
    cache_write_permit: Arc<Semaphore>,
}

impl RuntimeConfig {
    /// 从启动配置初始化运行时状态
    pub fn from_config(config: &AppConfig) -> Result<Self, AppError> {
        let origins = parse_cors_origins(&config.server.cors_allowed_origins)?;
        let enabled = !origins.is_empty();
        let hard_cap = config
            .storage
            .max_file_size
            .as_bytes()
            .max(UPLOAD_HARD_CAP_BYTES);

        Ok(Self {
            cors_enabled: AtomicBool::new(enabled),
            cors_allowed_origins: RwLock::new(origins.into()),
            max_file_size: AtomicU64::new(config.storage.max_file_size.as_bytes()),
            max_file_size_hard_cap: hard_cap,
            max_cache_entries: AtomicU64::new(config.cache.max_cache_entries),
            max_cache_size: AtomicU64::new(config.cache.max_cache_size.as_bytes()),
            cache_write_permit: Arc::new(Semaphore::new(1)),
        })
    }

    /// 判断请求来源是否在白名单内
    pub fn allows_origin(&self, origin: &HeaderValue) -> bool {
        if !self.cors_enabled.load(Ordering::Relaxed) {
            return false;
        }
        self.cors_allowed_origins
            .read()
            .map(|origins| origins.contains(origin))
            .unwrap_or(false)
    }

    /// 当前 CORS 状态，供 API 回显
    pub fn cors_snapshot(&self) -> (bool, Vec<String>) {
        let enabled = self.cors_enabled.load(Ordering::Relaxed);
        let origins = self
            .cors_allowed_origins
            .read()
            .map(|origins| {
                origins
                    .iter()
                    .map(|value| value.to_str().unwrap_or("").to_string())
                    .collect()
            })
            .unwrap_or_default();
        (enabled, origins)
    }

    /// 替换 CORS 状态
    pub fn replace_cors(&self, origins: Vec<HeaderValue>) -> Result<(), AppError> {
        let enabled = !origins.is_empty();
        let mut current = self.cors_allowed_origins.write().map_err(|_| {
            AppError::with_detail(ErrorCode::ConfigWriteFailed, "CORS 状态锁被污染")
        })?;
        *current = origins.into();
        self.cors_enabled.store(enabled, Ordering::Relaxed);
        Ok(())
    }

    /// 当前单文件上限
    pub fn max_file_size(&self) -> u64 {
        self.max_file_size.load(Ordering::Relaxed)
    }

    /// 单文件上限的进程级硬上限
    pub fn max_file_size_hard_cap(&self) -> u64 {
        self.max_file_size_hard_cap
    }

    /// 设置单文件上限，调用方必须先校验不超过硬上限
    pub fn set_max_file_size(&self, bytes: u64) {
        self.max_file_size
            .store(bytes.min(self.max_file_size_hard_cap), Ordering::Relaxed);
    }

    /// 当前缓存条目上限
    pub fn max_cache_entries(&self) -> u64 {
        self.max_cache_entries.load(Ordering::Relaxed)
    }

    /// 当前缓存容量上限
    pub fn max_cache_size(&self) -> u64 {
        self.max_cache_size.load(Ordering::Relaxed)
    }

    /// 同时替换两个缓存上限
    pub fn set_cache_limits(&self, entries: u64, size: u64) {
        self.max_cache_entries.store(entries, Ordering::Relaxed);
        self.max_cache_size.store(size, Ordering::Relaxed);
    }

    /// 串行化「检查缓存上限 + 写入文件 + 插入记录」
    pub async fn cache_write_permit(&self) -> Result<OwnedSemaphorePermit, AppError> {
        self.cache_write_permit
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::with_detail(ErrorCode::Internal, "缓存写锁已关闭"))
    }
}

/// 解析 CORS 来源白名单
///
/// 来源必须是 `http://` 或 `https://` 开头的绝对地址，不能带路径与通配符。
/// 通配符配合 Cookie 会话会把令牌暴露给任意站点，这里直接拒绝。
pub fn parse_cors_origins(input: &str) -> Result<Vec<HeaderValue>, AppError> {
    let mut origins = Vec::new();

    for raw in input.split([',', '\n']) {
        let origin = raw.trim();
        if origin.is_empty() {
            continue;
        }
        // Origin 头不带尾部斜杠；保存时统一去掉，避免白名单永远匹配不中
        let normalized = origin.trim_end_matches('/');
        let remainder = normalized
            .strip_prefix("http://")
            .or_else(|| normalized.strip_prefix("https://"));
        if origin == "*" || remainder.is_none_or(|rest| rest.is_empty() || rest.contains('/')) {
            return Err(AppError::with_detail(
                ErrorCode::InvalidConfigValue,
                format!("非法的 CORS 来源: {origin}"),
            ));
        }
        let value = HeaderValue::from_str(normalized).map_err(|_| {
            AppError::with_detail(
                ErrorCode::InvalidConfigValue,
                format!("CORS 来源不是合法的 HTTP 头值: {origin}"),
            )
        })?;
        if !origins.contains(&value) {
            origins.push(value);
        }
    }

    Ok(origins)
}

/// 应用程序全局状态
///
/// 这个结构体包含了应用程序运行时需要的所有共享资源，
/// 包括数据库连接池、配置信息等。通过 Clone trait 可以
/// 在不同的处理器之间共享这些资源。
#[derive(Clone)]
pub struct AppState {
    /// 数据库连接池
    db_pool: Arc<DatabasePool>,
    /// 应用配置
    config: Arc<AppConfig>,
    /// 站点入口开关
    site: Arc<SiteSwitches>,
    /// 可热更新的运行时配置
    runtime: Arc<RuntimeConfig>,
    /// 存储后端
    storage: SharedStorage,
}

impl AppState {
    /// 创建新的应用状态
    ///
    /// 这个方法会初始化所有必要的应用资源，包括：
    /// - 加载应用配置
    /// - 初始化数据库连接池
    /// - 运行数据库迁移
    pub async fn new() -> Result<Self, AppError> {
        info!("初始化应用状态");

        // 获取应用配置
        let config = Arc::new(AppConfig::get().clone());

        // 初始化数据库连接池
        let db_pool = Arc::new(DatabasePool::new().await?);

        // 运行数据库迁移
        let connection = db_pool.get_connection();
        MigrationManager::migrate_up(&connection).await?;

        // 执行数据库健康检查
        db_pool.health_check().await?;

        // 站点入口开关
        let site = Arc::new(SiteSwitches::from_config(&config));
        let runtime = Arc::new(RuntimeConfig::from_config(&config)?);

        // 存储后端：按配置装配，初始化失败即启动失败
        let storage = crate::storage::backend::build(&config.storage)?;
        storage
            .initialize()
            .await
            .map_err(|e| AppError::Internal(format!("初始化存储后端失败: {e}")))?;
        info!("存储后端已就绪: {}", storage.storage_type());

        info!("应用状态初始化完成");

        Ok(Self {
            db_pool,
            config,
            site,
            runtime,
            storage,
        })
    }

    /// 获取数据库连接池
    pub fn db_pool(&self) -> &DatabasePool {
        &self.db_pool
    }

    /// 获取存储后端
    pub fn storage(&self) -> &SharedStorage {
        &self.storage
    }

    /// 获取应用配置
    pub fn config(&self) -> &AppConfig {
        &self.config
    }

    /// 获取站点入口开关
    pub fn site(&self) -> &SiteSwitches {
        &self.site
    }

    /// 获取可热更新的运行时配置
    pub fn runtime(&self) -> Arc<RuntimeConfig> {
        self.runtime.clone()
    }

    /// 执行健康检查
    ///
    /// 检查所有关键组件的健康状态
    pub async fn health_check(&self) -> Result<HealthStatus, AppError> {
        let mut status = HealthStatus::new();

        // 检查数据库连接池
        match self.db_pool.health_check().await {
            Ok(_) => {
                status.database = ComponentStatus::Healthy;
            }
            Err(e) => {
                error!("数据库健康检查失败: {}", e);
                status.database = ComponentStatus::Unhealthy(e.to_string());
                status.overall = OverallStatus::Unhealthy;
            }
        }

        // 可以添加更多组件的健康检查
        // 例如：文件系统、外部服务等

        Ok(status)
    }

    /// 获取应用统计信息
    pub async fn get_app_stats(&self) -> Result<AppStats, AppError> {
        let pool_stats = self.db_pool.get_pool_stats().await;

        Ok(AppStats {
            database_pool: pool_stats,
            // 可以添加更多统计信息
        })
    }
}

/// 健康状态信息
#[derive(Debug, Clone)]
pub struct HealthStatus {
    pub overall: OverallStatus,
    pub database: ComponentStatus,
    // 可以添加更多组件状态
}

impl HealthStatus {
    pub fn new() -> Self {
        Self {
            overall: OverallStatus::Healthy,
            database: ComponentStatus::Unknown,
        }
    }

    pub fn is_healthy(&self) -> bool {
        matches!(self.overall, OverallStatus::Healthy)
    }
}

/// 整体状态
#[derive(Debug, Clone)]
pub enum OverallStatus {
    Healthy,
    Unhealthy,
}

/// 组件状态
#[derive(Debug, Clone)]
pub enum ComponentStatus {
    Healthy,
    Unhealthy(String),
    Unknown,
}

/// 应用统计信息
#[derive(Debug, Clone)]
pub struct AppStats {
    pub database_pool: crate::database::PoolStats,
    // 可以添加更多统计信息字段
}

impl AppStats {
    pub fn database_utilization(&self) -> f32 {
        self.database_pool.utilization_rate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::ByteSize;

    #[test]
    fn cors_origins_accept_absolute_addresses_and_reject_wildcard() {
        let origins = parse_cors_origins(" https://example.com/,\nhttp://localhost:3000 ").unwrap();
        assert_eq!(origins.len(), 2);
        assert_eq!(origins[0].to_str().unwrap(), "https://example.com");
        assert_eq!(origins[1].to_str().unwrap(), "http://localhost:3000");

        for invalid in ["*", "example.com", "https://example.com/path"] {
            assert!(parse_cors_origins(invalid).is_err(), "{invalid} 应被拒绝");
        }
    }

    #[test]
    fn runtime_config_hard_cap_follows_startup_configuration() {
        let mut config = AppConfig::default();
        config.storage.max_file_size = ByteSize::mb(200);
        let runtime = RuntimeConfig::from_config(&config).unwrap();

        assert_eq!(runtime.max_file_size_hard_cap(), 200 * 1024 * 1024);
        runtime.set_max_file_size(500 * 1024 * 1024);
        assert_eq!(runtime.max_file_size(), 200 * 1024 * 1024);
    }

    #[test]
    fn runtime_config_disables_cors_without_origins() {
        let mut config = AppConfig::default();
        config.server.cors_allowed_origins = "https://example.com".to_string();
        let runtime = RuntimeConfig::from_config(&config).unwrap();
        assert!(runtime.cors_snapshot().0);

        runtime.replace_cors(Vec::new()).unwrap();
        assert!(!runtime.cors_snapshot().0);
    }
}
