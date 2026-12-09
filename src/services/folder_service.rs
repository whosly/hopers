use tracing::{info, warn};

use crate::database::DatabasePool;
use crate::models::{
    CreateFolderRequest, FolderDeleteResult, FolderInfo, FolderNode, MoveImagesRequest,
    RenameFolderRequest,
};
use crate::repositories::{FolderRepository, FolderRepositoryTrait, ImageRepositoryTrait};
use crate::utils::AppError;

/// 文件夹名称的最大长度
const MAX_FOLDER_NAME_LEN: usize = 64;

/// 文件夹服务
pub struct FolderService;

impl FolderService {
    /// 校验并规范化文件夹名称
    ///
    /// 拒绝空名称、超长名称与路径分隔符，避免目录名在展示与
    /// 后续可能的路径拼接中产生歧义。
    fn normalize_name(raw: &str) -> Result<String, AppError> {
        let name = raw.trim();

        if name.is_empty() {
            return Err(AppError::BadRequest("文件夹名称不能为空".to_owned()));
        }

        if name.len() > MAX_FOLDER_NAME_LEN {
            return Err(AppError::BadRequest(format!(
                "文件夹名称不能超过 {} 个字符",
                MAX_FOLDER_NAME_LEN
            )));
        }

        if name.contains('/') || name.contains('\\') {
            return Err(AppError::BadRequest(
                "文件夹名称不能包含路径分隔符 / 或 \\".to_owned(),
            ));
        }

        if name.chars().any(|c| c.is_control()) {
            return Err(AppError::BadRequest(
                "文件夹名称不能包含控制字符".to_owned(),
            ));
        }

        Ok(name.to_owned())
    }

    /// 获取文件夹树
    pub async fn get_tree(pool: &DatabasePool) -> Result<Vec<FolderNode>, AppError> {
        let connection = pool.get_connection();
        let repo = FolderRepository::new(connection);

        let folders = repo.list_all().await?;
        Ok(crate::repositories::build_folder_tree(folders))
    }

    /// 获取全部文件夹的扁平列表
    pub async fn list_all(pool: &DatabasePool) -> Result<Vec<FolderInfo>, AppError> {
        let connection = pool.get_connection();
        let repo = FolderRepository::new(connection);
        repo.list_all().await
    }

    /// 创建文件夹
    pub async fn create(
        pool: &DatabasePool,
        req: CreateFolderRequest,
    ) -> Result<FolderInfo, AppError> {
        let name = Self::normalize_name(&req.name)?;
        let connection = pool.get_connection();
        let repo = FolderRepository::new(connection);
        repo.create(&name, req.parent_id).await
    }

    /// 重命名文件夹
    pub async fn rename(
        pool: &DatabasePool,
        id: i32,
        req: RenameFolderRequest,
    ) -> Result<FolderInfo, AppError> {
        let name = Self::normalize_name(&req.name)?;
        let connection = pool.get_connection();
        let repo = FolderRepository::new(connection);

        if !repo.rename(id, &name).await? {
            return Err(AppError::BadRequest("文件夹不存在".to_owned()));
        }

        repo.find_by_id(id)
            .await?
            .ok_or_else(|| AppError::BadRequest("文件夹不存在".to_owned()))
    }

    /// 删除文件夹及其所有子文件夹
    ///
    /// 仅删除目录结构，文件夹内的图片文件会被保留（解除关联后回到根目录），
    /// 避免误删用户数据。
    pub async fn delete(pool: &DatabasePool, id: i32) -> Result<FolderDeleteResult, AppError> {
        let connection = pool.get_connection();
        let repo = FolderRepository::new(connection);
        let result = repo.delete_tree(id).await?;

        info!(
            "已删除 {} 个文件夹，解除 {} 个图片关联",
            result.deleted_folders, result.unlinked_images
        );
        Ok(result)
    }

    /// 把图片移动到指定文件夹
    ///
    /// 移动语义是"归属唯一化"：图片先从所有文件夹解除关联，
    /// 再关联到目标文件夹（目标为 `None` 时即回到根目录）。
    pub async fn move_images(pool: &DatabasePool, req: MoveImagesRequest) -> Result<u64, AppError> {
        if req.hashes.is_empty() {
            return Ok(0);
        }

        let connection = pool.get_connection();
        let repo = FolderRepository::new(connection.clone());

        // 目标文件夹必须存在
        if let Some(fid) = req.folder_id {
            let exists = repo.find_by_id(fid).await?;
            if exists.is_none() {
                return Err(AppError::BadRequest("目标文件夹不存在".to_owned()));
            }
        }

        // 校验图片确实存在，避免产生悬空关联
        let image_repo = crate::repositories::ImageRepository::new(connection);
        let mut moved = 0u64;

        for hash in &req.hashes {
            if image_repo.find_by_hash(hash).await?.is_none() {
                warn!("移动操作跳过不存在的图片: {}", hash);
                continue;
            }

            // 先解除全部归属
            repo.unlink_image(hash, None).await?;

            // 再建立新归属
            if let Some(fid) = req.folder_id {
                repo.link_image(hash, fid).await?;
            }
            moved += 1;
        }

        info!("已将 {} 张图片移动到 {:?}", moved, req.folder_id);
        Ok(moved)
    }

    /// 把图片加入文件夹（保留原有归属，用于多标签场景）
    pub async fn add_image_to_folder(
        pool: &DatabasePool,
        hash: &str,
        folder_id: i32,
    ) -> Result<bool, AppError> {
        let connection = pool.get_connection();
        let repo = FolderRepository::new(connection);
        repo.link_image(hash, folder_id).await
    }
}
