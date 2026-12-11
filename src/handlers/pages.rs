//! 页面与静态资源处理器
//!
//! 前端页面位于项目根目录的 `web/` 下，通过 `include_str!` 在编译期内嵌，
//! 因此运行时无需额外文件系统读取，部署产物保持单文件二进制。
//!
//! 目录约定：
//! - `web/index.html`       → 产品白皮书首页
//! - `web/docs/index.html`  → API 文档
//! - `web/admin/*.html`     → 后台控制台各模块
//! - `web/assets/*`         → 共用样式与脚本

use axum::{
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use std::sync::OnceLock;

use crate::app_state::AppState;

/// 资源版本占位符，渲染页面时替换为内容哈希
const ASSET_VERSION_PLACEHOLDER: &str = "{{ASSET_VERSION}}";

/// 站点开关占位符，渲染页面时替换为开关状态
const SITE_DOCS_PLACEHOLDER: &str = "{{SITE_DOCS}}";
const SITE_ADMIN_PLACEHOLDER: &str = "{{SITE_ADMIN}}";

/// 应用版本占位符，渲染页面时替换为当前构建的版本号
///
/// 版本号取自 Cargo.toml 的 package.version（编译期常量 CARGO_PKG_VERSION），
/// 与镜像标签读的是同一个来源，页面显示的版本不会与实际发布版本脱节。
const APP_VERSION_PLACEHOLDER: &str = "{{APP_VERSION}}";

/// 产品白皮书首页
pub const HOME_HTML: &str = include_str!("../../web/index.html");

/// API 文档页
pub const DOCS_HTML: &str = include_str!("../../web/docs/index.html");

/// 后台总览
pub const ADMIN_DASHBOARD_HTML: &str = include_str!("../../web/admin/index.html");

/// 图片管理
pub const ADMIN_IMAGES_HTML: &str = include_str!("../../web/admin/images.html");

/// 缓存管理
pub const ADMIN_CACHE_HTML: &str = include_str!("../../web/admin/cache.html");

/// 系统设置
pub const ADMIN_SETTINGS_HTML: &str = include_str!("../../web/admin/settings.html");

/// 系统监控
pub const ADMIN_MONITOR_HTML: &str = include_str!("../../web/admin/monitor.html");

/// 账号信息
pub const ADMIN_ACCOUNT_HTML: &str = include_str!("../../web/admin/account.html");

/// 登录页
pub const ADMIN_LOGIN_HTML: &str = include_str!("../../web/admin/login.html");

/// 找回密码页
pub const ADMIN_FORGOT_PASSWORD_HTML: &str = include_str!("../../web/admin/forgot-password.html");

/// 重置密码页
pub const ADMIN_RESET_PASSWORD_HTML: &str = include_str!("../../web/admin/reset-password.html");

/// 设计令牌与基础组件
pub const THEME_CSS: &str = include_str!("../../web/assets/theme.css");

/// 首页样式
pub const HOME_CSS: &str = include_str!("../../web/assets/home.css");

/// 后台样式
pub const ADMIN_CSS: &str = include_str!("../../web/assets/admin.css");

/// 文档页样式
pub const DOCS_CSS: &str = include_str!("../../web/assets/docs.css");

/// 后台脚本
pub const ADMIN_JS: &str = include_str!("../../web/assets/admin.js");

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
            ADMIN_MONITOR_HTML,
            ADMIN_ACCOUNT_HTML,
            ADMIN_LOGIN_HTML,
            ADMIN_FORGOT_PASSWORD_HTML,
            ADMIN_RESET_PASSWORD_HTML,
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
        .replace(APP_VERSION_PLACEHOLDER, env!("CARGO_PKG_VERSION"))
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

/// 系统监控
pub async fn admin_monitor(State(state): State<AppState>) -> Response {
    html(ADMIN_MONITOR_HTML, &state)
}

/// 账号信息
pub async fn admin_account(State(state): State<AppState>) -> Response {
    html(ADMIN_ACCOUNT_HTML, &state)
}

/// 登录页
pub async fn admin_login(State(state): State<AppState>) -> Response {
    html(ADMIN_LOGIN_HTML, &state)
}

/// 找回密码页
pub async fn admin_forgot_password(State(state): State<AppState>) -> Response {
    html(ADMIN_FORGOT_PASSWORD_HTML, &state)
}

/// 重置密码页
pub async fn admin_reset_password(State(state): State<AppState>) -> Response {
    html(ADMIN_RESET_PASSWORD_HTML, &state)
}

/// 旧版缓存管理入口重定向到后台缓存模块
pub async fn cache_management_redirect() -> Response {
    axum::response::Redirect::permanent("/admin/cache").into_response()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 页面里的版本占位符应被替换成 Cargo.toml 的版本号
    ///
    /// 版本号取编译期常量 CARGO_PKG_VERSION，与镜像标签读同一个来源，
    /// 页面显示的版本不会与实际发布版本脱节。
    #[test]
    fn replaces_app_version_placeholder() {
        let rendered = HOME_HTML.replace(APP_VERSION_PLACEHOLDER, env!("CARGO_PKG_VERSION"));
        assert!(
            !rendered.contains(APP_VERSION_PLACEHOLDER),
            "首页不应残留版本占位符"
        );
        assert!(
            rendered.contains(&format!("Compiling hopers v{}", env!("CARGO_PKG_VERSION"))),
            "首页应显示当前版本号"
        );
    }

    /// 后台各页面的版本占位符都应被替换
    #[test]
    fn replaces_version_in_admin_pages() {
        for (name, page) in [
            ("总览", ADMIN_DASHBOARD_HTML),
            ("图片管理", ADMIN_IMAGES_HTML),
            ("缓存管理", ADMIN_CACHE_HTML),
            ("系统设置", ADMIN_SETTINGS_HTML),
            ("系统监控", ADMIN_MONITOR_HTML),
            ("账号信息", ADMIN_ACCOUNT_HTML),
        ] {
            let rendered = page.replace(APP_VERSION_PLACEHOLDER, env!("CARGO_PKG_VERSION"));
            assert!(
                !rendered.contains(APP_VERSION_PLACEHOLDER),
                "{name}页不应残留版本占位符"
            );
        }
    }
}
