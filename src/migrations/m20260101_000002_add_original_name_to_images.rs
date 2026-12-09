use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 图片的原始文件名
        //
        // 文件在磁盘上按内容哈希寻址，原始文件名不参与寻址，仅作为元信息
        // 保留：既用于后台列表展示，也用于按文件名模糊搜索。
        //
        // 存量图片上传时没有记录过文件名，列可空并保持 NULL，
        // 这样"未记录"与"记录了空名字"两种状态可以区分。
        //
        // SQLite 的 ADD COLUMN 不支持 IF NOT EXISTS，这里先查列是否存在，
        // 保证迁移可重放。MySQL / PostgreSQL 的行为与此处一致。
        if manager.has_column("images", "original_name").await? {
            return Ok(());
        }

        manager
            .alter_table(
                Table::alter()
                    .table(Images::Table)
                    .add_column(ColumnDef::new(Images::OriginalName).string().null())
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Images::Table)
                    .drop_column(Images::OriginalName)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }
}

#[derive(DeriveIden)]
enum Images {
    Table,
    OriginalName,
}
