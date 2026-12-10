//! 认证服务
//!
//! 承载登录、退出、找回密码、重置密码、修改密码的业务编排。
//! 处理器只负责参数解析与响应拼装，业务规则集中在这里，
//! 便于前端与命令行复用同一套逻辑。

use chrono::{Duration as ChronoDuration, Utc};
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use sha2::{Digest, Sha256};
use tracing::{info, warn};

use crate::auth::captcha;
use crate::auth::mail;
use crate::auth::password::{self, PasswordPolicy};
use crate::auth::rate_limit;
use crate::auth::session;
use crate::config::AppConfig;
use crate::entities::{password_reset, user};
use crate::utils::{AppError, ErrorCode};

/// 登录结果
pub struct LoginOutcome {
    /// 会话令牌明文，只在签发时返回一次
    pub token: String,
    /// 会话过期时间
    pub expires_at: chrono::DateTime<Utc>,
    /// 账号 ID
    pub user_id: i32,
    /// 登录名
    pub username: String,
    /// 角色标识
    pub role: String,
}

/// 客户端上下文
///
/// 限频、锁定与审计都用这里的口径取客户端 IP。
pub struct ClientContext {
    /// 客户端 IP
    pub ip: String,
    /// 浏览器标识
    pub user_agent: String,
}

/// 生成密码重置令牌
///
/// 令牌明文只在邮件链接里出现一次，库里只存哈希。
fn generate_reset_token() -> (String, String) {
    let token = captcha::random_token(48);
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    (token, hex::encode(hasher.finalize()))
}

/// 校验验证码
///
/// 校验通过即消费掉该验证码：同一个验证码不能重复使用。
pub fn verify_captcha(captcha_id: &str, answer: &str) -> Result<(), AppError> {
    if captcha_id.is_empty() || answer.is_empty() {
        return Err(AppError::business(ErrorCode::InvalidCaptcha));
    }

    let expected = captcha::take_answer(captcha_id)
        .ok_or_else(|| AppError::business(ErrorCode::InvalidCaptcha))?;

    if !captcha::verify(answer, &expected) {
        return Err(AppError::business(ErrorCode::InvalidCaptcha));
    }

    Ok(())
}

/// 登录
///
/// 校验顺序：验证码 → 限频 → 账号状态 → 密码。
/// 账号不存在与密码错误返回同一提示，避免暴露账号是否存在。
pub async fn login(
    db: &DatabaseConnection,
    config: &AppConfig,
    username: &str,
    password: &str,
    captcha_id: &str,
    captcha_answer: &str,
    client: &ClientContext,
) -> Result<LoginOutcome, AppError> {
    // 验证码先校验：密码错误次数不应消耗在无效验证码上
    verify_captcha(captcha_id, captcha_answer)?;

    // IP 维度限频：挡住针对单机的撞库
    rate_limit::limiter().check(
        "login:ip",
        &client.ip,
        config.auth.login_rate_limit,
        config.auth.login_rate_window_seconds,
    )?;

    // 账号维度限频：挡住针对单账号的撞库
    rate_limit::limiter().check(
        "login:account",
        username,
        config.auth.login_rate_limit,
        config.auth.login_rate_window_seconds,
    )?;

    let account = rate_limit::ensure_not_locked(db, username).await?;

    if !password::verify_password(password, &account.password_hash) {
        rate_limit::record_failure(db, &account, config).await?;
        // 账号不存在与密码错误用同一提示
        return Err(AppError::business(ErrorCode::InvalidCredentials));
    }

    rate_limit::record_success(db, &account, config).await?;

    // 登录成功即解除该账号的限频额度，避免正常用户被自己的误操作挡住
    rate_limit::clear_login_limits(username, &client.ip);

    let issued = session::issue(db, account.id, &client.ip, &client.user_agent).await?;

    info!("账号 {} 登录成功", account.username);

    Ok(LoginOutcome {
        token: issued.token,
        expires_at: issued.expires_at,
        user_id: account.id,
        username: account.username,
        role: account.role,
    })
}

/// 退出登录
pub async fn logout(db: &DatabaseConnection, token: &str) -> Result<(), AppError> {
    session::revoke(db, token).await
}

/// 读取当前登录账号信息
pub async fn current_user(
    db: &DatabaseConnection,
    token: &str,
) -> Result<crate::entities::UserModel, AppError> {
    session::resolve(db, token).await
}

/// 发起找回密码
///
/// 流程：生成重置令牌 → 落库 → 发邮件。
/// 邮件发送失败时不返回成功：用户会以为邮件已收到。
pub async fn request_password_reset(
    db: &DatabaseConnection,
    config: &AppConfig,
    email: &str,
    client: &ClientContext,
) -> Result<(), AppError> {
    // 邮件能力未配置时明确报错，不能让用户干等
    if !config.mail.is_configured() {
        return Err(AppError::with_detail(
            ErrorCode::MailDeliveryFailed,
            "SMTP 未配置，无法发送重置邮件",
        ));
    }

    // 邮箱维度限频：防止邮件轰炸
    rate_limit::limiter().check(
        "reset:email",
        email,
        config.auth.captcha_rate_limit,
        config.auth.captcha_rate_window_seconds,
    )?;

    let account = user::Entity::find()
        .filter(user::Column::Email.eq(email))
        .one(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("查询账号失败: {}", e)))?;

    let account = account.ok_or_else(|| AppError::business(ErrorCode::AccountNotFound))?;

    let (token, token_hash) = generate_reset_token();
    let now = Utc::now();
    let expires_at = now + ChronoDuration::minutes(config.mail.reset_token_ttl_minutes);

    let model = password_reset::ActiveModel {
        user_id: Set(account.id),
        token_hash: Set(token_hash),
        client_ip: Set(client.ip.clone()),
        created_at: Set(now),
        expires_at: Set(expires_at),
        used_at: Set(None),
        ..Default::default()
    };

    model.insert(db).await.map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("创建重置令牌失败: {}", e))
    })?;

    // 重置链接指向前端页面，由前端把令牌交给重置接口
    let base = config.auth.public_base_url.trim();
    let reset_url = format!(
        "{}/admin/reset-password?token={}",
        base.trim_end_matches('/'),
        token
    );

    mail::send_password_reset(
        &config.mail,
        &account.email,
        &account.username,
        &reset_url,
        config.mail.reset_token_ttl_minutes,
    )
    .await?;

    Ok(())
}

/// 重置密码
///
/// 令牌用后即失效；重置成功后清空该账号的全部会话。
pub async fn reset_password(
    db: &DatabaseConnection,
    config: &AppConfig,
    token: &str,
    new_password: &str,
) -> Result<(), AppError> {
    ensure_password_strength(new_password, config)?;

    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    let token_hash = hex::encode(hasher.finalize());

    let record = password_reset::Entity::find()
        .filter(password_reset::Column::TokenHash.eq(token_hash))
        .one(db)
        .await
        .map_err(|e| {
            AppError::with_detail(ErrorCode::Internal, format!("查询重置令牌失败: {}", e))
        })?
        .ok_or_else(|| AppError::business(ErrorCode::InvalidResetToken))?;

    if !record.is_usable(Utc::now()) {
        return Err(AppError::business(ErrorCode::InvalidResetToken));
    }

    let password_hash = password::hash_password(new_password)?;

    let mut user_model = user::ActiveModel {
        password_hash: Set(password_hash),
        failed_attempts: Set(0),
        locked_until: Set(None),
        updated_at: Set(Utc::now()),
        ..Default::default()
    };

    user_model.id = Set(record.user_id);

    user_model
        .update(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("更新密码失败: {}", e)))?;

    // 标记令牌已使用，防止重放
    let user_id = record.user_id;
    let mut reset_model = password_reset::ActiveModel::from(record);
    reset_model.used_at = Set(Some(Utc::now()));
    reset_model.update(db).await.map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("标记令牌失效失败: {}", e))
    })?;

    // 旧会话立即失效
    session::revoke_all_for_user(db, user_id).await?;

    info!("账号 {} 的密码已重置", user_id);

    Ok(())
}

/// 修改密码
///
/// 需要校验当前密码；改完后清空全部会话，用户需要重新登录。
pub async fn change_password(
    db: &DatabaseConnection,
    config: &AppConfig,
    user_id: i32,
    current_password: &str,
    new_password: &str,
) -> Result<(), AppError> {
    ensure_password_strength(new_password, config)?;

    let account = user::Entity::find_by_id(user_id)
        .one(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("查询账号失败: {}", e)))?
        .ok_or_else(|| AppError::business(ErrorCode::Unauthorized))?;

    if !password::verify_password(current_password, &account.password_hash) {
        return Err(AppError::business(ErrorCode::WrongPassword));
    }

    // 新旧密码相同没有意义，直接拒绝
    if password::verify_password(new_password, &account.password_hash) {
        return Err(AppError::with_detail(
            ErrorCode::WeakPassword,
            "新密码不能与当前密码相同",
        ));
    }

    let password_hash = password::hash_password(new_password)?;

    let mut model = user::ActiveModel::from(account);
    model.password_hash = Set(password_hash);
    model.failed_attempts = Set(0);
    model.locked_until = Set(None);
    model.updated_at = Set(Utc::now());

    model
        .update(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("更新密码失败: {}", e)))?;

    // 改密码后旧令牌全部失效
    session::revoke_all_for_user(db, user_id).await?;

    info!("账号 {} 修改了密码", user_id);

    Ok(())
}

/// 校验密码复杂度
fn ensure_password_strength(password: &str, config: &AppConfig) -> Result<(), AppError> {
    let policy = PasswordPolicy {
        min_length: config.auth.password_min_length,
        max_length: config.auth.password_max_length,
    };

    password::ensure_password_strength(password, policy)
}

/// 首次启动时创建初始管理员
///
/// 账号已存在时不做任何事：这是幂等操作，容器重启不会重复创建。
/// 初始密码是强随机值，只在本次创建的启动日志里输出一次。
pub async fn ensure_admin_account(
    db: &DatabaseConnection,
    config: &AppConfig,
) -> Result<(), AppError> {
    let existing = user::Entity::find()
        .filter(user::Column::Username.eq(&config.auth.admin_username))
        .one(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("查询账号失败: {}", e)))?;

    if existing.is_some() {
        return Ok(());
    }

    let initial_password = generate_initial_password()?;
    let password_hash = password::hash_password(&initial_password)?;

    let now = Utc::now();
    let model = user::ActiveModel {
        username: Set(config.auth.admin_username.clone()),
        email: Set(config.auth.admin_email.clone()),
        password_hash: Set(password_hash),
        role: Set("admin".to_string()),
        status: Set(user::status::ACTIVE.to_string()),
        failed_attempts: Set(0),
        locked_until: Set(None),
        last_login_at: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    };

    model.insert(db).await.map_err(|e| {
        AppError::with_detail(ErrorCode::Internal, format!("创建初始管理员失败: {}", e))
    })?;

    // 凭据只在启动日志输出一次：没有默认密码，也不落盘
    warn!(
        "已创建初始管理员账号: {}，初始密码: {}（仅本次显示，请立即登录并修改）",
        config.auth.admin_username, initial_password
    );

    Ok(())
}

/// 生成初始管理员密码
///
/// 组成：大小写字母 + 数字 + 符号，长度 20 位，满足复杂度策略。
fn generate_initial_password() -> Result<String, AppError> {
    use rand::Rng;

    const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const DIGIT: &[u8] = b"23456789";
    const SYMBOL: &[u8] = b"!@#$%^&*-_=+";

    let mut rng = rand::rng();
    let mut password = String::with_capacity(20);

    // 每类字符至少一个，其余位置随机
    for group in [LOWER, UPPER, DIGIT, SYMBOL] {
        let idx = rng.random_range(0..group.len());
        password.push(group[idx] as char);
    }

    const ALL: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!@#$%^&*-_=+";
    while password.chars().count() < 20 {
        let idx = rng.random_range(0..ALL.len());
        password.push(ALL[idx] as char);
    }

    // 打乱顺序：避免固定位置泄露分组特征
    let mut chars: Vec<char> = password.chars().collect();
    for i in (1..chars.len()).rev() {
        let j = rng.random_range(0..=i);
        chars.swap(i, j);
    }

    Ok(chars.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_password_meets_policy() {
        let password = generate_initial_password().expect("生成初始密码失败");
        assert_eq!(password.chars().count(), 20);

        let validation = password::validate_password(&password, PasswordPolicy::default());
        assert!(validation.valid, "初始密码应满足复杂度策略");
    }

    #[test]
    fn initial_passwords_differ() {
        let first = generate_initial_password().expect("生成初始密码失败");
        let second = generate_initial_password().expect("生成初始密码失败");
        assert_ne!(first, second);
    }

    #[test]
    fn reset_token_hash_differs_from_token() {
        let (token, hash) = generate_reset_token();
        assert_ne!(token, hash);
        assert_eq!(hash.len(), 64);
    }
}
