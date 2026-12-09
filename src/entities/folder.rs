use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 文件夹实体
///
/// 目录是逻辑结构：图片文件始终按内容哈希分片存放在磁盘上，
/// 文件夹只负责组织与检索，不改变文件的物理位置。
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "folders")]
pub struct Model {
    /// 文件夹 ID（自增主键）
    #[sea_orm(primary_key)]
    pub id: i32,

    /// 文件夹名称
    pub name: String,

    /// 父文件夹 ID，0 表示位于根目录
    pub parent_id: i32,

    /// 创建时间
    pub created_at: DateTime<Utc>,
}

/// 关系枚举
///
/// 文件夹的自引用关系（`parent_id` → `id`）不通过 SeaORM 的关系派生表达：
/// 自引用会要求 `Entity: Related<Entity>`，而派生宏与手写实现无法共存。
/// 父子关系的查询由仓储层用显式条件完成，无需 ORM 关系支持。
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
