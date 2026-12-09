use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 图片与文件夹的关联实体
///
/// 图片以内容哈希为主键（同一份文件在磁盘上只存一份），
/// 因此图片与文件夹是多对多关系：同一张图片可以被归入多个文件夹，
/// 每个文件夹关联独立地记录它。
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "image_folders")]
pub struct Model {
    /// 图片哈希
    #[sea_orm(primary_key, auto_increment = false)]
    pub image_hash: String,

    /// 文件夹 ID
    #[sea_orm(primary_key, auto_increment = false)]
    pub folder_id: i32,

    /// 关联创建时间
    pub created_at: DateTime<Utc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
