//! 密码策略与哈希
//!
//! 密码哈希用 argon2id：内存硬函数，抵抗离线爆破。
//! 项目里已有的 sha2 是快速哈希，适合内容摘要不适合密码存储——
//! 快速哈希让攻击者可以高速穷举，不能用于密码。
//!
//! 复杂度策略集中在这里，前后端共用同一套判定：
//! 前端据此提示用户，服务端据此拒绝，两者规则必须一致。

use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};
use argon2::{Algorithm, Argon2, Params, Version};

use crate::utils::{AppError, ErrorCode};

/// 密码最短长度
pub const MIN_LENGTH: usize = 10;

/// 密码最长长度
///
/// 上限防止超长输入拖慢哈希计算，也避免超大请求体。
pub const MAX_LENGTH: usize = 128;

/// 密码复杂度要求
///
/// 要求至少包含大写、小写、数字、符号中的三类，且长度达标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordPolicy {
    /// 最小长度
    pub min_length: usize,
    /// 最大长度
    pub max_length: usize,
}

impl Default for PasswordPolicy {
    fn default() -> Self {
        Self {
            min_length: MIN_LENGTH,
            max_length: MAX_LENGTH,
        }
    }
}

/// 密码校验结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordValidation {
    /// 是否通过
    pub valid: bool,
    /// 未通过的原因，命中第一条即返回
    pub reason: Option<String>,
}

/// 按策略校验密码
///
/// 返回值给前端做即时提示；不通过时调用方转成 `WeakPassword` 错误。
pub fn validate_password(password: &str, policy: PasswordPolicy) -> PasswordValidation {
    let len = password.chars().count();

    if len < policy.min_length {
        return PasswordValidation {
            valid: false,
            reason: Some(format!("密码长度不能少于 {} 位", policy.min_length)),
        };
    }

    if len > policy.max_length {
        return PasswordValidation {
            valid: false,
            reason: Some(format!("密码长度不能超过 {} 位", policy.max_length)),
        };
    }

    let has_upper = password.chars().any(|c| c.is_uppercase());
    let has_lower = password.chars().any(|c| c.is_lowercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_symbol = password
        .chars()
        .any(|c| !c.is_alphanumeric() && !c.is_whitespace());

    let classes = [has_upper, has_lower, has_digit, has_symbol]
        .iter()
        .filter(|v| **v)
        .count();

    if classes < 3 {
        return PasswordValidation {
            valid: false,
            reason: Some("密码需包含大写字母、小写字母、数字、符号中的至少三类".to_string()),
        };
    }

    PasswordValidation {
        valid: true,
        reason: None,
    }
}

/// 校验密码复杂度，不通过时返回错误
pub fn ensure_password_strength(password: &str, policy: PasswordPolicy) -> Result<(), AppError> {
    let validation = validate_password(password, policy);
    if validation.valid {
        Ok(())
    } else {
        Err(AppError::with_detail(
            ErrorCode::WeakPassword,
            validation.reason.unwrap_or_default(),
        ))
    }
}

/// 生成密码哈希
///
/// 使用独立随机盐：相同密码的哈希值也不同，
/// 彩虹表无法直接反查。
pub fn hash_password(password: &str) -> Result<String, AppError> {
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default());

    argon2
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|e| AppError::with_detail(ErrorCode::Internal, format!("密码哈希失败: {}", e)))
}

/// 校验密码与哈希是否匹配
///
/// 哈希格式非法时按不匹配处理，不把内部错误暴露给调用方。
pub fn verify_password(password: &str, hash: &str) -> bool {
    let parsed = match PasswordHash::new(hash) {
        Ok(parsed) => parsed,
        Err(_) => return false,
    };

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default());

    argon2.verify_password(password.as_bytes(), &parsed).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_strong_password() {
        let result = validate_password("Abcdef1234!", PasswordPolicy::default());
        assert!(result.valid, "强密码应通过校验");
    }

    #[test]
    fn rejects_short_password() {
        let result = validate_password("Ab1!", PasswordPolicy::default());
        assert!(!result.valid);
        assert!(result.reason.unwrap().contains("长度"));
    }

    #[test]
    fn rejects_too_few_character_classes() {
        // 只有小写与数字两类
        let result = validate_password("abcdefgh123", PasswordPolicy::default());
        assert!(!result.valid);
        assert!(result.reason.unwrap().contains("三类"));
    }

    #[test]
    fn rejects_overlong_password() {
        let long = "A".repeat(MAX_LENGTH + 1);
        let result = validate_password(&long, PasswordPolicy::default());
        assert!(!result.valid);
    }

    #[test]
    fn counts_length_by_characters_not_bytes() {
        // 20 个中文字符占 60 字节，长度判定应按字符数
        let password = "密".repeat(20);
        let result = validate_password(&password, PasswordPolicy::default());
        assert!(result.reason.is_some(), "纯中文字符缺少字符类别");
        assert!(!result.reason.unwrap().contains("长度"));
    }

    #[test]
    fn hash_and_verify_round_trip() {
        let hash = hash_password("Abcdef1234!").expect("哈希失败");
        assert!(verify_password("Abcdef1234!", &hash));
        assert!(!verify_password("wrong-password", &hash));
    }

    #[test]
    fn same_password_yields_different_hashes() {
        // 独立随机盐：两次哈希结果必须不同
        let first = hash_password("Abcdef1234!").expect("哈希失败");
        let second = hash_password("Abcdef1234!").expect("哈希失败");
        assert_ne!(first, second);
        assert!(verify_password("Abcdef1234!", &first));
        assert!(verify_password("Abcdef1234!", &second));
    }

    #[test]
    fn malformed_hash_does_not_verify() {
        assert!(!verify_password("anything", "not-a-valid-hash"));
    }
}
