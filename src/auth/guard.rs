//! 后台访问守卫
//!
//! 后台控制台的页面与接口必须先有有效会话、且持有对应权限点才能访问。
//! 没有这一步，登录功能只是页面上多一个表单，任何人都能直接调后台接口。
//!
//! 守卫只覆盖后台资源。图床的对外能力（上传、读图、公开查询）不在守卫范围内：
//! 那是产品对外的契约，不能因为加了登录就断掉。受保护路由清单见 `permissions`。
//!
//! 未登录时的响应按资源类型区分：
//!   页面 → 302 跳登录页，浏览器直接看到；
//!   接口 → 401 JSON，调用方据此判断要重新登录。
//!
//! 身份只认服务端会话：令牌从 Cookie 读，不信任任何请求头携带的身份标识。

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
};

use crate::app_state::AppState;
use crate::auth::{permissions, session};
use crate::utils::{AppError, ErrorCode};

/// 登录页路径
pub const LOGIN_PATH: &str = "/admin/login";

/// 校验会话并返回账号
///
/// 令牌过期、账号被停用都算无效。
pub async fn resolve_account(
    state: &AppState,
    token: &str,
) -> Result<crate::entities::UserModel, AppError> {
    let db = state.db_pool().get_connection();
    session::resolve(db.as_ref(), token).await
}

/// 后台守卫中间件
///
/// 挂在需要登录的路由上：会话有效且持有该路由要求的权限点才放行。
/// 公开路径（不在受保护清单里）直接放行。
pub async fn require_admin(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();

    let Some(point) = permissions::required_point(path) else {
        return next.run(request).await;
    };

    let token = session::extract_session_token(request.headers());

    let account = match &token {
        Some(token) => resolve_account(&state, token).await.ok(),
        None => None,
    };

    let Some(account) = account else {
        return unauthorized_response(path);
    };

    // 权限点多值是 OR 语义：持有该路由要求的权限点即放行
    if !permissions::points_for_role(&account.role).contains(&point) {
        return AppError::business(ErrorCode::Forbidden).into_response();
    }

    next.run(request).await
}

/// 未登录响应
///
/// 页面请求重定向到登录页，接口请求返回 401。
/// 用路径前缀区分：`/admin` 开头的是控制台页面，其余是接口。
fn unauthorized_response(path: &str) -> Response {
    if is_admin_page(path) {
        return Redirect::to(LOGIN_PATH).into_response();
    }

    AppError::business(ErrorCode::Unauthorized).into_response()
}

/// 是否是后台页面路径
fn is_admin_page(path: &str) -> bool {
    path.starts_with("/admin")
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, StatusCode, header};

    #[test]
    fn extracts_token_from_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            "other=1; hopers_session=abc123; more=2".parse().unwrap(),
        );
        assert_eq!(
            session::extract_session_token(&headers),
            Some("abc123".to_string())
        );
    }

    #[test]
    fn returns_none_without_cookie() {
        assert_eq!(session::extract_session_token(&HeaderMap::new()), None);
    }

    #[test]
    fn admin_pages_redirect_to_login() {
        for path in ["/admin", "/admin/images", "/admin/monitor"] {
            let response = unauthorized_response(path);
            assert_eq!(
                response.status(),
                StatusCode::SEE_OTHER,
                "页面应重定向: {}",
                path
            );
            assert_eq!(
                response.headers().get(header::LOCATION).unwrap(),
                LOGIN_PATH,
                "重定向目标不正确: {}",
                path
            );
        }
    }

    #[test]
    fn api_returns_unauthorized() {
        for path in ["/api/monitor/system", "/api/cache/clear"] {
            let response = unauthorized_response(path);
            assert_eq!(
                response.status(),
                StatusCode::UNAUTHORIZED,
                "接口应返回 401: {}",
                path
            );
        }
    }
}
