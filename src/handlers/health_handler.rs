use axum::{
    extract::State,
    response::{IntoResponse, Json},
};
use serde_json::json;
use tracing::info;

use crate::app_state::AppState;
use crate::config::{config_file_path, overridden_keys};
use crate::utils::AppError;

/// 获取当前 Unix 时间戳（秒）
fn now_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 详细健康检查接口（包含数据库和组件状态）
pub async fn health_check_detailed(
    State(app_state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    info!("执行详细健康检查");

    // 执行应用程序健康检查
    let health_status = app_state.health_check().await?;

    // 获取应用统计信息
    let app_stats = app_state.get_app_stats().await?;

    let response = json!({
        "status": if health_status.is_healthy() { "healthy" } else { "unhealthy" },
        "message": "详细健康检查完成",
        "timestamp": now_timestamp(),
        "components": {
            "database": match health_status.database {
                crate::app_state::ComponentStatus::Healthy => "healthy",
                crate::app_state::ComponentStatus::Unhealthy(_) => "unhealthy",
                crate::app_state::ComponentStatus::Unknown => "unknown",
            },
            "overall": match health_status.overall {
                crate::app_state::OverallStatus::Healthy => "healthy",
                crate::app_state::OverallStatus::Unhealthy => "unhealthy",
            }
        },
        "stats": {
            "database_pool": {
                "max_connections": app_stats.database_pool.max_connections,
                "min_connections": app_stats.database_pool.min_connections,
                "utilization_rate": app_stats.database_utilization(),
            }
        }
    });

    Ok(Json(response))
}

/// 系统状态统计接口
pub async fn get_system_stats(
    State(app_state): State<AppState>,
) -> Result<Json<serde_json::Value>, AppError> {
    let health_status = app_state.health_check().await?;
    let app_stats = app_state.get_app_stats().await?;
    let config = app_state.config();
    let runtime = app_state.runtime();
    let (cors_enabled, allowed_origins) = runtime.cors_snapshot();
    let editable_keys = [
        "server.enable_cors",
        "server.cors_allowed_origins",
        "storage.max_file_size",
        "cache.max_cache_entries",
        "cache.max_cache_size",
    ];
    let overridden: Vec<&str> = overridden_keys()
        .iter()
        .map(String::as_str)
        .filter(|key| editable_keys.contains(key))
        .collect();

    let response = json!({
        "success": true,
        "message": "系统统计信息获取成功",
        "data": {
            "health": {
                "overall": match health_status.overall {
                    crate::app_state::OverallStatus::Healthy => "healthy",
                    crate::app_state::OverallStatus::Unhealthy => "unhealthy",
                },
                "database": match health_status.database {
                    crate::app_state::ComponentStatus::Healthy => "healthy",
                    crate::app_state::ComponentStatus::Unhealthy(ref _error) => "unhealthy",
                    crate::app_state::ComponentStatus::Unknown => "unknown",
                }
            },
            "database_pool": {
                "max_connections": app_stats.database_pool.max_connections,
                "min_connections": app_stats.database_pool.min_connections,
                "active_connections": app_stats.database_pool.active_connections,
                "idle_connections": app_stats.database_pool.idle_connections,
                "utilization_rate": app_stats.database_utilization(),
            },
            "config": {
                "server": {
                    "host": app_state.config().server.host,
                    "port": app_state.config().server.port,
                    "enable_cors": cors_enabled,
                    "allowed_origins": allowed_origins,
                },
                "storage": {
                    "backend": config.storage.backend,
                    "local": {
                        "upload_dir": config.storage.local.upload_dir,
                    },
                    // 只下发连接参数，访问密钥不下发到前端
                    "s3": {
                        "endpoint": config.storage.s3.endpoint,
                        "region": config.storage.s3.region,
                        "bucket": config.storage.s3.bucket,
                        "prefix": config.storage.s3.prefix,
                        "force_path_style": config.storage.s3.force_path_style,
                    },
                    "max_file_size": runtime.max_file_size(),
                    "max_file_size_hard_cap": runtime.max_file_size_hard_cap(),
                },
                "cache": {
                    "enable_transform_cache": app_state.config().cache.enable_transform_cache,
                    "max_cache_entries": runtime.max_cache_entries(),
                    "max_cache_size": runtime.max_cache_size(),
                },
                // 运行时配置能否写回文件：没有配置文件可写时（如配置文件生成失败），
                // 设置页据此禁用入口开关，避免用户提交后才报错
                "writable": config_file_path().is_some(),
                // 被环境变量固定的键：页面禁用，接口拒绝写入
                "overridden": overridden,
                // 站点入口开关取运行时状态：设置页改过后配置快照已是旧值
                "site": {
                    "enable_docs": app_state.site().docs_enabled(),
                    "enable_admin": app_state.site().admin_enabled(),
                }
            },
            "timestamp": now_timestamp()
        }
    });

    Ok(Json(response))
}
