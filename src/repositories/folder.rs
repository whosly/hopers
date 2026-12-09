use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder, Statement,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tracing::{debug, info};

use crate::entities::{Folder, ImageFolder, folder, image_folder};
use crate::models::{FolderDeleteResult, FolderInfo, FolderNode};
use crate::repositories::{BaseRepository, Repository};
use crate::utils::AppError;

/// 文件夹仓储接口
#[async_trait]
pub trait FolderRepositoryTrait: Repository {
    /// 列出全部文件夹
    async fn list_all(&self) -> Result<Vec<FolderInfo>, AppError>;

    /// 根据 ID 获取文件夹
    async fn find_by_id(&self, id: i32) -> Result<Option<FolderInfo>, AppError>;

    /// 创建文件夹
    async fn create(&self, name: &str, parent_id: Option<i32>) -> Result<FolderInfo, AppError>;

    /// 重命名文件夹
    async fn rename(&self, id: i32, name: &str) -> Result<bool, AppError>;

    /// 删除文件夹及其所有子文件夹
    async fn delete_tree(&self, id: i32) -> Result<FolderDeleteResult, AppError>;

    /// 将图片关联到文件夹
    async fn link_image(&self, hash: &str, folder_id: i32) -> Result<bool, AppError>;

    /// 解除图片与文件夹的关联
    async fn unlink_image(&self, hash: &str, folder_id: Option<i32>) -> Result<u64, AppError>;
}

/// 文件夹仓储实现
pub struct FolderRepository {
    base: BaseRepository,
}

impl FolderRepository {
    /// 创建新的文件夹仓储实例
    pub fn new(connection: Arc<DatabaseConnection>) -> Self {
        Self {
            base: BaseRepository::new(connection),
        }
    }

    /// 根目录的哨兵父级 ID
    ///
    /// 数据层用 0 表示根目录，接口层用 `None` 表达同一语义，
    /// 两者的转换集中在这里。
    const ROOT_PARENT: i32 = 0;

    /// 数据层父级 ID → 接口层父级 ID
    fn to_api_parent(parent_id: i32) -> Option<i32> {
        if parent_id == Self::ROOT_PARENT {
            None
        } else {
            Some(parent_id)
        }
    }

    /// 统计各文件夹直接包含的图片数量
    async fn image_counts(&self) -> Result<HashMap<i32, i64>, AppError> {
        let connection = self.get_connection();
        let db_backend = connection.get_database_backend();

        let rows = connection
            .query_all(Statement::from_string(
                db_backend,
                "SELECT folder_id, COUNT(*) as cnt FROM image_folders GROUP BY folder_id"
                    .to_owned(),
            ))
            .await
            .map_err(|e| AppError::Internal(format!("统计文件夹图片数失败: {}", e)))?;

        let mut counts = HashMap::new();
        for row in rows {
            let folder_id: i32 = row.try_get("", "folder_id").unwrap_or_default();
            let cnt: i64 = row.try_get("", "cnt").unwrap_or_default();
            counts.insert(folder_id, cnt);
        }
        Ok(counts)
    }

    /// 统计各父目录下的子文件夹数量
    async fn child_counts(&self) -> Result<HashMap<i32, i64>, AppError> {
        let connection = self.get_connection();
        let db_backend = connection.get_database_backend();

        let rows = connection
            .query_all(Statement::from_string(
                db_backend,
                "SELECT parent_id, COUNT(*) as cnt FROM folders WHERE parent_id <> 0 GROUP BY parent_id"
                    .to_owned(),
            ))
            .await
            .map_err(|e| AppError::Internal(format!("统计子文件夹数失败: {}", e)))?;

        let mut counts = HashMap::new();
        for row in rows {
            let parent_id: i32 = row.try_get("", "parent_id").unwrap_or_default();
            let cnt: i64 = row.try_get("", "cnt").unwrap_or_default();
            counts.insert(parent_id, cnt);
        }
        Ok(counts)
    }

    /// 收集指定文件夹及其全部后代文件夹的 ID
    ///
    /// 返回结果按"深度从大到小"排序，便于调用方自底向上删除，
    /// 避免留下孤儿子节点。使用迭代方式逐层展开而非递归查询，
    /// 避免深目录下的查询次数膨胀。
    async fn collect_descendants(&self, root_id: i32) -> Result<Vec<i32>, AppError> {
        let connection = self.get_connection();

        let all = Folder::find()
            .all(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("查询文件夹列表失败: {}", e)))?;

        // 建立父 → 子 的索引
        let mut children_of: HashMap<i32, Vec<i32>> = HashMap::new();
        for f in &all {
            children_of.entry(f.parent_id).or_default().push(f.id);
        }

        let mut collected = Vec::new();
        let mut visited: HashSet<i32> = HashSet::new();
        let mut frontier = vec![root_id];

        while let Some(current) = frontier.pop() {
            if !visited.insert(current) {
                continue;
            }
            collected.push(current);
            if let Some(kids) = children_of.get(&current) {
                frontier.extend(kids.iter().copied());
            }
        }

        // 计算每个节点的深度（根的深度为 1）
        let depth_of = |fid: i32| -> i32 {
            let mut depth = 1;
            let mut current = fid;
            while let Some(f) = all.iter().find(|f| f.id == current) {
                if f.parent_id == Self::ROOT_PARENT {
                    break;
                }
                depth += 1;
                current = f.parent_id;
            }
            depth
        };

        // 深度大的先删
        collected.sort_by_key(|fid| std::cmp::Reverse(depth_of(*fid)));

        Ok(collected)
    }

    /// 由扁平文件夹列表构建树形结构
    fn build_tree(flat: Vec<FolderInfo>) -> Vec<FolderNode> {
        fn build(parent_id: i32, nodes: &mut HashMap<i32, Vec<FolderNode>>) -> Vec<FolderNode> {
            let mut list = nodes.remove(&parent_id).unwrap_or_default();
            for node in list.iter_mut() {
                let children = build(node.id, nodes);
                node.children = children;
            }
            list.sort_by_key(|a| a.name.to_lowercase());
            list
        }

        let mut by_parent: HashMap<i32, Vec<FolderNode>> = HashMap::new();
        for f in flat {
            let parent_key = f.parent_id.unwrap_or(Self::ROOT_PARENT);
            by_parent.entry(parent_key).or_default().push(FolderNode {
                id: f.id,
                name: f.name,
                parent_id: f.parent_id,
                created_at: f.created_at,
                image_count: f.image_count,
                children: Vec::new(),
            });
        }

        build(Self::ROOT_PARENT, &mut by_parent)
    }
}

#[async_trait]
impl Repository for FolderRepository {
    fn get_connection(&self) -> Arc<DatabaseConnection> {
        self.base.get_connection()
    }

    async fn transaction<F, R>(&self, func: F) -> Result<R, AppError>
    where
        F: for<'c> FnOnce(
                &'c sea_orm::DatabaseTransaction,
            ) -> std::pin::Pin<
                Box<dyn std::future::Future<Output = Result<R, sea_orm::DbErr>> + Send + 'c>,
            > + Send,
        R: Send,
    {
        self.base.transaction(func).await
    }
}

#[async_trait]
impl FolderRepositoryTrait for FolderRepository {
    async fn list_all(&self) -> Result<Vec<FolderInfo>, AppError> {
        let connection = self.get_connection();

        let folders = Folder::find()
            .order_by_asc(folder::Column::Name)
            .all(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("查询文件夹列表失败: {}", e)))?;

        let image_counts = self.image_counts().await?;
        let child_counts = self.child_counts().await?;

        Ok(folders
            .into_iter()
            .map(|f| FolderInfo {
                id: f.id,
                name: f.name,
                parent_id: Self::to_api_parent(f.parent_id),
                created_at: f.created_at,
                image_count: image_counts.get(&f.id).copied().unwrap_or(0),
                child_count: child_counts.get(&f.id).copied().unwrap_or(0),
            })
            .collect())
    }

    async fn find_by_id(&self, id: i32) -> Result<Option<FolderInfo>, AppError> {
        let connection = self.get_connection();

        let folder = Folder::find_by_id(id)
            .one(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("查询文件夹失败: {}", e)))?;

        let Some(f) = folder else {
            return Ok(None);
        };

        let image_counts = self.image_counts().await?;
        let child_counts = self.child_counts().await?;

        Ok(Some(FolderInfo {
            id: f.id,
            name: f.name,
            parent_id: Self::to_api_parent(f.parent_id),
            created_at: f.created_at,
            image_count: image_counts.get(&f.id).copied().unwrap_or(0),
            child_count: child_counts.get(&f.id).copied().unwrap_or(0),
        }))
    }

    async fn create(&self, name: &str, parent_id: Option<i32>) -> Result<FolderInfo, AppError> {
        let connection = self.get_connection();

        let parent_key = parent_id.unwrap_or(Self::ROOT_PARENT);

        // 父目录必须存在（根目录是哨兵值，无需校验）
        if parent_key != Self::ROOT_PARENT {
            let exists = Folder::find_by_id(parent_key)
                .one(&*connection)
                .await
                .map_err(|e| AppError::Internal(format!("校验父文件夹失败: {}", e)))?;
            if exists.is_none() {
                return Err(AppError::BadRequest("父文件夹不存在".to_owned()));
            }
        }

        // 同一父目录下不允许重名
        let duplicate = Folder::find()
            .filter(folder::Column::ParentId.eq(parent_key))
            .filter(folder::Column::Name.eq(name))
            .one(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("校验文件夹名称失败: {}", e)))?;
        if duplicate.is_some() {
            return Err(AppError::BadRequest(
                "同级目录下已存在同名文件夹".to_owned(),
            ));
        }

        let model = folder::ActiveModel {
            id: sea_orm::ActiveValue::NotSet,
            name: sea_orm::Set(name.to_owned()),
            parent_id: sea_orm::Set(parent_key),
            created_at: sea_orm::Set(Utc::now()),
        };

        let result = model
            .insert(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("创建文件夹失败: {}", e)))?;

        info!("文件夹创建成功: id={} name={}", result.id, result.name);

        Ok(FolderInfo {
            id: result.id,
            name: result.name,
            parent_id: Self::to_api_parent(result.parent_id),
            created_at: result.created_at,
            image_count: 0,
            child_count: 0,
        })
    }

    async fn rename(&self, id: i32, name: &str) -> Result<bool, AppError> {
        let connection = self.get_connection();

        let Some(target) = Folder::find_by_id(id)
            .one(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("查询文件夹失败: {}", e)))?
        else {
            return Ok(false);
        };

        // 同一父目录下不允许重名（排除自身）
        let duplicate = Folder::find()
            .filter(folder::Column::ParentId.eq(target.parent_id))
            .filter(folder::Column::Name.eq(name))
            .filter(folder::Column::Id.ne(id))
            .one(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("校验文件夹名称失败: {}", e)))?;
        if duplicate.is_some() {
            return Err(AppError::BadRequest(
                "同级目录下已存在同名文件夹".to_owned(),
            ));
        }

        let mut active: folder::ActiveModel = target.into();
        active.name = sea_orm::Set(name.to_owned());
        active
            .update(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("重命名文件夹失败: {}", e)))?;

        info!("文件夹重命名成功: id={} name={}", id, name);
        Ok(true)
    }

    async fn delete_tree(&self, id: i32) -> Result<FolderDeleteResult, AppError> {
        let start = std::time::Instant::now();
        let connection = self.get_connection();

        let Some(target) = Folder::find_by_id(id)
            .one(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("查询文件夹失败: {}", e)))?
        else {
            return Err(AppError::BadRequest("文件夹不存在".to_owned()));
        };

        let ids = self.collect_descendants(id).await?;

        // 先解除图片关联：图片本身保留，只是不再归属任何已删除的目录
        let unlinked = ImageFolder::delete_many()
            .filter(image_folder::Column::FolderId.is_in(ids.clone()))
            .exec(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("解除图片关联失败: {}", e)))?
            .rows_affected;

        // 自底向上删除，避免留下孤儿子节点
        for fid in &ids {
            Folder::delete_by_id(*fid)
                .exec(&*connection)
                .await
                .map_err(|e| AppError::Internal(format!("删除文件夹失败: {}", e)))?;
        }

        info!(
            "文件夹删除完成: id={} 共删除 {} 个目录，解除 {} 个图片关联",
            target.id,
            ids.len(),
            unlinked
        );

        Ok(FolderDeleteResult {
            deleted_folders: ids.len() as u64,
            unlinked_images: unlinked,
            duration_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn link_image(&self, hash: &str, folder_id: i32) -> Result<bool, AppError> {
        let connection = self.get_connection();

        // 目标文件夹必须存在
        let exists = Folder::find_by_id(folder_id)
            .one(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("校验目标文件夹失败: {}", e)))?;
        if exists.is_none() {
            return Err(AppError::BadRequest("目标文件夹不存在".to_owned()));
        }

        // 已建立关联则直接返回，避免唯一索引冲突
        let existing = ImageFolder::find_by_id((hash.to_owned(), folder_id))
            .one(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("查询图片关联失败: {}", e)))?;
        if existing.is_some() {
            return Ok(false);
        }

        let model = image_folder::ActiveModel {
            image_hash: sea_orm::Set(hash.to_owned()),
            folder_id: sea_orm::Set(folder_id),
            created_at: sea_orm::Set(Utc::now()),
        };

        model
            .insert(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("建立图片关联失败: {}", e)))?;

        debug!("图片已关联到文件夹: {} -> {}", hash, folder_id);
        Ok(true)
    }

    async fn unlink_image(&self, hash: &str, folder_id: Option<i32>) -> Result<u64, AppError> {
        let connection = self.get_connection();

        let mut query = ImageFolder::delete_many().filter(image_folder::Column::ImageHash.eq(hash));
        if let Some(fid) = folder_id {
            query = query.filter(image_folder::Column::FolderId.eq(fid));
        }

        let affected = query
            .exec(&*connection)
            .await
            .map_err(|e| AppError::Internal(format!("解除图片关联失败: {}", e)))?
            .rows_affected;

        debug!("已解除 {} 个图片关联: {}", affected, hash);
        Ok(affected)
    }
}

/// 构造文件夹树
pub fn build_folder_tree(folders: Vec<FolderInfo>) -> Vec<FolderNode> {
    FolderRepository::build_tree(folders)
}
