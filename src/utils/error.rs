//! 业务错误码
//!
//! 按模块分段编号，每段留给一个模块：
//!
//! | 段位 | 模块 |
//! |------|------|
//! | 1000-1999 | 通用与鉴权 |
//! | 2000-2999 | 图片 |
//! | 3000-3999 | 文件夹 |
//! | 4000-4999 | 缓存 |
//! | 5000-5999 | 配置与站点 |
//! | 6000-6999 | 监控 |
//!
//! 码表在写代码前登记：`ErrorCode` 枚举是唯一来源，
//! 新增错误从这里取号，不要在调用处临时编一个数字。
//!
//! 既有错误（文件类型、文件大小、文件不存在等）保持原有变体与提示文案，
//! 不做整体重构：它们已在各处调用，改动会波及全项目且不产生额外收益。

use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use thiserror::Error;

use crate::models::ErrorResponse;

/// 业务错误码
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ErrorCode {
    // ===== 通用与鉴权（1000 段）=====
    /// 未登录或登录已过期
    #[error("未登录或登录已过期")]
    Unauthorized,

    /// 无权限执行该操作
    #[error("无权限执行该操作")]
    Forbidden,

    /// 操作过于频繁
    #[error("操作过于频繁，请稍后再试")]
    TooManyRequests,

    /// 用户名或密码错误
    #[error("用户名或密码错误")]
    InvalidCredentials,

    /// 验证码错误或已过期
    #[error("验证码错误或已过期")]
    InvalidCaptcha,

    /// 密码不符合复杂度要求
    #[error("密码不符合复杂度要求")]
    WeakPassword,

    /// 当前密码错误
    #[error("当前密码错误")]
    WrongPassword,

    /// 账号已被锁定
    #[error("账号已被锁定，请稍后再试")]
    AccountLocked,

    /// 发信失败
    #[error("发信失败，请稍后再试")]
    MailDeliveryFailed,

    /// 账号不存在
    #[error("账号不存在")]
    AccountNotFound,

    /// 密码重置令牌无效或已过期
    #[error("重置链接无效或已过期")]
    InvalidResetToken,

    /// 内部错误
    #[error("服务器内部错误")]
    Internal,

    // ===== 配置与站点（5000 段）=====
    /// 配置项被环境变量覆盖，后台写入不会生效
    #[error("该配置项由环境变量设置，不能在后台修改")]
    ConfigOverriddenByEnv,

    /// 没有可写的配置文件
    #[error("配置文件不可写，不能在后台修改配置")]
    ConfigNotWritable,

    /// 配置值不合法
    #[error("配置值不合法，请检查输入")]
    InvalidConfigValue,

    /// 配置写回文件失败
    #[error("配置写回失败，请稍后再试")]
    ConfigWriteFailed,

    // ===== 缓存（4000 段）=====
    /// 缓存条目数已达上限
    #[error("缓存条目数已达上限，请稍后再试")]
    CacheEntryLimitReached,

    /// 缓存容量已达上限
    #[error("缓存容量已达上限，请稍后再试")]
    CacheSizeLimitReached,
}

impl ErrorCode {
    /// 错误码数值
    pub fn code(self) -> u16 {
        match self {
            Self::Unauthorized => 1001,
            Self::Forbidden => 1002,
            Self::TooManyRequests => 1004,
            Self::InvalidCredentials => 1006,
            Self::InvalidCaptcha => 1007,
            Self::WeakPassword => 1008,
            Self::WrongPassword => 1009,
            Self::AccountLocked => 1010,
            Self::MailDeliveryFailed => 1011,
            Self::AccountNotFound => 1012,
            Self::InvalidResetToken => 1013,
            Self::Internal => 1099,
            Self::ConfigOverriddenByEnv => 5001,
            Self::ConfigNotWritable => 5002,
            Self::InvalidConfigValue => 5003,
            Self::ConfigWriteFailed => 5004,
            Self::CacheEntryLimitReached => 4001,
            Self::CacheSizeLimitReached => 4002,
        }
    }

    /// 对应的 HTTP 状态码
    ///
    /// 业务码与 HTTP 状态码分开：业务码供前端做分支处理，
    /// HTTP 状态码供代理与监控识别。
    pub fn http_status(self) -> StatusCode {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            Self::AccountLocked => StatusCode::LOCKED,
            Self::Internal | Self::MailDeliveryFailed | Self::ConfigWriteFailed => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            _ => StatusCode::BAD_REQUEST,
        }
    }

    /// 面向用户的提示文案
    ///
    /// 面向用户的消息不暴露内部细节，也不引用文档章节。
    pub fn message(self) -> String {
        self.to_string()
    }
}

/// 应用错误
///
/// 业务失败一律走这里：变体承载可判定的语义，
/// 调用处不靠字符串消息判分支。
#[derive(Debug, Error)]
pub enum AppError {
    #[error("文件IO错误: {0}")]
    FileIo(#[from] std::io::Error),

    #[error("不支持的文件类型")]
    UnsupportedFileType,

    #[error("文件过大，最大允许 {max_size} 字节")]
    FileTooLarge { max_size: u64 },

    #[error("请求体超过大小限制")]
    PayloadTooLarge,

    #[error("文件不存在")]
    FileNotFound,

    #[error("无效的文件")]
    InvalidFile,

    #[error("服务器内部错误: {0}")]
    Internal(String),

    #[error("请求格式错误: {0}")]
    BadRequest(String),

    /// 业务错误
    #[error("{0}")]
    Business(ErrorCode),

    /// 业务错误附带补充说明
    ///
    /// 补充说明只进日志，不进响应体，避免把内部细节暴露给调用方。
    #[error("{code}: {detail}")]
    BusinessWithDetail {
        /// 错误码
        code: ErrorCode,
        /// 补充说明
        detail: String,
    },
}

impl AppError {
    /// 业务错误
    pub fn business(code: ErrorCode) -> Self {
        Self::Business(code)
    }

    /// 带补充说明的业务错误
    ///
    /// 补充说明会写进服务端日志，响应体里只有错误码与通用文案。
    pub fn with_detail(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self::BusinessWithDetail {
            code,
            detail: detail.into(),
        }
    }
}

impl From<ErrorCode> for AppError {
    fn from(code: ErrorCode) -> Self {
        Self::Business(code)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        // 业务错误走码表，其余保持原有响应结构
        if let Self::Business(code) | Self::BusinessWithDetail { code, .. } = &self {
            if let Self::BusinessWithDetail { detail, .. } = &self {
                tracing::warn!(error_code = code.code(), detail = %detail, "请求处理失败");
            }

            let status = code.http_status();
            let mut response = (
                status,
                Json(ErrorResponse {
                    success: false,
                    message: code.message(),
                    code: Some(code.code()),
                }),
            )
                .into_response();

            // 鉴权失败不能被缓存
            if matches!(code, ErrorCode::Unauthorized | ErrorCode::Forbidden) {
                response.headers_mut().insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static("no-store"),
                );
            }
            return response;
        }

        let (status, error_response) = match self {
            Self::FileIo(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorResponse {
                    success: false,
                    message: "文件操作失败".to_string(),
                    code: Some(500),
                },
            ),
            Self::UnsupportedFileType => (
                StatusCode::BAD_REQUEST,
                ErrorResponse {
                    success: false,
                    message: "不支持的文件类型，请上传图片文件".to_string(),
                    code: Some(400),
                },
            ),
            Self::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                ErrorResponse {
                    success: false,
                    message: "请求体超过大小限制".to_string(),
                    code: Some(2002),
                },
            ),
            Self::FileTooLarge { max_size } => (
                StatusCode::BAD_REQUEST,
                ErrorResponse {
                    success: false,
                    message: format!("文件过大，最大允许 {} MB", max_size / 1024 / 1024),
                    code: Some(400),
                },
            ),
            Self::FileNotFound => (
                StatusCode::NOT_FOUND,
                ErrorResponse {
                    success: false,
                    message: "文件不存在".to_string(),
                    code: Some(404),
                },
            ),
            Self::InvalidFile => (
                StatusCode::BAD_REQUEST,
                ErrorResponse {
                    success: false,
                    message: "无效的文件".to_string(),
                    code: Some(400),
                },
            ),
            Self::Internal(msg) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorResponse {
                    success: false,
                    message: format!("服务器内部错误: {}", msg),
                    code: Some(500),
                },
            ),
            Self::BadRequest(msg) => (
                StatusCode::BAD_REQUEST,
                ErrorResponse {
                    success: false,
                    message: msg,
                    code: Some(400),
                },
            ),
            // 上面的业务分支已提前返回，这里到不了
            Self::Business(_) | Self::BusinessWithDetail { .. } => unreachable!(),
        };

        (status, Json(error_response)).into_response()
    }
}
