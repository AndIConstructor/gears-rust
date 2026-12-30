#![allow(clippy::unwrap_used)]

use gitlab_mirror::infra::storage::migrations::Migrator;
use sea_orm_migration::sea_orm::Database;
use sea_orm_migration::{MigratorTrait, SchemaManager};

const TABLES: [&str; 5] = [
    "gitlab_mirror__connections",
    "gitlab_mirror__projects",
    "gitlab_mirror__issues",
    "gitlab_mirror__merge_requests",
    "gitlab_mirror__notes",
];

#[tokio::test]
async fn the_migration_applies_and_rolls_back_on_a_clean_database() {
    let conn = Database::connect("sqlite::memory:").await.unwrap();
    let manager = SchemaManager::new(&conn);

    Migrator::up(&conn, None).await.unwrap();
    for table in TABLES {
        assert!(
            manager.has_table(table).await.unwrap(),
            "{table} is missing"
        );
    }

    Migrator::down(&conn, None).await.unwrap();
    for table in TABLES {
        assert!(!manager.has_table(table).await.unwrap(), "{table} is left");
    }
}
