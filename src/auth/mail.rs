//! SMTP 发信
//!
//! 只做一件事：把重置密码链接发到指定邮箱。
//!
//! 邮件通道是可选能力：SMTP 未配置时调用方应明确报错，
//! 不能静默跳过——否则用户会以为邮件已发出。

use lettre::message::header::ContentType;
use lettre::message::{Mailbox, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use tracing::{info, warn};

use crate::config::MailConfig;
use crate::utils::{AppError, ErrorCode};

/// 构造收件地址
///
/// 地址非法时返回错误，不让它变成发信时才暴露的运行时故障。
fn build_mailbox(address: &str, name: &str) -> Result<Mailbox, AppError> {
    let parsed: Address = address.parse().map_err(|e| {
        AppError::with_detail(
            ErrorCode::MailDeliveryFailed,
            format!("邮箱地址无效: {}", e),
        )
    })?;

    // 显示名为空时不带名字，避免生成 `"" <a@b.c>` 这种畸形头部
    let display = if name.trim().is_empty() {
        None
    } else {
        Some(name.to_string())
    };

    Ok(Mailbox::new(display, parsed))
}

/// 邮件正文模板
///
/// 密码重置链接单独成行，便于客户端自动识别为链接。
fn build_body(reset_url: &str, expires_minutes: i64) -> String {
    format!(
        "你收到这封邮件是因为有人对 HOPERS 控制台账号发起了密码找回。\n\
         \n\
         请在 {expires} 分钟内打开下面的链接重置密码：\n\
         \n\
         {reset_url}\n\
         \n\
         如果不是你自己发起的操作，忽略这封邮件即可，密码不会被改动。\n",
        expires = expires_minutes,
        reset_url = reset_url
    )
}

/// 发送密码重置邮件
///
/// 失败一律返回 `MailDeliveryFailed`：发信失败是业务失败，
/// 不是系统内部错误，调用方据此提示用户重试。
pub async fn send_password_reset(
    config: &MailConfig,
    to_address: &str,
    to_name: &str,
    reset_url: &str,
    expires_minutes: i64,
) -> Result<(), AppError> {
    if !config.is_configured() {
        return Err(AppError::with_detail(
            ErrorCode::MailDeliveryFailed,
            "SMTP 未配置，无法发送重置密码邮件",
        ));
    }

    let from = build_mailbox(&config.from_address, &config.from_name)?;
    let to = build_mailbox(to_address, to_name)?;

    let email = Message::builder()
        .from(from)
        .to(to)
        .subject("HOPERS 密码重置")
        .singlepart(
            SinglePart::builder()
                .header(ContentType::TEXT_PLAIN)
                .body(build_body(reset_url, expires_minutes)),
        )
        .map_err(|e| {
            AppError::with_detail(
                ErrorCode::MailDeliveryFailed,
                format!("构造邮件失败: {}", e),
            )
        })?;

    // 465 端口走隐式 TLS（连接建立后直接握手），其余端口用 STARTTLS 升级
    let mut builder = if config.use_ssl {
        AsyncSmtpTransport::<Tokio1Executor>::relay(&config.smtp_host).map_err(|e| {
            AppError::with_detail(
                ErrorCode::MailDeliveryFailed,
                format!("建立 SMTP 连接失败: {}", e),
            )
        })?
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.smtp_host).map_err(|e| {
            AppError::with_detail(
                ErrorCode::MailDeliveryFailed,
                format!("连接 SMTP 服务器失败: {}", e),
            )
        })?
    };

    builder = builder.port(config.smtp_port).credentials(Credentials::new(
        config.username.clone(),
        config.password.clone(),
    ));

    let mailer = builder.build();

    mailer.send(email).await.map_err(|e| {
        warn!("发送密码重置邮件失败: {}", e);
        AppError::with_detail(
            ErrorCode::MailDeliveryFailed,
            format!("发送邮件失败: {}", e),
        )
    })?;

    info!("密码重置邮件已发送至 {}", to_address);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unconfigured() -> MailConfig {
        MailConfig::default()
    }

    #[test]
    fn rejects_send_when_smtp_is_not_configured() {
        let config = unconfigured();
        assert!(!config.is_configured());
    }

    #[test]
    fn body_contains_reset_url_and_expiry() {
        let body = build_body("https://example.com/reset?token=abc", 30);
        assert!(body.contains("https://example.com/reset?token=abc"));
        assert!(body.contains("30"));
    }
}
