//! 鉴权与账号安全
//!
//! 模块内各部分职责单一，互不依赖上层业务：
//!
//! - `password`    密码复杂度策略与 argon2id 哈希
//! - `captcha`     图形验证码生成与校验
//! - `session`     会话令牌签发、校验与注销
//! - `rate_limit`  限频与账号锁定
//! - `client_ip`   客户端 IP 解析（限频、锁定、审计共用同一口径）
//! - `permissions` 权限点目录与受保护路由清单
//! - `guard`       后台访问守卫（会话 + 权限点）
//! - `mail`        SMTP 发信（找回密码）
//!
//! 业务层只调用这里暴露的函数，不直接接触数据库细节。

pub mod captcha;
pub mod client_ip;
pub mod guard;
pub mod mail;
pub mod password;
pub mod permissions;
pub mod rate_limit;
pub mod session;

#[cfg(test)]
mod guard_tests;
