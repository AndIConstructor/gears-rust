#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use gitlab_mirror::domain::connection::{ConnectionSettings, ConnectionState};
use gitlab_mirror::domain::error::DomainError;
use gitlab_mirror::domain::repo::ConnectionRepository;
use gitlab_mirror::domain::validate::validate_connection_name;
use gitlab_mirror::infra::storage::connection_repo::SeaOrmConnectionRepository;
use gitlab_mirror::infra::storage::migrations::Migrator;
use sea_orm_migration::MigratorTrait;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::{ConnectOpts, DBProvider, connect_db};
use toolkit_security::AccessScope;
use uuid::Uuid;

const TENANT: Uuid = Uuid::from_u128(1);
const OTHER_TENANT: Uuid = Uuid::from_u128(2);

async fn repository() -> SeaOrmConnectionRepository {
    let options = ConnectOpts {
        max_conns: Some(1),
        min_conns: Some(1),
        ..Default::default()
    };
    let db = connect_db("sqlite::memory:", options).await.unwrap();
    run_migrations_for_testing(&db, Migrator::migrations())
        .await
        .unwrap();
    SeaOrmConnectionRepository::new(Arc::new(DBProvider::new(db)))
}

fn settings(name: &str) -> ConnectionSettings {
    ConnectionSettings {
        name: name.to_owned(),
        server_url: "https://gitlab.com".to_owned(),
        credential_key: "gitlab-token".to_owned(),
    }
}

#[tokio::test]
async fn a_created_connection_can_be_read_changed_and_deleted() {
    let repository = repository().await;
    let scope = AccessScope::for_tenant(TENANT);

    let created = repository
        .create(&scope, TENANT, settings("work"))
        .await
        .unwrap();
    assert_eq!(created.settings, settings("work"));
    assert_eq!(created.version, 1);
    assert_eq!(created.state, ConnectionState::Active);
    assert_eq!(
        repository.find_by_name(&scope, "work").await.unwrap(),
        Some(created.clone())
    );

    let new_settings = ConnectionSettings {
        name: "research".to_owned(),
        server_url: "https://gitlab.example.com".to_owned(),
        credential_key: "research-token".to_owned(),
    };
    let updated = repository
        .update(&scope, created.id, new_settings.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.id, created.id);
    assert_eq!(updated.settings, new_settings);
    assert_eq!(updated.version, 1);
    assert_eq!(repository.list(&scope).await.unwrap(), [updated]);

    assert!(repository.delete(&scope, created.id).await.unwrap());
    assert!(!repository.delete(&scope, created.id).await.unwrap());
    assert_eq!(repository.list(&scope).await.unwrap(), []);
}

#[tokio::test]
async fn a_name_is_unique_inside_one_tenant_and_keeps_its_case() {
    let repository = repository().await;
    let scope = AccessScope::for_tenant(TENANT);
    let other_scope = AccessScope::for_tenant(OTHER_TENANT);

    repository
        .create(&scope, TENANT, settings("work"))
        .await
        .unwrap();
    let upper_case = repository
        .create(&scope, TENANT, settings("Work"))
        .await
        .unwrap();
    repository
        .create(&other_scope, OTHER_TENANT, settings("work"))
        .await
        .unwrap();

    let second_work = repository.create(&scope, TENANT, settings("work")).await;
    assert!(matches!(
        second_work,
        Err(DomainError::ConnectionExists { name }) if name == "work"
    ));
    let renamed_to_work = repository
        .update(&scope, upper_case.id, settings("work"))
        .await;
    assert!(matches!(
        renamed_to_work,
        Err(DomainError::ConnectionExists { name }) if name == "work"
    ));
    assert_eq!(repository.list(&scope).await.unwrap().len(), 2);
    assert_eq!(repository.list(&other_scope).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_tenant_cannot_reach_the_connection_of_another_tenant() {
    let repository = repository().await;
    let scope = AccessScope::for_tenant(TENANT);
    let other_scope = AccessScope::for_tenant(OTHER_TENANT);
    let connection = repository
        .create(&scope, TENANT, settings("work"))
        .await
        .unwrap();

    assert_eq!(
        repository.find_by_name(&other_scope, "work").await.unwrap(),
        None
    );
    assert_eq!(
        repository
            .update(&other_scope, connection.id, settings("stolen"))
            .await
            .unwrap(),
        None
    );
    assert!(
        !repository
            .delete(&other_scope, connection.id)
            .await
            .unwrap()
    );
    assert!(matches!(
        repository
            .create(&other_scope, TENANT, settings("planted"))
            .await,
        Err(DomainError::Forbidden(_))
    ));
    assert_eq!(repository.list(&scope).await.unwrap(), [connection]);
}

#[test]
fn only_allowed_names_are_accepted() {
    let longest = "a".repeat(255);
    for allowed in ["work", "Work", "my_gitlab.2", "7-eleven", "V1", &longest] {
        validate_connection_name(allowed).unwrap();
    }

    let too_long = "a".repeat(256);
    for refused in [
        "",
        "v1",
        "..",
        "-work",
        "_work",
        "my work",
        "a/b",
        "a%2Fb",
        "caf\u{e9}",
        &too_long,
    ] {
        assert!(
            matches!(
                validate_connection_name(refused),
                Err(DomainError::InvalidConnectionName)
            ),
            "'{refused}' must be refused"
        );
    }
}
