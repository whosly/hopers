use axum::{
    Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

use crate::app_state::AppState;
use crate::auth::guard;
use crate::config::AppConfig;
use crate::handlers::{
    admin_account, admin_cache, admin_dashboard, admin_forgot_password, admin_images, admin_login,
    admin_monitor, admin_reset_password, admin_settings, auto_cleanup_cache,
    cache_management_redirect, clear_all_cache, create_folder, decay_heat_scores, delete_folder,
    delete_image, docs_page, get_cache_stats, get_folder_tree, get_image, get_image_info,
    get_stats, get_system_stats, health_check_detailed, home_page, list_folders, move_images,
    query_images_get, query_images_post, rename_folder, serve_asset, update_runtime_config,
    update_site_config, upload_image,
};
use crate::middleware::{count_requests, log_requests, request_timeout};

/// 创建应用路由
pub fn create_routes(app_state: AppState, _config: &AppConfig) -> Router {
    let app = Router::new()
        // 产品白皮书首页
        .route("/", get(home_page))
        // API 文档
        .route("/docs", get(docs_page))
        // 后台控制台
        .route("/admin", get(admin_dashboard))
        .route("/admin/images", get(admin_images))
        .route("/admin/cache", get(admin_cache))
        .route("/admin/settings", get(admin_settings))
        .route("/admin/monitor", get(admin_monitor))
        // 账号信息与改密
        .route("/admin/account", get(admin_account))
        // 账号相关页面（登录页本身不需要登录）
        .route("/admin/login", get(admin_login))
        .route("/admin/forgot-password", get(admin_forgot_password))
        .route("/admin/reset-password", get(admin_reset_password))
        // 认证接口
        .nest("/api/auth", crate::handlers::auth_routes())
        // 监控接口
        .nest("/api/monitor", crate::handlers::monitor_routes())
        // 静态资源（内嵌）
        .route("/assets/{filename}", get(serve_asset))
        // 健康检查
        .route("/health", get(health_check_detailed))
        .route("/health/detailed", get(health_check_detailed))
        // 系统管理接口
        .route("/api/system/stats", get(get_system_stats))
        // 站点入口开关
        .route("/api/config/site", patch(update_site_config))
        // 可热更新的运行时配置
        .route("/api/config/runtime", patch(update_runtime_config))
        // 图片上传
        .route("/upload", post(upload_image))
        // 获取图片 - 直接返回图片数据
        .route("/images/{filename}", get(get_image))
        // 获取图片信息 - 返回JSON格式的图片元数据
        .route("/images/{filename}/info", get(get_image_info))
        // 查询图片列表 - 同时支持GET和POST
        .route(
            "/api/images/query",
            get(query_images_get).post(query_images_post),
        )
        // 文件夹管理
        .route("/api/folders", get(get_folder_tree).post(create_folder))
        .route("/api/folders/list", get(list_folders))
        .route(
            "/api/folders/{id}",
            patch(rename_folder).delete(delete_folder),
        )
        // 移动图片到文件夹
        .route("/api/images/move", post(move_images))
        // 获取统计信息
        .route("/api/stats", get(get_stats))
        // 删除图片
        .route("/images/{filename}", delete(delete_image))
        // 缓存管理接口（简化版）
        .route("/api/cache/stats", get(get_cache_stats))
        .route("/api/cache/cleanup/auto", post(auto_cleanup_cache))
        .route("/api/cache/decay", post(decay_heat_scores))
        .route("/api/cache/clear", delete(clear_all_cache))
        // 旧版缓存管理入口 → 后台缓存模块
        .route("/cache/management", get(cache_management_redirect))
        // 注入应用状态
        .with_state(app_state.clone())
        // 后台访问守卫：会话有效且持有该路由要求的权限点才放行
        // 公开路径不在受保护清单里，守卫直接放行
        .layer(middleware::from_fn_with_state(
            app_state.clone(),
            guard::require_admin,
        ))
        // 逐请求注入当前生效的文件大小上限；上限热更新后无需重建 Router
        .layer(middleware::from_fn_with_state(
            app_state.clone(),
            dynamic_body_limit,
        ))
        // 添加请求超时中间件
        .layer(middleware::from_fn_with_state(
            app_state.clone(),
            request_timeout,
        ))
        // 添加自定义请求日志中间件
        .layer(middleware::from_fn(log_requests))
        // 请求计数中间件：监控页的请求统计依赖它
        .layer(middleware::from_fn(count_requests));

    // CORS 层始终注册，是否放行由谓词逐请求读取运行时白名单决定。
    // 这样后台改动白名单后无需重建 Router，也不会退回“允许任意来源”。
    let cors_state = app_state.runtime().clone();
    let cors = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::DELETE,
            Method::PATCH,
            Method::PUT,
        ])
        .allow_headers(Any)
        .allow_origin(AllowOrigin::predicate(move |origin, _parts| {
            cors_state.allows_origin(origin)
        }));
    app.layer(cors)
}

/// 按当前运行时配置注入请求体上限
///
/// `DefaultBodyLimit` 只写入请求 extension，由 `Multipart` 等提取器读取；
/// 在这里按请求设置即可热更新。Content-Length 明确超限时立即返回 413，
/// 未声明长度时由提取器按流计数兜底。
async fn dynamic_body_limit(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let runtime = state.runtime();
    let limit = runtime
        .max_file_size()
        .min(runtime.max_file_size_hard_cap()) as usize;

    if let Some(length) = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok())
        && length > limit
    {
        return (StatusCode::PAYLOAD_TOO_LARGE, "文件超过大小限制").into_response();
    }

    DefaultBodyLimit::max(limit).apply(&mut request);
    next.run(request).await
}
