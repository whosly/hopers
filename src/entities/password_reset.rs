use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 密码重置令牌实体
///
/// 令牌只存哈希，且带过期时间与使用标记：
/// 用过一次即失效，防止重放。
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "password_resets")]
pub struct Model {
    /// 记录 ID
    #[sea_orm(primary_key)]
    pub id: i32,

    /// 所属账号 ID
    pub user_id: i32,

    /// 令牌哈希，不是令牌本身
    pub token_hash: String,

    /// 发起请求的客户端 IP，用于审计
    pub client_ip: String,

    /// 创建时间
    pub created_at: DateTime<Utc>,

    /// 过期时间
    pub expires_at: DateTime<Utc>,

    /// 使用时间，None 表示未使用
    pub used_at: Option<DateTime<Utc>>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// 令牌是否已过期
    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        self.expires_at <= now
    }

    /// 令牌是否已使用
    pub fn is_used(&self) -> bool {
        self.used_at.is_some()
    }

    /// 令牌是否仍可用
    pub fn is_usable(&self, now: DateTime<Utc>) -> bool {
        !self.is_used() && !self.is_expired(now)
    }
}
