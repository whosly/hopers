//! 页面与静态资源处理器
//!
//! 原型文件位于项目根目录的 `prototypes/` 下，通过 `include_str!` 在编译期内嵌，
//! 因此运行时无需额外文件系统读取，部署产物保持单文件二进制。
//!
//! 目录约定：
//! - `prototypes/index.html`      → 产品白皮书首页
//! - `prototypes/docs/index.html` → API 文档
//! - `prototypes/admin/*.html`    → 后台控制台各模块
//! - `prototypes/assets/*`        → 共用样式与脚本

use axum::{
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::OnceLock;

use crate::app_state::AppState;

/// 资源版本占位符，渲染页面时替换为内容哈希
const ASSET_VERSION_PLACEHOLDER: &str = "{{ASSET_VERSION}}";

/// 站点开关占位符，渲染页面时替换为开关状态
const SITE_DOCS_PLACEHOLDER: &str = "{{SITE_DOCS}}";
const SITE_ADMIN_PLACEHOLDER: &str = "{{SITE_ADMIN}}";

/// 产品白皮书首页
pub const HOME_HTML: &str = include_str!("../../prototypes/index.html");

/// API 文档页
pub const DOCS_HTML: &str = include_str!("../../prototypes/docs/index.html");

/// 后台总览
pub const ADMIN_DASHBOARD_HTML: &str = include_str!("../../prototypes/admin/index.html");

/// 图片管理
pub const ADMIN_IMAGES_HTML: &str = include_str!("../../prototypes/admin/images.html");

/// 缓存管理
pub const ADMIN_CACHE_HTML: &str = include_str!("../../prototypes/admin/cache.html");

/// 系统设置
pub const ADMIN_SETTINGS_HTML: &str = include_str!("../../prototypes/admin/settings.html");

/// 设计令牌与基础组件
pub const THEME_CSS: &str = include_str!("../../prototypes/assets/theme.css");

/// 首页样式
pub const HOME_CSS: &str = include_str!("../../prototypes/assets/home.css");

/// 后台样式
pub const ADMIN_CSS: &str = include_str!("../../prototypes/assets/admin.css");

/// 文档页样式
pub const DOCS_CSS: &str = include_str!("../../prototypes/assets/docs.css");

/// 后台脚本
pub const ADMIN_JS: &str = include_str!("../../prototypes/assets/admin.js");

/// 以 HTML 内容类型返回页面
fn html(body: &'static str, state: &AppState) -> Response {
    (
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        )],
        render(body, state),
    )
        .into_response()
}

/// 页面不存在
///
/// 被关闭的入口与真实不存在的路径返回同样的结果，避免暴露内部结构。
fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        )],
        "页面不存在",
    )
        .into_response()
}

/// 资源内容版本号
///
/// 由全部内嵌资源的内容哈希得到：资源一旦变更，版本号随之改变，
/// 页面里的 `?v=` 查询参数随之失效浏览器缓存，避免出现"改了样式不生效"。
fn asset_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        // FNV-1a 64 位哈希：实现简单，且足以区分资源版本
        const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

        let mut hash = FNV_OFFSET;
        for asset in [
            THEME_CSS,
            HOME_CSS,
            ADMIN_CSS,
            DOCS_CSS,
            ADMIN_JS,
            HOME_HTML,
            DOCS_HTML,
            ADMIN_DASHBOARD_HTML,
            ADMIN_IMAGES_HTML,
            ADMIN_CACHE_HTML,
            ADMIN_SETTINGS_HTML,
        ] {
            for byte in asset.as_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        format!("{hash:016x}")
    })
}

/// 替换页面中的资源版本与站点开关占位符
fn render(body: &'static str, state: &AppState) -> String {
    let switches = state.site();
    body.replace(ASSET_VERSION_PLACEHOLDER, asset_version())
        .replace(SITE_DOCS_PLACEHOLDER, flag_value(switches.docs_enabled()))
        .replace(SITE_ADMIN_PLACEHOLDER, flag_value(switches.admin_enabled()))
}

/// 开关状态占位值
fn flag_value(enabled: bool) -> &'static str {
    if enabled { "1" } else { "0" }
}

/// 产品白皮书首页
pub async fn home_page(State(state): State<AppState>) -> Response {
    html(HOME_HTML, &state)
}

/// API 文档页
pub async fn docs_page(State(state): State<AppState>) -> Response {
    html(DOCS_HTML, &state)
}

/// 后台总览
pub async fn admin_dashboard(State(state): State<AppState>) -> Response {
    html(ADMIN_DASHBOARD_HTML, &state)
}

/// 图片管理
pub async fn admin_images(State(state): State<AppState>) -> Response {
    html(ADMIN_IMAGES_HTML, &state)
}

/// 缓存管理
pub async fn admin_cache(State(state): State<AppState>) -> Response {
    html(ADMIN_CACHE_HTML, &state)
}

/// 系统设置
pub async fn admin_settings(State(state): State<AppState>) -> Response {
    html(ADMIN_SETTINGS_HTML, &state)
}

/// 旧版缓存管理入口重定向到后台缓存模块
pub async fn cache_management_redirect() -> Response {
    axum::response::Redirect::permanent("/admin/cache").into_response()
}

/// API 文档页访问守卫
///
/// 文档页关闭后直接拒绝请求：首页入口只是提示，页面本身不可访问。
pub async fn guard_docs(
    State(state): State<AppState>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    if state.site().docs_enabled() {
        next.run(request).await
    } else {
        not_found()
    }
}

/// 后台控制台访问守卫
///
/// 控制台关闭后，控制台相关页面一律拒绝请求。
pub async fn guard_admin(
    State(state): State<AppState>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    if state.site().admin_enabled() {
        next.run(request).await
    } else {
        not_found()
    }
}

/// 静态资源分发
///
/// 仅白名单内嵌资源可被访问，避免任意路径读取。
///
/// 资源 URL 带有内容哈希版本号（`?v=`），版本变化即 URL 变化，
/// 因此可以放心使用长缓存。
pub async fn serve_asset(Path(filename): Path<String>) -> Response {
    let (mime, body): (&'static str, &'static str) = match filename.as_str() {
        "theme.css" => ("text/css; charset=utf-8", THEME_CSS),
        "home.css" => ("text/css; charset=utf-8", HOME_CSS),
        "admin.css" => ("text/css; charset=utf-8", ADMIN_CSS),
        "docs.css" => ("text/css; charset=utf-8", DOCS_CSS),
        "admin.js" => ("text/javascript; charset=utf-8", ADMIN_JS),
        _ => {
            return (
                StatusCode::NOT_FOUND,
                [(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/plain; charset=utf-8"),
                )],
                "资源不存在",
            )
                .into_response();
        }
    };

    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(mime)),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            ),
        ],
        body,
    )
        .into_response()
}
