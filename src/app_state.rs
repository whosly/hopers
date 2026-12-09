use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::{error, info};

use crate::config::AppConfig;
use crate::database::{DatabasePool, MigrationManager};
use crate::storage::SharedStorage;
use crate::utils::AppError;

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
