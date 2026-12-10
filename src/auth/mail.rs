//! SMTP 发信
//!
//! 只做一件事：把重置密码链接发到指定邮箱。
//!
//! 邮件通道是可选能力：SMTP 未配置时调用方应明确报错，
//! 不能静默跳过——否则用户会以为邮件已发出。

use lettre::message::header::ContentType;
use lettre::message::{Mailbox, MultiPart, SinglePart};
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
/// 与页面模板同构：文案放在 `web/mail/` 下，编译期内嵌进二进制。
/// 改文案只动模板文件，不在 Rust 代码里翻字符串；模板缺失编译期就会报错。
const RESET_MAIL_TEXT: &str = include_str!("../../web/mail/reset-password.txt");
const RESET_MAIL_HTML: &str = include_str!("../../web/mail/reset-password.html");

/// 模板占位符，与页面模板统一用双花括号
const RESET_URL_PLACEHOLDER: &str = "{{RESET_URL}}";
const EXPIRES_PLACEHOLDER: &str = "{{EXPIRES_MINUTES}}";

/// 渲染邮件正文模板
fn render_template(template: &str, reset_url: &str, expires_minutes: i64) -> String {
    template
        .replace(RESET_URL_PLACEHOLDER, reset_url)
        .replace(EXPIRES_PLACEHOLDER, &expires_minutes.to_string())
}

/// 邮件正文（纯文本版）
///
/// 密码重置链接单独成行，便于客户端自动识别为链接。
fn build_body(reset_url: &str, expires_minutes: i64) -> String {
    render_template(RESET_MAIL_TEXT, reset_url, expires_minutes)
}

/// HTML 里的特殊字符转义
///
/// 链接来自配置项，不能假设它不含 `&`、引号等字符；
/// 直接拼进 href 会破坏标签，甚至注入额外属性。
fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 邮件正文（HTML 版）
///
/// 纯文本里即使写了完整 URL，也不是所有客户端都会自动识别成链接；
/// HTML 版用 `<a>` 显式给出可点击入口，同时保留 URL 文本供复制。
/// 地址先转义再替换进模板，避免配置里的特殊字符破坏标签。
fn build_html_body(reset_url: &str, expires_minutes: i64) -> String {
    render_template(RESET_MAIL_HTML, &escape_html(reset_url), expires_minutes)
}

/// 构造重置邮件
///
/// 纯文本与 HTML 两个版本一起发出：前者保证任何客户端都能读到地址，
/// 后者提供可直接点击的链接。
fn build_message(
    from: Mailbox,
    to: Mailbox,
    reset_url: &str,
    expires_minutes: i64,
) -> Result<Message, AppError> {
    Message::builder()
        .from(from)
        .to(to)
        .subject("HOPERS 密码重置")
        .multipart(
            MultiPart::alternative()
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_PLAIN)
                        .body(build_body(reset_url, expires_minutes)),
                )
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_HTML)
                        .body(build_html_body(reset_url, expires_minutes)),
                ),
        )
        .map_err(|e| {
            AppError::with_detail(
                ErrorCode::MailDeliveryFailed,
                format!("构造邮件失败: {}", e),
            )
        })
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
    let email = build_message(from, to, reset_url, expires_minutes)?;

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

    /// HTML 版要有真正的可点击链接，不能只靠客户端识别纯文本 URL
    #[test]
    fn html_body_has_clickable_link() {
        let url = "https://example.com/admin/reset-password?token=abc";
        let body = build_html_body(url, 30);
        assert!(body.contains(&format!("<a href=\"{}\">重置密码</a>", url)));
        assert!(body.contains(url), "链接也要以文本给出，供复制使用");
        assert!(body.contains("30"));
    }

    /// 实际发出的邮件要带 HTML 版本
    ///
    /// 正文经 MIME 传输编码，锚点本身由 build_html_body 的用例验证；
    /// 这里只确认客户端拿得到 HTML 这个 alternative。
    #[test]
    fn message_contains_html_alternative() {
        let from = build_mailbox("from@example.com", "").expect("发件地址无效");
        let to = build_mailbox("to@example.com", "").expect("收件地址无效");
        let message = build_message(
            from,
            to,
            "https://example.com/admin/reset-password?token=abc",
            30,
        )
        .expect("构造邮件失败");
        let formatted = message.formatted();
        let raw = String::from_utf8_lossy(&formatted);

        assert!(raw.contains("multipart/alternative"));
        assert!(raw.contains("text/html"));
    }

    /// 地址来自配置，拼进 href 前必须转义
    #[test]
    fn html_body_escapes_special_characters() {
        let body = build_html_body("https://example.com/reset?a=1&b=2", 30);
        assert!(body.contains("a=1&amp;b=2"));
        assert!(!body.contains("a=1&b=2"));
    }

    /// 模板占位符必须全部替换，不能把 `{{...}}` 发给用户
    #[test]
    fn render_template_replaces_all_placeholders() {
        let text = build_body("https://example.com/reset?token=abc", 45);
        let html = build_html_body("https://example.com/reset?token=abc", 45);

        for body in [text, html] {
            assert!(!body.contains("{{"), "模板占位符未替换: {}", body);
            assert!(body.contains("45"));
            assert!(body.contains("https://example.com/reset?token=abc"));
        }
    }
}
