use chrono::Utc;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use crate::database::DatabasePool;
use crate::models::{ImageInfo, ImageQuery, ImageStats};
use crate::repositories::{ImageRepository, ImageRepositoryTrait};
use crate::utils::{
    AppError, detect_file_type, ensure_image_dir, ensure_upload_dir, get_extension_from_mime,
    get_file_path, validate_file_size,
};

/// 图片服务结构体
pub struct ImageService;

impl ImageService {
    /// 计算文件哈希值
    fn calculate_file_hash(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        format!("{:x}", hasher.finalize())
    }

    /// 计算图片在上传目录中的相对路径
    ///
    /// 使用哈希值前 4 位做两级分片，避免单个目录下堆积过多文件：
    /// `<hash[0..2]>/<hash[2..4]>/<hash>.<ext>`
    fn relative_path_for(image_info: &ImageInfo) -> PathBuf {
        let hash = &image_info.hash;
        PathBuf::from(&hash[0..2])
            .join(&hash[2..4])
            .join(image_info.stored_name())
    }

    /// 保存上传的图片文件
    ///
    /// `original_name` 为上传时的原始文件名，仅作为元信息落库；
    /// 文件在磁盘上仍按内容哈希寻址，重复上传同一份内容会命中去重，
    /// 此时保留首次记录的原始文件名。
    pub async fn save_image(
        pool: &DatabasePool,
        data: &[u8],
        original_name: Option<String>,
    ) -> Result<ImageInfo, AppError> {
        // 验证文件是否为空
        if data.is_empty() {
            return Err(AppError::InvalidFile);
        }

        // 验证文件大小
        validate_file_size(data.len() as u64)?;

        // 基于文件内容检测真实的MIME类型（安全）
        let mime_type = detect_file_type(data)?;

        // 计算文件哈希值用于去重
        let file_hash = Self::calculate_file_hash(data);

        // 检查是否已存在相同文件
        let connection = pool.get_connection();
        let image_repo = ImageRepository::new(connection.clone());
        if let Some(existing_image) = image_repo.find_by_hash(&file_hash).await? {
            return Ok(existing_image);
        }

        // 确保基础上传目录存在
        ensure_upload_dir().await?;

        // 根据真实MIME类型生成文件扩展名
        let extension = get_extension_from_mime(&mime_type)?;

        // 创建图片信息
        let image_info = ImageInfo {
            hash: file_hash,
            size: data.len() as u64,
            mime_type,
            created_at: Utc::now(),
            last_accessed: None,
            extension,
            original_name,
            access_count: 0,
        };

        // 计算文件路径
        let relative_path = Self::relative_path_for(&image_info);

        // 确保存储目录结构存在
        ensure_image_dir(&relative_path).await?;

        // 获取文件完整路径
        let file_path = get_file_path(&relative_path);

        // 写入文件
        let mut file = File::create(&file_path).await?;
        file.write_all(data).await?;
        file.sync_all().await?;

        // 保存到数据库
        image_repo.insert(&image_info).await?;

        Ok(image_info)
    }

    /// 根据哈希值获取图片信息
    pub async fn get_image_info(
        pool: &DatabasePool,
        identifier: &str,
    ) -> Result<Option<ImageInfo>, AppError> {
        // 验证标识符格式
        if identifier.is_empty() {
            return Err(AppError::BadRequest("标识符不能为空".to_string()));
        }

        let connection = pool.get_connection();
        let image_repo = ImageRepository::new(connection);

        // 从数据库查询
        image_repo.find_by_hash(identifier).await
    }

    /// 读取图片文件内容，同时返回元信息
    ///
    /// 相比单独调用 [`ImageService::get_image_info`] 再读文件，
    /// 此方法只查询一次数据库，避免重复访问数据库。
    pub async fn load_image(
        pool: &DatabasePool,
        identifier: &str,
    ) -> Result<(ImageInfo, Vec<u8>), AppError> {
        let image_info = Self::get_image_info(pool, identifier)
            .await?
            .ok_or(AppError::FileNotFound)?;

        // 更新访问信息
        let connection = pool.get_connection();
        let image_repo = ImageRepository::new(connection);
        let _ = image_repo.update_access(identifier).await;

        // 构建文件路径
        let file_path = get_file_path(&Self::relative_path_for(&image_info));

        let data = tokio::fs::read(&file_path).await?;
        Ok((image_info, data))
    }

    /// 删除图片文件
    pub async fn delete_image(pool: &DatabasePool, identifier: &str) -> Result<(), AppError> {
        // 获取图片信息
        let image_info = Self::get_image_info(pool, identifier)
            .await?
            .ok_or(AppError::FileNotFound)?;

        // 从数据库删除记录
        let connection = pool.get_connection();
        let image_repo = ImageRepository::new(connection);
        image_repo.delete_by_hash(identifier).await?;

        // 删除文件
        let file_path = get_file_path(&Self::relative_path_for(&image_info));

        tokio::fs::remove_file(&file_path).await?;

        Ok(())
    }

    /// 查询图片列表
    pub async fn query_images(
        pool: &DatabasePool,
        query: &ImageQuery,
    ) -> Result<(Vec<ImageInfo>, u64), AppError> {
        let connection = pool.get_connection();
        let image_repo = ImageRepository::new(connection);
        let page_result = image_repo.find_by_query(query).await?;
        Ok((page_result.items, page_result.total))
    }

    /// 获取统计信息
    pub async fn get_stats(pool: &DatabasePool) -> Result<ImageStats, AppError> {
        let connection = pool.get_connection();
        let image_repo = ImageRepository::new(connection);
        image_repo.get_stats().await
    }
}
