//! 系统设置写回处理器
//!
//! 站点开关与运行时配置都遵循「先落盘，再改内存态」：
//! 配置文件写失败时运行值不变，不会出现界面显示已保存但服务仍在用旧值。

use axum::{Json, extract::State};
use tracing::{info, warn};

use crate::app_state::{AppState, parse_cors_origins};
use crate::config::{
    RuntimeConfigValues, config_file_path, overridden_keys, write_runtime_config, write_site_flags,
};
use crate::models::{
    RuntimeConfigInfo, RuntimeConfigResponse, SiteConfigInfo, SiteConfigResponse,
    UpdateRuntimeConfigRequest, UpdateSiteConfigRequest,
};
use crate::services::CacheService;
use crate::utils::{AppError, ByteSize, ErrorCode};

/// 更新站点入口开关
///
/// 先落盘再改内存态：写文件失败时开关保持原值，
/// 不会出现"界面显示已关闭、服务端仍然开放"的偏差。
pub async fn update_site_config(
    State(state): State<AppState>,
    Json(request): Json<UpdateSiteConfigRequest>,
) -> Result<Json<SiteConfigResponse>, AppError> {
    if config_file_path().is_none() {
        return Err(AppError::BadRequest(
            "当前没有可写的配置文件，站点入口开关无法保存；请改用环境变量 HOPERS_SITE__ENABLE_DOCS 与 HOPERS_SITE__ENABLE_ADMIN"
                .to_string(),
        ));
    }

    write_site_flags(request.enable_docs, request.enable_admin)?;

    state.site().set_docs_enabled(request.enable_docs);
    state.site().set_admin_enabled(request.enable_admin);

    info!(
        "站点入口开关已更新: enable_docs={}, enable_admin={}",
        request.enable_docs, request.enable_admin
    );

    Ok(Json(SiteConfigResponse {
        success: true,
        message: "站点入口开关已保存并生效".to_string(),
        data: SiteConfigInfo {
            enable_docs: request.enable_docs,
            enable_admin: request.enable_admin,
        },
    }))
}

/// 更新可热更新的运行时配置
///
/// 环境变量覆盖的键直接拒绝：写 `config.toml` 不改变运行值，静默接受会让页面
/// 显示与真实行为不一致。缓存上限调低后立即裁剪已有数据，使新上限马上生效。
pub async fn update_runtime_config(
    State(state): State<AppState>,
    Json(request): Json<UpdateRuntimeConfigRequest>,
) -> Result<Json<RuntimeConfigResponse>, AppError> {
    if config_file_path().is_none() {
        return Err(AppError::business(ErrorCode::ConfigNotWritable));
    }

    let protected = [
        "server.enable_cors",
        "server.cors_allowed_origins",
        "storage.max_file_size",
        "cache.max_cache_entries",
        "cache.max_cache_size",
    ];
    if protected.iter().any(|key| overridden_keys().contains(*key)) {
        return Err(AppError::business(ErrorCode::ConfigOverriddenByEnv));
    }

    let origins = parse_cors_origins(&request.cors_allowed_origins)?;
    let max_file_size = request
        .max_file_size
        .trim()
        .parse::<ByteSize>()
        .map_err(|_| {
            AppError::with_detail(
                ErrorCode::InvalidConfigValue,
                format!("非法的单文件上限: {}", request.max_file_size),
            )
        })?;
    let hard_cap = state.runtime().max_file_size_hard_cap();
    if max_file_size.as_bytes() == 0 || max_file_size.as_bytes() > hard_cap {
        return Err(AppError::with_detail(
            ErrorCode::InvalidConfigValue,
            format!("单文件上限必须在 1B 到 {hard_cap} 字节之间"),
        ));
    }

    let max_cache_size = request
        .max_cache_size
        .trim()
        .parse::<ByteSize>()
        .map_err(|_| {
            AppError::with_detail(
                ErrorCode::InvalidConfigValue,
                format!("非法的缓存容量上限: {}", request.max_cache_size),
            )
        })?;
    if request.max_cache_entries == 0 || max_cache_size.as_bytes() == 0 {
        return Err(AppError::business(ErrorCode::InvalidConfigValue));
    }

    let normalized_origins = origins
        .iter()
        .filter_map(|origin| origin.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");
    let values = RuntimeConfigValues {
        cors_allowed_origins: normalized_origins,
        max_file_size: max_file_size.to_human_string(),
        max_cache_entries: request.max_cache_entries,
        max_cache_size: max_cache_size.to_human_string(),
    };
    write_runtime_config(&values)?;

    let runtime = state.runtime();
    runtime.replace_cors(origins.clone())?;
    runtime.set_max_file_size(max_file_size.as_bytes());
    runtime.set_cache_limits(request.max_cache_entries, max_cache_size.as_bytes());

    let connection = state.db_pool().get_connection();
    let cache_service = CacheService::new(connection, state.runtime().clone())?;
    let cleanup = cache_service.enforce_hard_limits().await?;
    let stats = cache_service.get_stats().await?;
    if cleanup.cleaned_count > 0 {
        info!(
            "运行时缓存上限已收紧，清理 {} 项，释放 {} 字节",
            cleanup.cleaned_count, cleanup.freed_space
        );
    }

    let mut warnings = Vec::new();
    if stats.total_count as u64 > request.max_cache_entries
        || stats.total_size as u64 > max_cache_size.as_bytes()
    {
        let message = "缓存上限已保存，但部分历史缓存仍在上限之外，下一次写入会被拒绝";
        warn!(message);
        warnings.push(message.to_string());
    }

    let (enabled, allowed_origins) = runtime.cors_snapshot();
    Ok(Json(RuntimeConfigResponse {
        success: true,
        message: "运行时配置已保存并生效".to_string(),
        data: RuntimeConfigInfo {
            enable_cors: enabled,
            allowed_origins,
            max_file_size: runtime.max_file_size(),
            max_file_size_hard_cap: hard_cap,
            max_cache_entries: runtime.max_cache_entries(),
            max_cache_size: runtime.max_cache_size(),
            warnings: warnings.clone(),
        },
        warnings,
    }))
}
