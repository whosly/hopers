//! 存储后端装配
//!
//! 依据配置构造具体的存储实现，业务代码只拿 [`StorageBackend`] 接口。

use std::sync::Arc;

use super::{LocalStorage, S3Storage, StorageBackend, StorageType};
use crate::config::StorageConfig;
use crate::utils::AppError;

/// 存储后端持有者
///
/// 用 `Arc` 共享，便于在多处持有同一后端实例。
pub type SharedStorage = Arc<dyn StorageBackend>;

/// 依据配置装配存储后端
pub fn build(config: &StorageConfig) -> Result<SharedStorage, AppError> {
    let backend_type = StorageType::parse(&config.backend)?;

    match backend_type {
        StorageType::Local => {
            let storage = LocalStorage::new(&config.local.upload_dir);
            Ok(Arc::new(storage))
        }
        StorageType::S3 => {
            let storage = S3Storage::new(&config.s3)?;
            Ok(Arc::new(storage))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::build;
    use crate::config::{LocalStorageConfig, S3StorageConfig, StorageConfig};
    use crate::storage::StorageType;

    fn local_config() -> StorageConfig {
        StorageConfig {
            backend: "local".to_string(),
            local: LocalStorageConfig {
                upload_dir: "uploads".to_string(),
            },
            s3: S3StorageConfig::default(),
            max_file_size: crate::utils::ByteSize::mb(10),
        }
    }

    #[test]
    fn assembles_local_backend() {
        let storage = build(&local_config()).expect("装配本地存储失败");
        assert_eq!(storage.storage_type(), StorageType::Local);
    }

    #[test]
    fn rejects_unknown_backend_type() {
        let mut config = local_config();
        config.backend = "ftp".to_string();

        assert!(build(&config).is_err());
    }

    /// 桶名或密钥缺失时必须在装配阶段失败，不能等到首个上传请求
    #[test]
    fn rejects_s3_without_bucket() {
        let mut config = local_config();
        config.backend = "s3".to_string();

        assert!(build(&config).is_err());
    }

    #[test]
    fn rejects_s3_without_credentials() {
        let mut config = local_config();
        config.backend = "s3".to_string();
        config.s3.bucket = "images".to_string();

        assert!(build(&config).is_err());
    }
}
