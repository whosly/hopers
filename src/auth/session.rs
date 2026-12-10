//! 会话签发与校验
//!
//! 会话令牌是 32 字节随机数，客户端通过 HttpOnly Cookie 携带。
//! 服务端只存令牌哈希：数据库泄露时拿不到可直接使用的凭据。
//!
//! Cookie 属性：
//!   HttpOnly：脚本读不到，XSS 拿不走会话
//!   SameSite=Lax：跨站请求不携带，避免 CSRF
//!   Secure：HTTPS 下才发送（本地 HTTP 调试时不设）

use axum::http::{HeaderMap, header};
use chrono::{DateTime, Duration, Utc};
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};

use crate::entities::{session, user};
use crate::utils::{AppError, ErrorCode};

/// 会话 Cookie 名称
pub const SESSION_COOKIE: &str = "hopers_session";

/// 从 Cookie 头取会话令牌
///
/// 守卫与认证处理器共用这一份解析规则：
/// 两处各写一套，口径迟早会不一致，导致守卫判定与登录判定对不上。
pub fn extract_session_token(headers: &HeaderMap) -> Option<String> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    let prefix = format!("{}=", SESSION_COOKIE);

    for part in cookie.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix(&prefix)
            && !value.is_empty()
        {
            return Some(value.to_string());
        }
    }

    None
}

/// 会话有效期
pub const SESSION_TTL_HOURS: i64 = 12;

/// 令牌字节数
const TOKEN_BYTES: usize = 32;

/// 签发的会话
#[derive(Debug, Clone)]
pub struct IssuedSession {
    /// 会话令牌明文，只在签发时返回一次
    pub token: String,
    /// 过期时间
    pub expires_at: DateTime<Utc>,
}

/// 生成会话令牌
///
/// 用操作系统随机源（`OsRng`），不用普通伪随机：
/// 令牌可被猜到就等同于没有会话。
pub fn generate_token() -> Result<String, AppError> {
    use base64::Engine;
    use rand::TryRngCore;

    let mut bytes = [0u8; TOKEN_BYTES];
    // 操作系统熵源不可用时不能退化成弱随机：直接失败
    rand::rngs::OsRng.try_fill_bytes(&mut bytes).map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("生成会话令牌失败: {}", e))
    })?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

/// 计算令牌哈希
pub fn hash_token(token: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(token.as_bytes());
    hex::encode(digest)
}

/// 签发会话并落库
pub async fn issue(
    db: &DatabaseConnection,
    user_id: i32,
    client_ip: &str,
    user_agent: &str,
) -> Result<IssuedSession, AppError> {
    let token = generate_token()?;
    let token_hash = hash_token(&token);
    let now = Utc::now();
    let expires_at = now + Duration::hours(SESSION_TTL_HOURS);

    let model = session::ActiveModel {
        user_id: Set(user_id),
        token_hash: Set(token_hash),
        client_ip: Set(client_ip.to_string()),
        user_agent: Set(user_agent.chars().take(255).collect()),
        created_at: Set(now),
        expires_at: Set(expires_at),
        ..Default::default()
    };

    model
        .insert(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("创建会话失败: {}", e)))?;

    Ok(IssuedSession { token, expires_at })
}

/// 按令牌查会话与账号
///
/// 返回账号本身，调用方不用再查一次用户表：
/// 令牌校验必须连带确认账号仍然可用（未被停用），这一步本来就要读账号。
///
/// 过期会话直接返回未登录，不做清理：
/// 清理交给定期任务，避免每次请求都写库。
pub async fn resolve(db: &DatabaseConnection, token: &str) -> Result<user::Model, AppError> {
    let token_hash = hash_token(token);
    let now = Utc::now();

    let session = session::Entity::find()
        .filter(session::Column::TokenHash.eq(token_hash))
        .one(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("查询会话失败: {}", e)))?;

    let session = match session {
        Some(s) if !s.is_expired(now) => s,
        _ => return Err(AppError::business(ErrorCode::Unauthorized)),
    };

    let user = user::Entity::find_by_id(session.user_id)
        .one(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("查询账号失败: {}", e)))?;

    match user {
        Some(u) if u.is_active() => Ok(u),
        _ => Err(AppError::business(ErrorCode::Unauthorized)),
    }
}

/// 注销会话
pub async fn revoke(db: &DatabaseConnection, token: &str) -> Result<(), AppError> {
    let token_hash = hash_token(token);

    session::Entity::delete_many()
        .filter(session::Column::TokenHash.eq(token_hash))
        .exec(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("注销会话失败: {}", e)))?;

    Ok(())
}

/// 注销账号的全部会话
///
/// 改密码或停用账号时调用：旧令牌立即失效。
pub async fn revoke_all_for_user(db: &DatabaseConnection, user_id: i32) -> Result<(), AppError> {
    session::Entity::delete_many()
        .filter(session::Column::UserId.eq(user_id))
        .exec(db)
        .await
        .map_err(|e| {
            AppError::with_detail(ErrorCode::Internal, format!("清理账号会话失败: {}", e))
        })?;

    Ok(())
}

/// 清理过期会话
pub async fn purge_expired(db: &DatabaseConnection) -> Result<u64, AppError> {
    let result = session::Entity::delete_many()
        .filter(session::Column::ExpiresAt.lt(Utc::now()))
        .exec(db)
        .await
        .map_err(|e| {
            AppError::with_detail(ErrorCode::Internal, format!("清理过期会话失败: {}", e))
        })?;

    Ok(result.rows_affected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_unique_and_long() {
        let first = generate_token().expect("生成令牌失败");
        let second = generate_token().expect("生成令牌失败");
        assert_ne!(first, second);
        // 32 字节 base64url 编码后约 43 字符
        assert!(first.len() >= 40);
    }

    #[test]
    fn token_hash_is_stable() {
        let token = generate_token().expect("生成令牌失败");
        assert_eq!(hash_token(&token), hash_token(&token));
        assert_ne!(
            hash_token(&token),
            hash_token(&generate_token().expect("生成令牌失败"))
        );
    }

    #[test]
    fn hash_is_not_the_token_itself() {
        let token = generate_token().expect("生成令牌失败");
        assert_ne!(hash_token(&token), token);
    }
}
