use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::Method,
    middleware,
    routing::{delete, get, patch, post},
};
use tower_http::cors::{Any, CorsLayer};

use crate::app_state::AppState;
use crate::config::AppConfig;
use crate::handlers::{
    admin_cache, admin_dashboard, admin_images, admin_settings, auto_cleanup_cache,
    cache_management_redirect, clear_all_cache, create_folder, decay_heat_scores, delete_folder,
    delete_image, docs_page, get_cache_stats, get_folder_tree, get_image, get_image_info,
    get_stats, get_system_stats, guard_admin, guard_docs, health_check_detailed, home_page,
    list_folders, move_images, query_images_get, query_images_post, rename_folder, serve_asset,
    update_site_config, upload_image,
};
use crate::middleware::{log_requests, request_timeout};

/// 创建应用路由
pub fn create_routes(app_state: AppState, config: &AppConfig) -> Router {
    // API 文档页：受 [site] enable_docs 开关控制
    let docs_routes =
        Router::new()
            .route("/docs", get(docs_page))
            .route_layer(middleware::from_fn_with_state(
                app_state.clone(),
                guard_docs,
            ));

    // 后台控制台：受 [site] enable_admin 开关控制
    let admin_routes = Router::new()
        .route("/admin", get(admin_dashboard))
        .route("/admin/images", get(admin_images))
        .route("/admin/cache", get(admin_cache))
        .route("/admin/settings", get(admin_settings))
        // 旧版缓存管理入口 → 后台缓存模块
        .route("/cache/management", get(cache_management_redirect))
        .route_layer(middleware::from_fn_with_state(
            app_state.clone(),
            guard_admin,
        ));

    let mut app = Router::new()
        // 产品白皮书首页
        .route("/", get(home_page))
        .merge(docs_routes)
        .merge(admin_routes)
        // 静态资源（内嵌）
        .route("/assets/{filename}", get(serve_asset))
        // 健康检查
        .route("/health", get(health_check_detailed))
        .route("/health/detailed", get(health_check_detailed))
        // 系统管理接口
        .route("/api/system/stats", get(get_system_stats))
        // 站点入口开关
        .route("/api/config/site", patch(update_site_config))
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
        // 注入应用状态
        .with_state(app_state.clone())
        // 添加文件大小限制中间件
        .layer(DefaultBodyLimit::max(
            config.storage.max_file_size.as_bytes() as usize,
        ))
        // 添加请求超时中间件
        .layer(middleware::from_fn_with_state(
            app_state.clone(),
            request_timeout,
        ))
        // 添加自定义请求日志中间件
        .layer(middleware::from_fn(log_requests));

    // 添加CORS中间件（如果启用）
    if config.server.enable_cors {
        let cors = CorsLayer::new()
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::DELETE,
                Method::PATCH,
                Method::PUT,
            ])
            .allow_headers(Any)
            .allow_origin(Any);

        app = app.layer(cors);
    }

    app
}
