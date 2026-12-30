#![allow(clippy::unwrap_used)]

mod common;

use std::slice;

use chrono::{DateTime, Duration, Utc};
use common::{OTHER_TENANT, TENANT, database, settings};
use gitlab_mirror::domain::connection::Connection;
use gitlab_mirror::domain::error::DomainError;
use gitlab_mirror::domain::issue::Issue;
use gitlab_mirror::domain::repo::{ConnectionRepository, IssueRepository};
use gitlab_mirror::infra::storage::connection_repo::SeaOrmConnectionRepository;
use gitlab_mirror::infra::storage::issue_repo::SeaOrmIssueRepository;
use toolkit_security::AccessScope;

const RUNNER: i64 = 250_833;
const GITLAB: i64 = 278_964;

struct Store {
    connections: SeaOrmConnectionRepository,
    issues: SeaOrmIssueRepository,
}

impl Store {
    async fn new() -> Self {
        let db = database().await;
        Self {
            connections: SeaOrmConnectionRepository::new(db.clone()),
            issues: SeaOrmIssueRepository::new(db),
        }
    }

    async fn connection(&self, name: &str) -> Connection {
        self.connections
            .create(&AccessScope::for_tenant(TENANT), TENANT, settings(name))
            .await
            .unwrap()
    }

    async fn save(&self, connection: &Connection, issues: Vec<Issue>) -> Result<(), DomainError> {
        self.issues
            .save(
                &AccessScope::for_tenant(TENANT),
                TENANT,
                connection.id,
                connection.version,
                issues,
            )
            .await
    }

    async fn list(&self, connection: &Connection, project_id: i64) -> Vec<Issue> {
        self.issues
            .list(&AccessScope::for_tenant(TENANT), connection.id, project_id)
            .await
            .unwrap()
    }
}

fn read_at() -> DateTime<Utc> {
    DateTime::from_timestamp(1_798_538_400, 0).unwrap()
}

fn issue(project_id: i64, iid: i64, id: i64) -> Issue {
    Issue {
        id,
        iid,
        project_id,
        state: "opened".to_owned(),
        created_at: read_at() - Duration::days(2),
        updated_at: read_at() - Duration::milliseconds(382),
        closed_at: None,
        data_json: format!(r#"{{"id":{id},"iid":{iid},"confidential":false}}"#),
        extracted_at: read_at(),
    }
}

#[tokio::test]
async fn an_issue_saved_twice_is_one_row_with_the_second_values() {
    let store = Store::new().await;
    let scope = AccessScope::for_tenant(TENANT);
    let work = store.connection("work").await;

    let first = issue(RUNNER, 40_900, 214_920_852);
    store.save(&work, vec![first.clone()]).await.unwrap();
    assert_eq!(store.list(&work, RUNNER).await, slice::from_ref(&first));

    let second = Issue {
        state: "closed".to_owned(),
        updated_at: read_at() + Duration::hours(1),
        closed_at: Some(read_at() + Duration::hours(1)),
        data_json: r#"{"id":214920852,"iid":40900,"confidential":true}"#.to_owned(),
        extracted_at: read_at() + Duration::hours(2),
        ..first
    };
    let new = issue(RUNNER, 40_901, 214_920_853);
    store
        .save(&work, vec![new.clone(), second.clone()])
        .await
        .unwrap();
    let issues = &store.issues;
    assert_eq!(
        issues
            .find_by_iid(&scope, work.id, RUNNER, 40_900)
            .await
            .unwrap(),
        Some(second.clone())
    );
    assert_eq!(store.list(&work, RUNNER).await, [second, new.clone()]);

    for deleted in [true, false] {
        assert_eq!(
            issues
                .delete(&scope, work.id, RUNNER, 40_900)
                .await
                .unwrap(),
            deleted
        );
    }
    assert_eq!(store.list(&work, RUNNER).await, [new]);
}

#[tokio::test]
async fn an_issue_that_comes_twice_in_one_save_keeps_the_last_values() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let opened = issue(RUNNER, 40_900, 214_920_852);
    let closed = Issue {
        state: "closed".to_owned(),
        closed_at: Some(read_at()),
        ..opened.clone()
    };

    store
        .save(&work, vec![opened, closed.clone()])
        .await
        .unwrap();

    assert_eq!(store.list(&work, RUNNER).await, [closed]);
}

#[tokio::test]
async fn the_same_number_in_two_projects_is_two_issues() {
    let store = Store::new().await;
    let scope = AccessScope::for_tenant(TENANT);
    let work = store.connection("work").await;
    let in_runner = issue(RUNNER, 1_330, 901);
    let in_gitlab = issue(GITLAB, 1_330, 902);
    store.save(&work, vec![in_runner.clone()]).await.unwrap();
    store
        .save(&work, vec![in_runner.clone(), in_gitlab.clone()])
        .await
        .unwrap();

    assert_eq!(store.list(&work, RUNNER).await, [in_runner]);
    assert_eq!(store.list(&work, GITLAB).await, slice::from_ref(&in_gitlab));

    assert!(
        store
            .issues
            .delete(&scope, work.id, RUNNER, 1_330)
            .await
            .unwrap()
    );
    assert_eq!(store.list(&work, RUNNER).await, []);
    assert_eq!(store.list(&work, GITLAB).await, [in_gitlab]);
}

#[tokio::test]
async fn the_same_issue_can_be_stored_through_two_connections() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let lab = store.connection("lab").await;
    let in_work = issue(RUNNER, 40_900, 214_920_852);
    let in_lab = Issue {
        state: "closed".to_owned(),
        ..in_work.clone()
    };

    store.save(&work, vec![in_work.clone()]).await.unwrap();
    store.save(&lab, vec![in_lab.clone()]).await.unwrap();

    assert_eq!(store.list(&work, RUNNER).await, [in_work]);
    assert_eq!(store.list(&lab, RUNNER).await, [in_lab]);
}

#[tokio::test]
async fn an_old_version_stores_nothing() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let stored = issue(RUNNER, 40_900, 214_920_852);
    store.save(&work, vec![stored.clone()]).await.unwrap();

    let old_version = Connection {
        version: work.version - 1,
        ..work.clone()
    };
    let closed = Issue {
        state: "closed".to_owned(),
        ..stored.clone()
    };
    let refused = store
        .save(
            &old_version,
            vec![closed, issue(RUNNER, 40_901, 214_920_853)],
        )
        .await;

    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    assert_eq!(store.list(&work, RUNNER).await, [stored]);
}

#[tokio::test]
async fn a_tenant_cannot_reach_the_issue_of_another_tenant() {
    let store = Store::new().await;
    let other_scope = AccessScope::for_tenant(OTHER_TENANT);
    let work = store.connection("work").await;
    let stored = issue(RUNNER, 40_900, 214_920_852);
    store.save(&work, vec![stored.clone()]).await.unwrap();

    let issues = &store.issues;
    assert_eq!(
        issues
            .find_by_iid(&other_scope, work.id, RUNNER, 40_900)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        issues.list(&other_scope, work.id, RUNNER).await.unwrap(),
        []
    );
    assert!(
        !issues
            .delete(&other_scope, work.id, RUNNER, 40_900)
            .await
            .unwrap()
    );
    let refused = issues
        .save(
            &other_scope,
            OTHER_TENANT,
            work.id,
            work.version,
            vec![stored.clone()],
        )
        .await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    assert_eq!(store.list(&work, RUNNER).await, [stored]);
}
