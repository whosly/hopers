use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 文件夹表：支持无限层级的逻辑目录
        //
        // 采用自增整型主键而非字符串 ID：自增主键在自引用场景下
        // 插入时即可确定父级 ID，无需额外的两阶段写入。
        manager
            .create_table(
                Table::create()
                    .table(Folders::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Folders::Id)
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Folders::Name).string().not_null())
                    // 父文件夹 ID，0 表示位于根目录
                    //
                    // 这里刻意使用哨兵值 0 而不是 NULL：
                    // SQL 的唯一约束把 NULL 视为互不相同，
                    // 用 NULL 作根目录会让 (parent_id, name) 唯一索引失效，
                    // 导致根目录下允许出现重名文件夹。
                    .col(
                        ColumnDef::new(Folders::ParentId)
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Folders::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .to_owned(),
            )
            .await?;

        // 图片与文件夹的关联表
        //
        // 图片以内容哈希为主键（同一份文件全局只存一份），
        // 因此与文件夹是多对多关系：同一张图片可以同时归入多个文件夹。
        manager
            .create_table(
                Table::create()
                    .table(ImageFolders::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(ImageFolders::ImageHash).string().not_null())
                    .col(ColumnDef::new(ImageFolders::FolderId).integer().not_null())
                    .col(
                        ColumnDef::new(ImageFolders::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .to_owned(),
            )
            .await?;

        // 关联表主键：同一图片在同一文件夹下只登记一次
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_image_folders_pk")
                    .table(ImageFolders::Table)
                    .col(ImageFolders::ImageHash)
                    .col(ImageFolders::FolderId)
                    .unique()
                    .to_owned(),
            )
            .await?;

        // 按文件夹查询图片时使用
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_image_folders_folder")
                    .table(ImageFolders::Table)
                    .col(ImageFolders::FolderId)
                    .to_owned(),
            )
            .await?;

        // 列出子文件夹时使用
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_folders_parent")
                    .table(Folders::Table)
                    .col(Folders::ParentId)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(ImageFolders::Table).to_owned())
            .await?;

        manager
            .drop_table(Table::drop().table(Folders::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Folders {
    Table,
    Id,
    Name,
    ParentId,
    CreatedAt,
}

#[derive(DeriveIden)]
enum ImageFolders {
    Table,
    ImageHash,
    FolderId,
    CreatedAt,
}
