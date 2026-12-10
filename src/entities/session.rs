use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 会话实体
///
/// 会话令牌只存哈希：数据库泄露时拿不到可直接使用的凭据。
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "sessions")]
pub struct Model {
    /// 会话 ID
    #[sea_orm(primary_key)]
    pub id: i32,

    /// 所属账号 ID
    pub user_id: i32,

    /// 令牌哈希，不是令牌本身
    pub token_hash: String,

    /// 客户端 IP，用于审计
    pub client_ip: String,

    /// 浏览器标识，仅作展示
    pub user_agent: String,

    /// 创建时间
    pub created_at: DateTime<Utc>,

    /// 过期时间
    pub expires_at: DateTime<Utc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// 会话是否已过期
    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        self.expires_at <= now
    }
}
