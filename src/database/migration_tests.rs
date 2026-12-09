//! 数据库迁移一致性测试
//!
//! 实体（SeaORM Model）与迁移（表结构）之间的字段不一致，
//! 只会在运行时以 `no such column` 的形式暴露，且报错位置远离真正的疏漏点。
//! 这里在建库后直接比对两者，让问题在开发期就暴露。

use chrono::Utc;
use sea_orm::{ActiveValue::Set, Database, DatabaseConnection, DbErr};
use sea_orm::{EntityTrait, IdenStatic, Iterable};
use sea_orm_migration::{MigratorTrait, SchemaManager};

use crate::entities::ImageFolder;
use crate::entities::image_folder;
use crate::migrations::Migrator;

/// 在内存 SQLite 上执行全部迁移，返回连接
async fn migrated_connection() -> Result<DatabaseConnection, DbErr> {
    let db = Database::connect("sqlite::memory:").await?;
    Migrator::up(&db, None).await?;
    Ok(db)
}

/// 断言实体的每个字段在迁移出来的表里都有对应列
async fn assert_entity_columns_exist<E>(db: &DatabaseConnection, table: &str)
where
    E: EntityTrait,
{
    let manager = SchemaManager::new(db);

    assert!(
        manager.has_table(table).await.expect("检查表是否存在失败"),
        "表 {table} 不存在，迁移可能未正确执行"
    );

    for column in E::Column::iter() {
        let name = column.as_str();
        assert!(
            manager
                .has_column(table, name)
                .await
                .expect("检查列是否存在失败"),
            "表 {table} 缺少列 {name}，实体与迁移定义不一致"
        );
    }
}

#[tokio::test]
async fn folders_table_matches_entity() {
    let db = migrated_connection().await.expect("迁移执行失败");

    assert_entity_columns_exist::<crate::entities::Folder>(&db, "folders").await;
}

#[tokio::test]
async fn image_folders_table_matches_entity() {
    let db = migrated_connection().await.expect("迁移执行失败");

    assert_entity_columns_exist::<ImageFolder>(&db, "image_folders").await;
}

#[tokio::test]
async fn images_table_still_intact() {
    let db = migrated_connection().await.expect("迁移执行失败");

    assert_entity_columns_exist::<crate::entities::Image>(&db, "images").await;
}

#[tokio::test]
async fn cache_table_still_intact() {
    let db = migrated_connection().await.expect("迁移执行失败");

    assert_entity_columns_exist::<crate::entities::Cache>(&db, "cache").await;
}

/// 关联表要能真实写入并按复合主键查回。
///
/// 迁移漏掉 `created_at` 这类字段时，写入就会直接报 `no such column`，
/// 这个用例能在开发期把它暴露出来。
#[tokio::test]
async fn image_folder_link_roundtrip() {
    let db = migrated_connection().await.expect("迁移执行失败");

    let now = Utc::now();
    let link = image_folder::ActiveModel {
        image_hash: Set("abc123".to_owned()),
        folder_id: Set(7),
        created_at: Set(now),
    };

    ImageFolder::insert(link)
        .exec(&db)
        .await
        .expect("写入图片与文件夹的关联失败");

    let found = ImageFolder::find_by_id(("abc123".to_owned(), 7))
        .one(&db)
        .await
        .expect("查询关联失败")
        .expect("关联不存在");

    assert_eq!(found.image_hash, "abc123");
    assert_eq!(found.folder_id, 7);
    assert_eq!(found.created_at.timestamp(), now.timestamp());
}
