//! 认证处理器
//!
//! 负责登录、退出、验证码、找回密码、重置密码、修改密码与当前账号信息。
//! 业务规则在 `auth_service` 里，这里只做参数解析与响应拼装。

use axum::{
    Json, Router,
    extract::{ConnectInfo, FromRequestParts, State},
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};

use crate::app_state::AppState;
use crate::auth::captcha;
use crate::auth::client_ip::{self, TrustedProxies};
use crate::auth::permissions;
use crate::auth::session::{self, SESSION_COOKIE, SESSION_TTL_HOURS};
use crate::config::AppConfig;
use crate::services::auth_service::{self, ClientContext};
use crate::utils::{AppError, ErrorCode};

/// 直连地址提取器
///
/// `ConnectInfo` 只在服务端启用了 `into_make_service_with_connect_info` 时才有值，
/// 所以这里取可选值：拿不到就退回到「未知来源」，
/// 此时转发头不会被采信。
pub(crate) struct DirectAddr(Option<IpAddr>);

impl<S> FromRequestParts<S> for DirectAddr
where
    S: Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let addr = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|info| info.0.ip());
        Ok(Self(addr))
    }
}

/// 登录请求
#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    /// 登录名
    pub username: String,
    /// 密码明文
    pub password: String,
    /// 验证码标识
    pub captcha_id: String,
    /// 验证码答案
    pub captcha_answer: String,
}

/// 找回密码请求
#[derive(Debug, Deserialize)]
pub struct ForgotPasswordRequest {
    /// 注册邮箱
    pub email: String,
}

/// 重置密码请求
#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    /// 重置令牌
    pub token: String,
    /// 新密码
    pub new_password: String,
}

/// 修改密码请求
#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    /// 当前密码
    pub current_password: String,
    /// 新密码
    pub new_password: String,
}

/// 账号信息响应
#[derive(Debug, Serialize)]
pub struct AccountInfo {
    /// 账号 ID
    pub id: i32,
    /// 登录名
    pub username: String,
    /// 邮箱
    pub email: String,
    /// 角色标识
    pub role: String,
    /// 账号状态
    pub status: String,
    /// 最近登录时间
    pub last_login_at: Option<String>,
    /// 创建时间
    pub created_at: String,
    /// 持有的权限点
    ///
    /// 前端按这些权限点控制菜单与按钮的显隐。
    /// 前端显隐只是展示层，真正的拦截在服务端守卫。
    pub permissions: Vec<String>,
    /// 持有的权限点所属模块
    ///
    /// 菜单按模块绑定：拥有该模块任意一个权限点即显示该菜单。
    pub modules: Vec<String>,
}

/// 通用响应
#[derive(Debug, Serialize)]
pub struct SimpleResponse {
    /// 是否成功
    pub success: bool,
    /// 提示消息
    pub message: String,
}

/// 取客户端上下文
///
/// 客户端 IP 走统一解析器：只有直连地址属于可信代理网段时才采信转发头，
/// 防止伪造 `X-Forwarded-For` 绕过限频。
fn client_context(headers: &HeaderMap, direct: DirectAddr, config: &AppConfig) -> ClientContext {
    let trusted = TrustedProxies::from_spec(&config.auth.trusted_proxies);

    // 拿不到直连地址时不采信任何转发头
    let direct = match direct.0 {
        Some(addr) => addr,
        None => {
            return ClientContext {
                ip: "0.0.0.0".to_string(),
                user_agent: extract_user_agent(headers),
            };
        }
    };

    let ip = client_ip::client_ip(direct, headers, &trusted).to_string();

    ClientContext {
        ip,
        user_agent: extract_user_agent(headers),
    }
}

/// 取浏览器标识
fn extract_user_agent(headers: &HeaderMap) -> String {
    headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .chars()
        .take(255)
        .collect()
}

/// 会话 Cookie
///
/// `HttpOnly` 让脚本读不到令牌，`SameSite=Lax` 挡跨站请求。
fn build_session_cookie(token: &str, max_age_seconds: i64) -> header::HeaderValue {
    let cookie = format!(
        "{}={}; Path=/; Max-Age={}; HttpOnly; SameSite=Lax",
        SESSION_COOKIE, token, max_age_seconds
    );
    header::HeaderValue::from_str(&cookie).unwrap_or_else(|_| {
        header::HeaderValue::from_static(
            "hopers_session=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax",
        )
    })
}

/// 清除会话 Cookie
fn clear_session_cookie() -> header::HeaderValue {
    header::HeaderValue::from_static("hopers_session=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax")
}

/// 生成图形验证码
///
/// 返回验证码标识与图片 base64。答案只存服务端哈希。
pub async fn generate_captcha(State(_state): State<AppState>) -> Json<serde_json::Value> {
    let captcha = captcha::generate();
    captcha::store_answer(&captcha.id, &captcha.answer_hash);

    Json(json!({
        "success": true,
        "message": "验证码已生成",
        "data": {
            "captcha_id": captcha.id,
            "image": captcha.image_base64,
        }
    }))
}

/// 登录
pub async fn login(
    State(state): State<AppState>,
    direct: DirectAddr,
    headers: HeaderMap,
    Json(request): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let client = client_context(&headers, direct, state.config());

    let outcome = auth_service::login(
        state.db_pool().get_connection().as_ref(),
        state.config(),
        &request.username,
        &request.password,
        &request.captcha_id,
        &request.captcha_answer,
        &client,
    )
    .await?;

    let max_age = SESSION_TTL_HOURS * 3600;
    let cookie = build_session_cookie(&outcome.token, max_age);

    let mut response = Json(json!({
        "success": true,
        "message": "登录成功",
        "data": {
            "user_id": outcome.user_id,
            "username": outcome.username,
            "role": outcome.role,
            "expires_at": outcome.expires_at.to_rfc3339(),
        }
    }))
    .into_response();

    response.headers_mut().insert(header::SET_COOKIE, cookie);

    Ok(response)
}

/// 退出登录
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(token) = session::extract_session_token(&headers) {
        auth_service::logout(state.db_pool().get_connection().as_ref(), &token).await?;
    }

    let mut response = Json(SimpleResponse {
        success: true,
        message: "已退出登录".to_string(),
    })
    .into_response();

    response
        .headers_mut()
        .insert(header::SET_COOKIE, clear_session_cookie());

    Ok(response)
}

/// 查询当前登录账号信息
pub async fn current_account(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let token = session::extract_session_token(&headers)
        .ok_or_else(|| AppError::business(ErrorCode::Unauthorized))?;

    let account =
        auth_service::current_user(state.db_pool().get_connection().as_ref(), &token).await?;

    let permissions = permissions::points_for_role(&account.role);

    // 模块列表去重：一个模块下多个权限点只算一次
    let mut modules: Vec<String> = permissions
        .iter()
        .map(|point| permissions::module_of(point).to_string())
        .collect();
    modules.sort();
    modules.dedup();

    Ok(Json(json!({
        "success": true,
        "message": "获取账号信息成功",
        "data": AccountInfo {
            id: account.id,
            username: account.username,
            email: account.email,
            role: account.role,
            status: account.status,
            last_login_at: account.last_login_at.map(|t| t.to_rfc3339()),
            created_at: account.created_at.to_rfc3339(),
            permissions: permissions.iter().map(|p| p.to_string()).collect(),
            modules,
        }
    })))
}

/// 发起找回密码
///
/// 邮箱不存在时返回账号不存在，让用户知道该邮箱没有注册。
pub async fn forgot_password(
    State(state): State<AppState>,
    direct: DirectAddr,
    headers: HeaderMap,
    Json(request): Json<ForgotPasswordRequest>,
) -> Result<Json<SimpleResponse>, AppError> {
    let client = client_context(&headers, direct, state.config());

    auth_service::request_password_reset(
        state.db_pool().get_connection().as_ref(),
        state.config(),
        &request.email,
        &client,
    )
    .await?;

    Ok(Json(SimpleResponse {
        success: true,
        message: "重置链接已发送至该邮箱，请查收".to_string(),
    }))
}

/// 重置密码
pub async fn reset_password(
    State(state): State<AppState>,
    Json(request): Json<ResetPasswordRequest>,
) -> Result<Json<SimpleResponse>, AppError> {
    auth_service::reset_password(
        state.db_pool().get_connection().as_ref(),
        state.config(),
        &request.token,
        &request.new_password,
    )
    .await?;

    Ok(Json(SimpleResponse {
        success: true,
        message: "密码已重置，请使用新密码登录".to_string(),
    }))
}

/// 修改密码
pub async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ChangePasswordRequest>,
) -> Result<Response, AppError> {
    let token = session::extract_session_token(&headers)
        .ok_or_else(|| AppError::business(ErrorCode::Unauthorized))?;

    let account =
        auth_service::current_user(state.db_pool().get_connection().as_ref(), &token).await?;

    auth_service::change_password(
        state.db_pool().get_connection().as_ref(),
        state.config(),
        account.id,
        &request.current_password,
        &request.new_password,
    )
    .await?;

    // 改完密码旧会话全部失效，当前会话也要清掉
    let mut response = Json(SimpleResponse {
        success: true,
        message: "密码已修改，请重新登录".to_string(),
    })
    .into_response();

    response
        .headers_mut()
        .insert(header::SET_COOKIE, clear_session_cookie());

    Ok(response)
}

/// 认证接口路由
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/captcha", axum::routing::get(generate_captcha))
        .route("/login", axum::routing::post(login))
        .route("/logout", axum::routing::post(logout))
        .route("/account", axum::routing::get(current_account))
        .route("/password/forgot", axum::routing::post(forgot_password))
        .route("/password/reset", axum::routing::post(reset_password))
        .route("/password/change", axum::routing::post(change_password))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_session_token_from_cookie() {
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
    fn returns_none_when_cookie_missing() {
        let headers = HeaderMap::new();
        assert_eq!(session::extract_session_token(&headers), None);
    }

    #[test]
    fn returns_none_for_empty_token() {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, "hopers_session=".parse().unwrap());
        assert_eq!(session::extract_session_token(&headers), None);
    }

    #[test]
    fn session_cookie_is_http_only() {
        let cookie = build_session_cookie("token-value", 3600);
        let text = cookie.to_str().unwrap();
        assert!(text.contains("HttpOnly"));
        assert!(text.contains("SameSite=Lax"));
        assert!(text.contains("Max-Age=3600"));
    }

    #[test]
    fn clear_cookie_expires_immediately() {
        let text = clear_session_cookie().to_str().unwrap().to_string();
        assert!(text.contains("Max-Age=0"));
    }
}
