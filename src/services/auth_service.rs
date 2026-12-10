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

/// 对外访问地址
///
/// 重置链接必须是绝对地址：邮件客户端不会把 `/admin/...` 这类相对路径
/// 识别成可点击链接，用户收到也打不开。不采信请求 Host 头——它可以被
/// 伪造，链接一旦指向攻击者域名，令牌就会随点击泄露。
fn public_base_url(config: &AppConfig) -> Result<String, AppError> {
    let base = config.auth.public_base_url.trim().trim_end_matches('/');
    let valid_scheme = ["http://", "https://"]
        .iter()
        .any(|scheme| base.starts_with(scheme) && base.len() > scheme.len());

    if !valid_scheme {
        return Err(AppError::with_detail(
            ErrorCode::MailDeliveryFailed,
            "未配置有效的对外访问地址 HOPERS_AUTH__PUBLIC_BASE_URL（需以 http:// 或 https:// 开头）",
        ));
    }
    Ok(base.to_string())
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

    // 配置校验放在生成令牌之前：地址不合法就不写一条永远用不上的令牌
    let base = public_base_url(config)?;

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
    let reset_url = format!("{}/admin/reset-password?token={}", base, token);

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
/// 账号已存在时按配置同步邮箱：邮箱是找回密码的依据，改了配置重启就该生效。
/// 初始密码是强随机值，只在本次创建的启动日志里输出一次。
/// 配置里的邮箱为空时不覆盖已有地址，避免把能用来找回密码的邮箱清掉。
pub async fn ensure_admin_account(
    db: &DatabaseConnection,
    config: &AppConfig,
) -> Result<(), AppError> {
    let existing = user::Entity::find()
        .filter(user::Column::Username.eq(&config.auth.admin_username))
        .one(db)
        .await
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("查询账号失败: {}", e)))?;

    if let Some(account) = existing {
        // 只在配置有值且与库中不同时写库：相同值不写，避免每次重启都更新 updated_at。
        // 配置是邮箱的唯一权威来源，手工改库的地址会在下次启动被配置覆盖。
        let configured = config.auth.admin_email.trim();
        if !configured.is_empty() && account.email.trim() != configured {
            let mut model = user::ActiveModel::from(account);
            model.email = Set(configured.to_string());
            model.updated_at = Set(Utc::now());
            model.update(db).await.map_err(|e| {
                AppError::with_detail(ErrorCode::Internal, format!("更新管理员邮箱失败: {}", e))
            })?;
            info!("已将管理员邮箱同步为配置值: {}", configured);
        }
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
    use sea_orm_migration::MigratorTrait;

    /// 重置链接的对外地址必须是绝对地址
    ///
    /// 相对路径在邮件里既打不开也点不了；伪造的 Host 头不能作为地址来源。
    #[test]
    fn public_base_url_requires_absolute_address() {
        let mut config = AppConfig::default();

        config.auth.public_base_url = String::new();
        assert!(public_base_url(&config).is_err());

        config.auth.public_base_url = "localhost:3000".to_string();
        assert!(public_base_url(&config).is_err());

        config.auth.public_base_url = "https://".to_string();
        assert!(public_base_url(&config).is_err());

        config.auth.public_base_url = " https://example.com/ ".to_string();
        assert_eq!(public_base_url(&config).unwrap(), "https://example.com");
    }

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

    /// 在内存 SQLite 上建库并跑完迁移
    async fn migrated_connection() -> DatabaseConnection {
        let db = sea_orm::Database::connect("sqlite::memory:")
            .await
            .expect("连接内存数据库失败");
        crate::migrations::Migrator::up(&db, None)
            .await
            .expect("执行迁移失败");
        db
    }

    /// 构造一份只改了管理员邮箱的配置
    fn config_with_admin_email(email: &str) -> AppConfig {
        let mut config = AppConfig::default();
        config.auth.admin_email = email.to_string();
        config
    }

    /// 账号已存在但邮箱为空时，补上配置里的管理员邮箱
    ///
    /// 运维常先起服务、后补邮箱；不补的话找回密码按邮箱查账号，
    /// 永远查不到这个账号。
    #[tokio::test]
    async fn fills_missing_email_on_existing_account() {
        let db = migrated_connection().await;
        let config = config_with_admin_email("");

        ensure_admin_account(&db, &config)
            .await
            .expect("创建管理员失败");

        let account = user::Entity::find()
            .one(&db)
            .await
            .expect("查询账号失败")
            .expect("账号不存在");
        assert!(account.email.is_empty(), "初次创建时邮箱应为空");

        // 运维补上邮箱后重启
        let config = config_with_admin_email("admin@example.com");
        ensure_admin_account(&db, &config)
            .await
            .expect("补写邮箱失败");

        let account = user::Entity::find()
            .one(&db)
            .await
            .expect("查询账号失败")
            .expect("账号不存在");
        assert_eq!(account.email, "admin@example.com");
    }

    /// 配置里的邮箱变了，重启后同步到已有账号
    ///
    /// 邮箱是找回密码的匹配依据，配置改了不同步就会一直按旧地址发信，
    /// 用户用新地址找回时只会拿到「账号不存在」。
    #[tokio::test]
    async fn syncs_email_when_config_changes() {
        let db = migrated_connection().await;

        ensure_admin_account(&db, &config_with_admin_email("first@example.com"))
            .await
            .expect("创建管理员失败");

        ensure_admin_account(&db, &config_with_admin_email("second@example.com"))
            .await
            .expect("同步邮箱失败");

        let account = user::Entity::find()
            .one(&db)
            .await
            .expect("查询账号失败")
            .expect("账号不存在");
        assert_eq!(account.email, "second@example.com");
    }

    /// 配置邮箱留空时不覆盖已有地址
    ///
    /// 没填配置不代表要把能用来找回密码的邮箱清掉。
    #[tokio::test]
    async fn keeps_email_when_config_is_empty() {
        let db = migrated_connection().await;

        ensure_admin_account(&db, &config_with_admin_email("first@example.com"))
            .await
            .expect("创建管理员失败");

        ensure_admin_account(&db, &config_with_admin_email("  "))
            .await
            .expect("空配置不应报错");

        let account = user::Entity::find()
            .one(&db)
            .await
            .expect("查询账号失败")
            .expect("账号不存在");
        assert_eq!(account.email, "first@example.com");
    }

    /// 重复启动不会重复创建账号，也不会重新生成密码
    #[tokio::test]
    async fn is_idempotent_across_restarts() {
        let db = migrated_connection().await;
        let config = config_with_admin_email("admin@example.com");

        ensure_admin_account(&db, &config)
            .await
            .expect("创建管理员失败");

        let first = user::Entity::find()
            .one(&db)
            .await
            .expect("查询账号失败")
            .expect("账号不存在");

        ensure_admin_account(&db, &config)
            .await
            .expect("再次创建管理员失败");

        let all = user::Entity::find().all(&db).await.expect("查询账号失败");
        assert_eq!(all.len(), 1, "重复启动不应重复创建账号");

        let second = all.into_iter().next().expect("账号不存在");
        assert_eq!(
            first.password_hash, second.password_hash,
            "重复启动不应重新生成密码"
        );
    }
}
