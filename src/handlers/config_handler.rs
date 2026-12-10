//! 站点入口开关处理器
//!
//! 控制对外暴露哪些页面：API 文档页与后台控制台。
//! 开关值来自 `config.toml` 的 `[site]` 段，可在系统设置页修改，
//! 修改后立即生效并回写配置文件。

use axum::{Json, extract::State};
use tracing::info;

use crate::app_state::AppState;
use crate::config::{config_file_path, write_site_flags};
use crate::models::{SiteConfigInfo, SiteConfigResponse, UpdateSiteConfigRequest};
use crate::utils::AppError;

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
