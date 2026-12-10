use sea_orm_migration::prelude::*;

mod m20240101_000001_create_images_table;
mod m20241201_000001_create_cache_table;
mod m20260101_000001_create_folders_table;
mod m20260101_000002_add_original_name_to_images;
mod m20260201_000001_create_auth_tables;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20240101_000001_create_images_table::Migration),
            Box::new(m20241201_000001_create_cache_table::Migration),
            Box::new(m20260101_000001_create_folders_table::Migration),
            Box::new(m20260101_000002_add_original_name_to_images::Migration),
            Box::new(m20260201_000001_create_auth_tables::Migration),
        ]
    }
}
