use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 管理员账号实体
///
/// 当前版本只启用一个管理员账号，字段按多用户设计：
/// 后续加多角色时不需要改表结构。
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "users")]
pub struct Model {
    /// 账号 ID
    #[sea_orm(primary_key)]
    pub id: i32,

    /// 登录用户名
    pub username: String,

    /// 邮箱，用于找回密码
    pub email: String,

    /// 密码哈希（argon2 PHC 格式），绝不存明文
    pub password_hash: String,

    /// 角色标识，当前仅有 admin
    pub role: String,

    /// 账号状态：active / disabled
    pub status: String,

    /// 连续登录失败次数
    pub failed_attempts: i32,

    /// 锁定截止时间，None 表示未锁定
    pub locked_until: Option<DateTime<Utc>>,

    /// 最近一次登录时间
    pub last_login_at: Option<DateTime<Utc>>,

    /// 创建时间
    pub created_at: DateTime<Utc>,

    /// 更新时间
    pub updated_at: DateTime<Utc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

/// 账号状态取值
pub mod status {
    /// 正常可用
    pub const ACTIVE: &str = "active";
    /// 已停用，不能登录
    pub const DISABLED: &str = "disabled";
}

impl Model {
    /// 账号是否处于锁定状态
    pub fn is_locked(&self, now: DateTime<Utc>) -> bool {
        self.locked_until.is_some_and(|until| until > now)
    }

    /// 账号是否可用
    ///
    /// 状态为 `disabled` 的账号不可用。
    /// 其余状态按可用处理：新增状态值时不会意外锁死管理员。
    pub fn is_active(&self) -> bool {
        !self.is_disabled()
    }

    /// 账号是否已停用
    pub fn is_disabled(&self) -> bool {
        self.status == status::DISABLED
    }
}
