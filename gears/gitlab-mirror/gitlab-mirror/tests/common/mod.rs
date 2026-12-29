use std::sync::Arc;

use gitlab_mirror::domain::connection::ConnectionSettings;
use gitlab_mirror::infra::storage::migrations::Migrator;
use sea_orm_migration::MigratorTrait;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::{ConnectOpts, DBProvider, DbError, connect_db};
use uuid::Uuid;

pub const TENANT: Uuid = Uuid::from_u128(1);
pub const OTHER_TENANT: Uuid = Uuid::from_u128(2);

pub async fn database() -> Arc<DBProvider<DbError>> {
    let options = ConnectOpts {
        max_conns: Some(1),
        min_conns: Some(1),
        ..Default::default()
    };
    let db = connect_db("sqlite::memory:", options).await.unwrap();
    run_migrations_for_testing(&db, Migrator::migrations())
        .await
        .unwrap();
    Arc::new(DBProvider::new(db))
}

pub fn settings(name: &str) -> ConnectionSettings {
    ConnectionSettings {
        name: name.to_owned(),
        server_url: "https://gitlab.com".to_owned(),
        credential_key: "gitlab-token".to_owned(),
    }
}
