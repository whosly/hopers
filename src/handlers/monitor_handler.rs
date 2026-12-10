//! 系统监控处理器
//!
//! 提供监控页各 tab 所需的数据接口：系统信息、服务状态、请求统计、数据统计。
//! 各 tab 单独一个接口，前端按需拉取，避免一次请求带全部数据。

use axum::{Json, Router, extract::State};
use serde_json::json;

use crate::app_state::AppState;
use crate::middleware::metrics;
use crate::services::monitor_service;
use crate::utils::AppError;

/// 系统信息
///
/// 内存占用、使用率与内存上限都在这里。
pub async fn system_info(State(_state): State<AppState>) -> Json<serde_json::Value> {
    let info = monitor_service::system_info();

    Json(json!({
        "success": true,
        "message": "系统信息获取成功",
        "data": {
            "memory": {
                "process_rss": info.memory.process_rss,
                "process_virtual": info.memory.process_virtual,
                "limit": info.memory.limit,
                "limit_source": info.memory.limit_source,
                "usage_ratio": info.memory.usage_ratio,
                "available": info.memory.available,
            },
            "cpu": {
                "process_usage": info.cpu_usage,
                "cores": info.cpu_cores,
                "threads": info.threads,
            },
            "runtime": {
                "system_uptime_seconds": info.system_uptime_seconds,
                "process_uptime_seconds": info.process_uptime_seconds,
                "os_name": info.os_name,
            }
        }
    }))
}

/// 服务状态
pub async fn service_status(State(state): State<AppState>) -> Json<serde_json::Value> {
    let status = monitor_service::service_status(&state).await;

    Json(json!({
        "success": true,
        "message": "服务状态获取成功",
        "data": {
            "database": {
                "status": status.database.status,
                "detail": status.database.detail,
            },
            "storage": {
                "status": status.storage.status,
                "detail": status.storage.detail,
            },
            "cache": {
                "status": status.cache.status,
                "detail": status.cache.detail,
            },
            "mail": {
                "status": status.mail.status,
                "detail": status.mail.detail,
            }
        }
    }))
}

/// 请求统计
pub async fn request_stats(State(_state): State<AppState>) -> Json<serde_json::Value> {
    let stats = metrics::snapshot();

    let by_class: Vec<serde_json::Value> = stats
        .by_class
        .iter()
        .map(|(class, counter)| {
            json!({
                "class": class.label(),
                "total": counter.total,
                "success": counter.success,
                "client_error": counter.client_error,
                "server_error": counter.server_error,
            })
        })
        .collect();

    // 平均延迟：没有请求时为 0
    let avg_latency = if stats.total > 0 {
        stats.total_latency_ms as f64 / stats.total as f64
    } else {
        0.0
    };

    Json(json!({
        "success": true,
        "message": "请求统计获取成功",
        "data": {
            "total": stats.total,
            "success": stats.success,
            "client_error": stats.client_error,
            "server_error": stats.server_error,
            "total_latency_ms": stats.total_latency_ms,
            "avg_latency_ms": avg_latency,
            "uptime_seconds": stats.uptime_seconds,
            "by_class": by_class,
        }
    }))
}

/// 数据统计
pub async fn data_stats(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, AppError> {
    let stats = monitor_service::data_stats(&state).await?;

    Ok(Json(json!({
        "success": true,
        "message": "数据统计获取成功",
        "data": {
            "image_count": stats.image_count,
            "image_size": stats.image_size,
            "cache_count": stats.cache_count,
            "cache_size": stats.cache_size,
            "folder_count": stats.folder_count,
            "user_count": stats.user_count,
            "session_count": stats.session_count,
        }
    })))
}

/// 监控接口路由
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/system", axum::routing::get(system_info))
        .route("/services", axum::routing::get(service_status))
        .route("/requests", axum::routing::get(request_stats))
        .route("/data", axum::routing::get(data_stats))
}
