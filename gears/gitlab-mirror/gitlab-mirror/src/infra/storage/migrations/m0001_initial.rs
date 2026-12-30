use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const POSTGRES: &str = include_str!("m0001_initial/postgres.sql");
const MYSQL: &str = include_str!("m0001_initial/mysql.sql");
const SQLITE: &str = include_str!("m0001_initial/sqlite.sql");

const TABLES: [&str; 5] = [
    "gitlab_mirror__notes",
    "gitlab_mirror__merge_requests",
    "gitlab_mirror__issues",
    "gitlab_mirror__projects",
    "gitlab_mirror__connections",
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        super::run_schema(manager, POSTGRES, MYSQL, SQLITE).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        super::drop_tables(manager, &TABLES).await
    }
}
