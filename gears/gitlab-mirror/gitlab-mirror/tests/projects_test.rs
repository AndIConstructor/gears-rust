#![allow(clippy::unwrap_used)]

mod common;

use chrono::{DateTime, Duration, Utc};
use common::{OTHER_TENANT, TENANT, database, settings};
use gitlab_mirror::domain::connection::Connection;
use gitlab_mirror::domain::error::DomainError;
use gitlab_mirror::domain::project::{Project, ProjectState};
use gitlab_mirror::domain::repo::{ConnectionRepository, ProjectRepository};
use gitlab_mirror::infra::storage::connection_repo::SeaOrmConnectionRepository;
use gitlab_mirror::infra::storage::project_repo::SeaOrmProjectRepository;
use toolkit_security::AccessScope;
use uuid::Uuid;

struct Store {
    connections: SeaOrmConnectionRepository,
    projects: SeaOrmProjectRepository,
}

impl Store {
    async fn new() -> Self {
        let db = database().await;
        Self {
            connections: SeaOrmConnectionRepository::new(db.clone()),
            projects: SeaOrmProjectRepository::new(db),
        }
    }

    async fn connection(&self, tenant_id: Uuid, name: &str) -> Connection {
        let scope = AccessScope::for_tenant(tenant_id);
        self.connections
            .create(&scope, tenant_id, settings(name))
            .await
            .unwrap()
    }

    async fn save(
        &self,
        connection: &Connection,
        projects: Vec<Project>,
    ) -> Result<(), DomainError> {
        self.projects
            .save(
                &AccessScope::for_tenant(TENANT),
                TENANT,
                connection.id,
                connection.version,
                projects,
            )
            .await
    }

    async fn id_at_path(&self, connection: &Connection, path: &str) -> Option<i64> {
        self.projects
            .find_by_path(&AccessScope::for_tenant(TENANT), connection.id, path)
            .await
            .unwrap()
            .map(|project| project.id)
    }

    async fn list(&self, connection: &Connection) -> Vec<Project> {
        self.projects
            .list(&AccessScope::for_tenant(TENANT), connection.id)
            .await
            .unwrap()
    }
}

fn read_at() -> DateTime<Utc> {
    DateTime::from_timestamp(1_798_538_400, 0).unwrap()
}

fn project(id: i64, path: &str) -> Project {
    Project {
        id,
        path_with_namespace: Some(path.to_owned()),
        state: ProjectState::Active,
        gone_at: None,
        visibility: "public".to_owned(),
        default_branch: Some("main".to_owned()),
        data_json: format!(r#"{{"id":{id}}}"#),
        extracted_at: read_at(),
    }
}

#[tokio::test]
async fn a_project_saved_twice_is_one_row_with_the_second_values() {
    let store = Store::new().await;
    let scope = AccessScope::for_tenant(TENANT);
    let work = store.connection(TENANT, "work").await;

    let first = project(7, "a/b");
    store.save(&work, vec![first.clone()]).await.unwrap();
    assert_eq!(store.list(&work).await, [first]);

    let second = Project {
        state: ProjectState::Gone,
        gone_at: Some(read_at() + Duration::hours(1)),
        visibility: "private".to_owned(),
        default_branch: None,
        data_json: r#"{"id":7,"archived":true}"#.to_owned(),
        extracted_at: read_at() + Duration::hours(2),
        ..project(7, "c/b")
    };
    store.save(&work, vec![second.clone()]).await.unwrap();
    assert_eq!(
        store.projects.find_by_id(&scope, work.id, 7).await.unwrap(),
        Some(second.clone())
    );
    assert_eq!(store.list(&work).await, [second]);
    assert_eq!(store.id_at_path(&work, "a/b").await, None);

    assert!(store.projects.delete(&scope, work.id, 7).await.unwrap());
    assert!(!store.projects.delete(&scope, work.id, 7).await.unwrap());
    assert_eq!(store.list(&work).await, []);
}

#[tokio::test]
async fn a_path_is_found_in_any_case_and_shown_as_gitlab_writes_it() {
    let store = Store::new().await;
    let work = store.connection(TENANT, "work").await;
    let runner = project(250_833, "GitLab-org/gitlab-runner");
    store.save(&work, vec![runner.clone()]).await.unwrap();

    for path in [
        "GitLab-org/gitlab-runner",
        "gitlab-org/gitlab-runner",
        "GITLAB-ORG/GITLAB-RUNNER",
    ] {
        assert_eq!(store.id_at_path(&work, path).await, Some(250_833), "{path}");
    }
    assert_eq!(store.list(&work).await, [runner]);
}

#[tokio::test]
async fn a_path_can_change_hands_but_never_belongs_to_two_projects() {
    let store = Store::new().await;
    let work = store.connection(TENANT, "work").await;
    store.save(&work, vec![project(7, "a/b")]).await.unwrap();

    let taken = store.save(&work, vec![project(8, "A/B")]).await;
    assert!(matches!(taken, Err(DomainError::Database(_))));
    assert_eq!(store.list(&work).await, [project(7, "a/b")]);

    store
        .save(&work, vec![project(7, "c/b"), project(8, "a/b")])
        .await
        .unwrap();
    assert_eq!(store.id_at_path(&work, "c/b").await, Some(7));
    assert_eq!(store.id_at_path(&work, "a/b").await, Some(8));

    store
        .save(&work, vec![project(7, "a/b"), project(8, "c/b")])
        .await
        .unwrap();
    assert_eq!(store.id_at_path(&work, "a/b").await, Some(7));
    assert_eq!(store.id_at_path(&work, "c/b").await, Some(8));

    let without_path = |id| Project {
        path_with_namespace: None,
        ..project(id, "")
    };
    store
        .save(&work, vec![without_path(7), without_path(8)])
        .await
        .unwrap();
    store.save(&work, vec![project(9, "a/b")]).await.unwrap();
    assert_eq!(store.id_at_path(&work, "a/b").await, Some(9));
    assert_eq!(store.list(&work).await.len(), 3);
}

#[tokio::test]
async fn an_old_version_or_a_deleted_connection_stores_nothing() {
    let store = Store::new().await;
    let work = store.connection(TENANT, "work").await;

    let old_version = Connection {
        version: work.version - 1,
        ..work.clone()
    };
    let refused = store.save(&old_version, vec![project(7, "a/b")]).await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    assert_eq!(store.list(&work).await, []);

    store
        .connections
        .delete(&AccessScope::for_tenant(TENANT), work.id)
        .await
        .unwrap();
    let refused = store.save(&work, vec![project(7, "a/b")]).await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    assert_eq!(store.list(&work).await, []);
}

#[tokio::test]
async fn the_same_project_id_and_path_can_exist_in_two_connections() {
    let store = Store::new().await;
    let work = store.connection(TENANT, "work").await;
    let lab = store.connection(TENANT, "lab").await;
    let private = Project {
        visibility: "private".to_owned(),
        ..project(5, "a/b")
    };

    store.save(&work, vec![project(5, "a/b")]).await.unwrap();
    store.save(&lab, vec![private.clone()]).await.unwrap();

    assert_eq!(store.list(&work).await, [project(5, "a/b")]);
    assert_eq!(store.list(&lab).await, [private]);
}

#[tokio::test]
async fn a_tenant_cannot_reach_the_project_of_another_tenant() {
    let store = Store::new().await;
    let other_scope = AccessScope::for_tenant(OTHER_TENANT);
    let work = store.connection(TENANT, "work").await;
    store.save(&work, vec![project(7, "a/b")]).await.unwrap();

    let projects = &store.projects;
    assert_eq!(
        projects.find_by_id(&other_scope, work.id, 7).await.unwrap(),
        None
    );
    assert_eq!(
        projects
            .find_by_path(&other_scope, work.id, "a/b")
            .await
            .unwrap(),
        None
    );
    assert_eq!(projects.list(&other_scope, work.id).await.unwrap(), []);
    assert!(!projects.delete(&other_scope, work.id, 7).await.unwrap());
    let refused = projects
        .save(
            &other_scope,
            OTHER_TENANT,
            work.id,
            work.version,
            vec![project(7, "stolen/b")],
        )
        .await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    assert_eq!(store.list(&work).await, [project(7, "a/b")]);
}

#[tokio::test]
async fn a_path_of_more_than_1024_characters_is_refused() {
    let store = Store::new().await;
    let work = store.connection(TENANT, "work").await;

    let longest = project(7, &"a".repeat(1024));
    store.save(&work, vec![longest.clone()]).await.unwrap();
    let refused = store.save(&work, vec![project(8, &"b".repeat(1025))]).await;
    assert!(matches!(refused, Err(DomainError::ProjectPathTooLong)));
    assert_eq!(store.list(&work).await, [longest]);
}
