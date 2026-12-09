//! S3 兼容对象存储后端
//!
//! 通过 endpoint 与寻址风格适配阿里云 OSS、MinIO、AWS S3 等服务。
//! 统一使用 aws-sdk-s3 的 S3 协议实现，不引入各厂商的专用 SDK。

use async_trait::async_trait;
use aws_sdk_s3::Client;
use aws_sdk_s3::config::timeout::TimeoutConfig;
use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_s3::primitives::ByteStream;
use std::time::Duration;

use super::{StorageBackend, StorageType};
use crate::config::S3StorageConfig;
use crate::utils::AppError;

/// 连接超时
///
/// 对象存储走公网，握手比本地磁盘慢，但仍需设上界：
/// 对端不可达时快速失败，而不是让请求长时间挂起。
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// S3 兼容对象存储
pub struct S3Storage {
    client: Client,
    bucket: String,
    /// 对象键前缀，可能为空
    prefix: String,
}

impl S3Storage {
    /// 按配置创建对象存储后端
    pub fn new(config: &S3StorageConfig) -> Result<Self, AppError> {
        if config.bucket.trim().is_empty() {
            return Err(AppError::Internal(
                "存储后端为 s3 时必须配置桶名（storage.s3.bucket）".to_string(),
            ));
        }

        if config.access_key_id.trim().is_empty() || config.secret_access_key.trim().is_empty() {
            return Err(AppError::Internal(
                "存储后端为 s3 时必须配置访问密钥（storage.s3.access_key_id / secret_access_key）"
                    .to_string(),
            ));
        }

        // 区域缺省时用 S3 的默认区域；自建服务通常不校验区域
        let region = if config.region.trim().is_empty() {
            "us-east-1".to_string()
        } else {
            config.region.trim().to_string()
        };

        // 直接构造静态凭据：`from_keys` 需要额外开启
        // `hardcoded-credentials` feature，这里用等价的构造函数避免引入该 feature
        let credentials = Credentials::new(
            config.access_key_id.trim(),
            config.secret_access_key.trim(),
            None,
            None,
            "hopers-static",
        );

        let mut sdk_config = aws_sdk_s3::Config::builder()
            .region(Region::new(region))
            .credentials_provider(credentials)
            .behavior_version(BehaviorVersion::latest())
            .timeout_config(
                TimeoutConfig::builder()
                    .connect_timeout(CONNECT_TIMEOUT)
                    .build(),
            );

        // 自建服务与部分云厂商使用路径风格寻址
        if config.force_path_style {
            sdk_config = sdk_config.force_path_style(true);
        }

        // 自定义地址（MinIO、自建网关）：留空则走 AWS 默认地址
        if !config.endpoint.trim().is_empty() {
            sdk_config = sdk_config.endpoint_url(config.endpoint.trim());
        }

        let client = Client::from_conf(sdk_config.build());

        Ok(Self {
            client,
            bucket: config.bucket.trim().to_string(),
            prefix: normalize_prefix(&config.prefix),
        })
    }

    /// 把逻辑键映射为桶内对象键
    fn object_key(&self, key: &str) -> String {
        let normalized = key.trim_start_matches('/');

        if self.prefix.is_empty() {
            normalized.to_string()
        } else {
            format!("{}/{}", self.prefix, normalized)
        }
    }
}

/// 归一化对象键前缀
///
/// 前缀里的首尾斜杠统一去掉，避免拼出 `//` 这样的键。
fn normalize_prefix(prefix: &str) -> String {
    prefix.trim().trim_matches('/').to_string()
}

/// 判断错误是否表示对象不存在
///
/// 各家实现返回的错误码不完全一致：S3 返回 `NoSuchKey`，
/// 无响应体的 404（HEAD 请求）被 SDK 归一化为 `NotFound`，
/// 部分自建实现直接用 `404`。按错误码判断，避免把「不存在」
/// 误判成服务端故障。
fn is_not_found<E, R>(error: &SdkError<E, R>) -> bool
where
    E: ProvideErrorMetadata,
{
    matches!(
        error.code(),
        Some("NoSuchKey") | Some("NotFound") | Some("404")
    )
}

#[async_trait]
impl StorageBackend for S3Storage {
    fn storage_type(&self) -> StorageType {
        StorageType::S3
    }

    async fn initialize(&self) -> Result<(), AppError> {
        // 校验桶可访问：地址或密钥错误应在启动阶段暴露，
        // 而不是等到首个上传请求才失败
        if let Err(e) = self.client.head_bucket().bucket(&self.bucket).send().await {
            // 权限不足不代表桶不可用：许多部署只授予对象读写权限，
            // 此时 HeadBucket 返回 403，但读写照常工作，不应阻断启动
            if matches!(e.code(), Some("AccessDenied") | Some("403")) {
                tracing::warn!(
                    "对象存储桶 {} 拒绝列举权限，仍按可读写继续: {}",
                    self.bucket,
                    e
                );
                return Ok(());
            }

            return Err(AppError::Internal(format!(
                "对象存储桶不可访问: {} ({})",
                self.bucket, e
            )));
        }

        Ok(())
    }

    async fn put(&self, key: &str, data: &[u8]) -> Result<(), AppError> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(self.object_key(key))
            .body(ByteStream::from(data.to_vec()))
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("写入对象存储失败: {e}")))?;
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, AppError> {
        let response = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(self.object_key(key))
            .send()
            .await
            .map_err(|e| {
                if is_not_found(&e) {
                    AppError::FileNotFound
                } else {
                    AppError::Internal(format!("读取对象存储失败: {e}"))
                }
            })?;

        let data = response
            .body
            .collect()
            .await
            .map_err(|e| AppError::Internal(format!("读取对象存储内容失败: {e}")))?;

        Ok(data.into_bytes().to_vec())
    }

    async fn delete(&self, key: &str) -> Result<(), AppError> {
        let result = self
            .client
            .delete_object()
            .bucket(&self.bucket)
            .key(self.object_key(key))
            .send()
            .await;

        match result {
            Ok(_) => Ok(()),
            // 对象不存在视为已删除
            Err(e) if is_not_found(&e) => Ok(()),
            Err(e) => Err(AppError::Internal(format!("删除对象存储失败: {e}"))),
        }
    }
}
