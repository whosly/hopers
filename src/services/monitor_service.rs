//! 系统监控服务
//!
//! 采集服务运行期的资源占用与组件状态，供监控页各 tab 使用。
//!
//! 内存口径：进程 RSS（常驻集）与容器内存上限。
//! 容器内跑时进程看到的「系统内存」是宿主机的，不代表本服务能用的量，
//! 所以上限从 cgroup 读取，读不到时退回系统总内存。

use std::sync::{Mutex, OnceLock};

use sea_orm::{EntityTrait, PaginatorTrait, QuerySelect};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};

use crate::app_state::AppState;
use crate::entities::{Cache, Folder, Image, Session, User};
use crate::utils::{AppError, ErrorCode};

/// 内存信息
#[derive(Debug, Clone)]
pub struct MemoryInfo {
    /// 进程常驻内存（字节）
    pub process_rss: u64,
    /// 进程虚拟内存（字节）
    pub process_virtual: u64,
    /// 内存上限（字节）
    pub limit: u64,
    /// 上限来源：cgroup / system
    pub limit_source: &'static str,
    /// 使用率（0.0-1.0）
    pub usage_ratio: f64,
    /// 剩余可用（字节）
    pub available: u64,
}

/// 系统信息
#[derive(Debug, Clone)]
pub struct SystemInfo {
    /// 内存
    pub memory: MemoryInfo,
    /// 进程 CPU 占用百分比（0-100）
    pub cpu_usage: f32,
    /// 可用 CPU 核数
    pub cpu_cores: usize,
    /// 进程线程数
    pub threads: Option<usize>,
    /// 系统运行时长（秒）
    pub system_uptime_seconds: u64,
    /// 操作系统名称
    pub os_name: String,
    /// 进程运行时长（秒）
    pub process_uptime_seconds: u64,
}

/// 服务状态
#[derive(Debug, Clone)]
pub struct ServiceStatus {
    /// 数据库
    pub database: ComponentState,
    /// 存储后端
    pub storage: ComponentState,
    /// 缓存
    pub cache: ComponentState,
    /// 邮件通道
    pub mail: ComponentState,
}

/// 单个组件状态
#[derive(Debug, Clone)]
pub struct ComponentState {
    /// 状态：up / down / degraded / disabled
    pub status: &'static str,
    /// 说明
    pub detail: String,
}

/// 数据统计
#[derive(Debug, Clone)]
pub struct DataStats {
    /// 图片总数
    pub image_count: i64,
    /// 图片总体积（字节）
    pub image_size: i64,
    /// 缓存条目数
    pub cache_count: i64,
    /// 缓存总体积（字节）
    pub cache_size: i64,
    /// 文件夹数
    pub folder_count: i64,
    /// 账号数
    pub user_count: i64,
    /// 活跃会话数
    pub session_count: i64,
}

/// 新建系统信息实例
///
/// `System::new` 会失败（读不到主板信息等），此处退回空实例：
/// 采集不到的值显示为 0 或「未知」，不让监控页整体挂掉。
fn new_system() -> System {
    System::new().unwrap_or_else(|_| {
        System::new_with_specifics(RefreshKind::nothing())
            .unwrap_or_else(|_| unreachable!("构造系统信息失败"))
    })
}

/// 采集器
///
/// 持有 sysinfo 的 `System` 实例复用：每次新建会重新读一遍系统信息，
/// 开销大且没必要。互斥锁保证并发请求不会同时刷新同一实例。
struct Collector {
    system: Mutex<System>,
}

impl Collector {
    /// 新建采集器
    fn new() -> Self {
        let mut system = new_system();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_memory().with_cpu(),
        );
        Self {
            system: Mutex::new(system),
        }
    }

    /// 采集当前进程的资源占用
    fn collect(&self) -> SystemInfo {
        let pid = Pid::from_u32(std::process::id());

        let (rss, virtual_mem, cpu, threads, uptime) = {
            let mut system = self.system.lock().unwrap_or_else(|e| e.into_inner());
            system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                false,
                ProcessRefreshKind::nothing().with_memory().with_cpu(),
            );

            match system.process(pid) {
                Some(process) => (
                    process.memory(),
                    process.virtual_memory(),
                    process.cpu_usage(),
                    process.tasks().map(|t| t.len()),
                    process.run_time(),
                ),
                None => (0, 0, 0.0, None, 0),
            }
        };

        let (limit, limit_source) = memory_limit();

        let usage_ratio = if limit > 0 {
            (rss as f64 / limit as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };

        SystemInfo {
            memory: MemoryInfo {
                process_rss: rss,
                process_virtual: virtual_mem,
                limit,
                limit_source,
                usage_ratio,
                available: limit.saturating_sub(rss),
            },
            cpu_usage: cpu,
            cpu_cores: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1),
            threads,
            system_uptime_seconds: System::uptime().unwrap_or(0),
            os_name: System::name().unwrap_or_else(|_| "未知".to_string()),
            process_uptime_seconds: uptime,
        }
    }
}

/// 全局采集器
static COLLECTOR: OnceLock<Collector> = OnceLock::new();

/// 取全局采集器
fn collector() -> &'static Collector {
    COLLECTOR.get_or_init(Collector::new)
}

/// 读取内存上限
///
/// 容器内优先读 cgroup：cgroup v2 读 `memory.max`，v1 读 `memory.limit_in_bytes`。
/// 读不到或值不合理时退回系统总内存。
fn memory_limit() -> (u64, &'static str) {
    // cgroup v2
    if let Some(limit) = read_limit_file("/sys/fs/cgroup/memory.max") {
        return (limit, "cgroup");
    }

    // cgroup v1
    if let Some(limit) = read_limit_file("/sys/fs/cgroup/memory/memory.limit_in_bytes") {
        return (limit, "cgroup");
    }

    // 兜底：系统总内存
    (system_total_memory(), "system")
}

/// 读系统总内存
///
/// `System::new` 不会填充内存数据，必须显式刷新一次，
/// 否则 `total_memory` 恒为 0，监控页的内存上限会显示为 0。
fn system_total_memory() -> u64 {
    let mut system = new_system();
    system.refresh_memory();
    system.total_memory()
}

/// 读取 cgroup 内存上限
///
/// cgroup v1 的上限可能是 `9223372036854771712` 这类「无限制」占位值，
/// 数值大到不合理的按无限制处理。
fn read_limit_file(path: &str) -> Option<u64> {
    let content = std::fs::read_to_string(path).ok()?;
    let value = content.trim();

    if value == "max" {
        // cgroup v2 的「无限制」：交给系统总内存兜底
        return None;
    }

    let limit = value.parse::<u64>().ok()?;

    // cgroup v1 用接近 u64::MAX 的值表示无限制
    if limit >= u64::MAX / 1024 {
        return None;
    }

    Some(limit)
}

/// 采集系统信息
pub fn system_info() -> SystemInfo {
    collector().collect()
}

/// 采集服务状态
pub async fn service_status(state: &AppState) -> ServiceStatus {
    let database = match state.db_pool().health_check().await {
        Ok(()) => ComponentState {
            status: "up",
            detail: "连接正常".to_string(),
        },
        Err(e) => ComponentState {
            status: "down",
            detail: e.to_string(),
        },
    };

    let storage = ComponentState {
        status: "up",
        detail: format!("后端 {}", state.storage().storage_type()),
    };

    let cache = if state.config().cache.enable_transform_cache {
        ComponentState {
            status: "up",
            detail: format!("目录 {}", state.config().cache.cache_dir),
        }
    } else {
        ComponentState {
            status: "disabled",
            detail: "转换缓存已关闭".to_string(),
        }
    };

    let mail = if state.config().mail.is_configured() {
        ComponentState {
            status: "up",
            detail: format!("SMTP {}", state.config().mail.smtp_host),
        }
    } else {
        ComponentState {
            status: "disabled",
            detail: "SMTP 未配置，找回密码不可用".to_string(),
        }
    };

    ServiceStatus {
        database,
        storage,
        cache,
        mail,
    }
}

/// 采集数据统计
pub async fn data_stats(state: &AppState) -> Result<DataStats, AppError> {
    let db = state.db_pool().get_connection();
    let db = db.as_ref();

    let image_count = Image::find().count(db).await.map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("统计图片数失败: {}", e))
    })?;

    let image_size: i64 = Image::find()
        .select_only()
        .column(crate::entities::image::Column::Size)
        .into_tuple::<i64>()
        .all(db)
        .await
        .map_err(|e| {
            AppError::with_detail(ErrorCode::Internal, format!("统计图片体积失败: {}", e))
        })?
        .into_iter()
        .sum();

    let cache_count = Cache::find().count(db).await.map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("统计缓存条目失败: {}", e))
    })?;

    let cache_size: i64 = Cache::find()
        .select_only()
        .column(crate::entities::cache::Column::FileSize)
        .into_tuple::<i64>()
        .all(db)
        .await
        .map_err(|e| {
            AppError::with_detail(ErrorCode::Internal, format!("统计缓存体积失败: {}", e))
        })?
        .into_iter()
        .sum();

    let folder_count = Folder::find().count(db).await.map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("统计文件夹失败: {}", e))
    })?;

    let user_count = User::find()
        .count(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("统计账号失败: {}", e)))?;

    // 会话表可能还没迁移过，统计失败不影响其它数据
    let session_count = Session::find().count(db).await.unwrap_or(0);

    Ok(DataStats {
        image_count: image_count as i64,
        image_size,
        cache_count: cache_count as i64,
        cache_size,
        folder_count: folder_count as i64,
        user_count: user_count as i64,
        session_count: session_count as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_info_has_memory_and_limit() {
        let info = system_info();
        assert!(info.memory.limit > 0, "内存上限应大于 0");
        assert!(info.memory.usage_ratio >= 0.0 && info.memory.usage_ratio <= 1.0);
        assert!(info.cpu_cores >= 1);
    }

    #[test]
    fn limit_source_is_known() {
        let (_, source) = memory_limit();
        assert!(source == "cgroup" || source == "system");
    }

    #[test]
    fn rejects_unreasonable_cgroup_limit() {
        // cgroup v1 用接近 u64::MAX 的值表示无限制，应被当作无限制
        assert!(
            read_limit_file("/sys/fs/cgroup/memory/memory.limit_in_bytes")
                .is_none_or(|v| { v < u64::MAX / 1024 })
        );
    }
}
