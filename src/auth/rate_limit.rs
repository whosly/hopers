//! 限频与账号锁定
//!
//! 两类防护：
//!   1. 限频：滑动窗口内同一维度（账号或 IP）请求超阈值即拒绝。
//!      用于验证码发送、登录尝试等接口，防止暴力尝试与邮件轰炸。
//!   2. 账号锁定：连续登录失败达到阈值后锁定一段时间，
//!      防止针对单个账号的撞库。
//!
//! 限频状态放在内存里：进程重启即清空，符合「限频是短期防护」的定位。
//! 账号锁定状态存在数据库：重启不能绕过锁定。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};

use crate::entities::user;
use crate::utils::{AppError, ErrorCode};

/// 限频记录
#[derive(Default)]
struct RateRecord {
    /// 窗口内的请求时间戳
    hits: Vec<Instant>,
}

/// 内存限频器
#[derive(Default)]
pub struct RateLimiter {
    /// 维度键 → 记录
    records: Mutex<HashMap<String, RateRecord>>,
}

impl RateLimiter {
    /// 记一次请求，超阈值返回错误
    ///
    /// `dimension` 用于区分不同用途，如 `captcha:email`、`login:ip`，
    /// 避免验证码与登录互相影响。
    pub fn check(
        &self,
        dimension: &str,
        key: &str,
        limit: usize,
        window_seconds: u64,
    ) -> Result<(), AppError> {
        let full_key = format!("{}:{}", dimension, key);
        let now = Instant::now();
        let window = Duration::from_secs(window_seconds);
        let mut records = self.records.lock().unwrap_or_else(|e| e.into_inner());

        let record = records.entry(full_key).or_default();

        // 剔除窗口外的记录
        record.hits.retain(|t| now.duration_since(*t) < window);

        if record.hits.len() >= limit {
            return Err(AppError::business(ErrorCode::TooManyRequests));
        }

        record.hits.push(now);

        // 清理长时间不用的键，避免内存无限增长
        if records.len() > 1024 {
            let stale: Vec<String> = records
                .iter()
                .filter(|(_, r)| r.hits.iter().all(|t| now.duration_since(*t) >= window))
                .map(|(k, _)| k.clone())
                .collect();
            for key in stale {
                records.remove(&key);
            }
        }

        Ok(())
    }

    /// 清除某维度的记录
    pub fn reset(&self, dimension: &str, key: &str) {
        let full_key = format!("{}:{}", dimension, key);
        let mut records = self.records.lock().unwrap_or_else(|e| e.into_inner());
        records.remove(&full_key);
    }
}

/// 全局限频器
static RATE_LIMITER: OnceLock<RateLimiter> = OnceLock::new();

/// 取全局限频器
pub fn limiter() -> &'static RateLimiter {
    RATE_LIMITER.get_or_init(RateLimiter::default)
}

/// 检查账号是否被锁定
///
/// 锁定到期自动解除，不额外写库。
pub async fn ensure_not_locked(
    db: &DatabaseConnection,
    username: &str,
) -> Result<user::Model, AppError> {
    let user = user::Entity::find()
        .filter(user::Column::Username.eq(username))
        .one(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("查询账号失败: {}", e)))?;

    let user = match user {
        Some(u) => u,
        // 账号不存在与密码错误返回同一个提示，避免暴露账号是否存在
        None => return Err(AppError::business(ErrorCode::InvalidCredentials)),
    };

    if user.is_locked(Utc::now()) {
        return Err(AppError::with_detail(
            ErrorCode::AccountLocked,
            format!(
                "账号锁定至 {}",
                locked_until(&user)
                    .map(|t| t.to_rfc3339())
                    .unwrap_or_default()
            ),
        ));
    }

    // 停用与锁定是两回事：停用是账号状态，不是临时限制
    if !user.is_active() {
        return Err(AppError::business(ErrorCode::Forbidden));
    }
    Ok(user)
}

/// 记录一次登录失败
///
/// 达到阈值即锁定账号。
pub async fn record_failure(
    db: &DatabaseConnection,
    user: &user::Model,
    config: &crate::config::AppConfig,
) -> Result<(), AppError> {
    let attempts = user.failed_attempts + 1;
    let now = Utc::now();

    let mut model = user::ActiveModel::from(user.clone());
    model.failed_attempts = Set(attempts);
    model.updated_at = Set(now);

    if attempts >= config.auth.max_failed_attempts {
        model.locked_until = Set(Some(
            now + ChronoDuration::minutes(config.auth.lock_minutes),
        ));
        // 锁定后把失败计数清零，锁定解除后重新计数
        model.failed_attempts = Set(0);
    }

    model.update(db).await.map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("记录登录失败次数失败: {}", e))
    })?;

    Ok(())
}

/// 登录成功后重置失败计数
pub async fn record_success(
    db: &DatabaseConnection,
    user: &user::Model,
    _config: &crate::config::AppConfig,
) -> Result<(), AppError> {
    let mut model = user::ActiveModel::from(user.clone());
    model.failed_attempts = Set(0);
    model.locked_until = Set(None);
    model.last_login_at = Set(Some(Utc::now()));
    model.updated_at = Set(Utc::now());

    model.update(db).await.map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("更新登录状态失败: {}", e))
    })?;

    Ok(())
}

/// 账号锁定截止时间，供前端展示
pub fn locked_until(user: &user::Model) -> Option<DateTime<Utc>> {
    user.locked_until
}

/// 登录成功后清除该账号的限频记录
///
/// 账号维度与 IP 维度都清：
/// 登录成功说明这两次尝试是同一个人，手工输错密码不应该继续占用限频额度。
pub fn clear_login_limits(username: &str, ip: &str) {
    limiter().reset("login:account", username);
    limiter().reset("login:ip", ip);
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: u64 = 60;

    #[test]
    fn allows_up_to_limit() {
        let limiter = RateLimiter::default();
        assert!(limiter.check("test", "key", 3, WINDOW).is_ok());
        assert!(limiter.check("test", "key", 3, WINDOW).is_ok());
        assert!(limiter.check("test", "key", 3, WINDOW).is_ok());
    }

    #[test]
    fn rejects_beyond_limit() {
        let limiter = RateLimiter::default();
        for _ in 0..3 {
            limiter.check("test", "key", 3, WINDOW).unwrap();
        }
        let result = limiter.check("test", "key", 3, WINDOW);
        assert!(matches!(
            result,
            Err(AppError::Business(ErrorCode::TooManyRequests))
        ));
    }

    #[test]
    fn dimensions_are_independent() {
        let limiter = RateLimiter::default();
        for _ in 0..3 {
            limiter.check("captcha", "key", 3, WINDOW).unwrap();
        }
        // 不同维度不互相影响
        assert!(limiter.check("login", "key", 3, WINDOW).is_ok());
    }

    #[test]
    fn keys_are_independent() {
        let limiter = RateLimiter::default();
        for _ in 0..3 {
            limiter.check("test", "key1", 3, WINDOW).unwrap();
        }
        assert!(limiter.check("test", "key2", 3, WINDOW).is_ok());
    }

    #[test]
    fn reset_clears_the_record() {
        let limiter = RateLimiter::default();
        for _ in 0..3 {
            limiter.check("test", "key", 3, WINDOW).unwrap();
        }
        limiter.reset("test", "key");
        assert!(limiter.check("test", "key", 3, WINDOW).is_ok());
    }
}
