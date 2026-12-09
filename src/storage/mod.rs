//! 存储后端抽象
//!
//! 业务代码只依赖 [`StorageBackend`] trait，不感知底层是本地文件系统还是对象存储。
//! 具体实现由配置决定装配，见 [`backend`]。
//!
//! 键（key）的语义统一为「相对路径形式的对象标识」，例如
//! `ab/cd/abcd....png`。本地实现把它映射到存储根目录下的实际文件，
//! 对象存储实现把它映射为桶内对象键。

pub mod backend;
pub mod local;
pub mod s3;

use async_trait::async_trait;

use crate::utils::AppError;

pub use backend::SharedStorage;
pub use local::LocalStorage;
pub use s3::S3Storage;

/// 存储后端类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageType {
    /// 本地文件系统
    Local,
    /// S3 兼容对象存储（阿里云 OSS、MinIO、AWS S3 等）
    S3,
}

impl StorageType {
    /// 从配置字符串解析后端类型
    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "local" | "filesystem" | "fs" => Ok(StorageType::Local),
            "s3" | "oss" | "minio" => Ok(StorageType::S3),
            other => Err(AppError::Internal(format!(
                "不支持的存储后端类型: {other}，可选值: local, s3"
            ))),
        }
    }

    /// 后端类型的标识字符串
    pub fn as_str(&self) -> &'static str {
        match self {
            StorageType::Local => "local",
            StorageType::S3 => "s3",
        }
    }
}

impl std::fmt::Display for StorageType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 存储后端统一接口
///
/// 语义约定：
/// - 键统一使用 `/` 分隔，不带前导斜杠；
/// - 写入是覆盖式的，同键重复写入以最后一次为准；
/// - 删除不存在的对象视为成功，保证调用方无需区分「不存在」与「已删除」。
#[async_trait]
pub trait StorageBackend: Send + Sync {
    /// 后端类型标识
    fn storage_type(&self) -> StorageType;

    /// 初始化后端
    ///
    /// 本地实现用于确保根目录存在；对象存储实现用于校验配置连通性。
    async fn initialize(&self) -> Result<(), AppError>;

    /// 写入对象
    async fn put(&self, key: &str, data: &[u8]) -> Result<(), AppError>;

    /// 读取对象
    ///
    /// 对象不存在时返回 [`AppError::FileNotFound`]。
    async fn get(&self, key: &str) -> Result<Vec<u8>, AppError>;

    /// 删除对象
    ///
    /// 对象不存在时返回成功。
    async fn delete(&self, key: &str) -> Result<(), AppError>;
}

#[cfg(test)]
mod tests {
    use super::StorageType;

    #[test]
    fn parses_local_backend_names() {
        for value in ["local", "LOCAL", " filesystem ", "fs"] {
            assert_eq!(
                StorageType::parse(value).expect("后端名应可解析"),
                StorageType::Local,
                "后端名 {value} 应解析为本地存储"
            );
        }
    }

    #[test]
    fn parses_s3_backend_names() {
        for value in ["s3", "S3", " oss ", "minio"] {
            assert_eq!(
                StorageType::parse(value).expect("后端名应可解析"),
                StorageType::S3,
                "后端名 {value} 应解析为对象存储"
            );
        }
    }

    #[test]
    fn rejects_unknown_backend_name() {
        assert!(StorageType::parse("ftp").is_err());
        assert!(StorageType::parse("").is_err());
    }

    #[test]
    fn backend_type_name_round_trips() {
        assert_eq!(StorageType::Local.as_str(), "local");
        assert_eq!(StorageType::S3.as_str(), "s3");
        assert_eq!(StorageType::Local.to_string(), "local");
        assert_eq!(StorageType::S3.to_string(), "s3");
    }
}
