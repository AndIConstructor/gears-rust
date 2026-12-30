#![allow(clippy::unwrap_used)]

mod common;

use chrono::{DateTime, Duration, Utc};
use common::{OTHER_TENANT, TENANT, database, settings};
use gitlab_mirror::domain::connection::Connection;
use gitlab_mirror::domain::error::DomainError;
use gitlab_mirror::domain::issue::Issue;
use gitlab_mirror::domain::merge_request::{MergeRequest, MergeRequestDetails, StoredMergeRequest};
use gitlab_mirror::domain::repo::{ConnectionRepository, IssueRepository, MergeRequestRepository};
use gitlab_mirror::infra::storage::connection_repo::SeaOrmConnectionRepository;
use gitlab_mirror::infra::storage::issue_repo::SeaOrmIssueRepository;
use gitlab_mirror::infra::storage::merge_request_repo::SeaOrmMergeRequestRepository;
use toolkit_security::AccessScope;

const RUNNER: i64 = 250_833;
const GITLAB: i64 = 278_964;

struct Store {
    connections: SeaOrmConnectionRepository,
    issues: SeaOrmIssueRepository,
    merge_requests: SeaOrmMergeRequestRepository,
}

impl Store {
    async fn new() -> Self {
        let db = database().await;
        Self {
            connections: SeaOrmConnectionRepository::new(db.clone()),
            issues: SeaOrmIssueRepository::new(db.clone()),
            merge_requests: SeaOrmMergeRequestRepository::new(db),
        }
    }

    async fn connection(&self, name: &str) -> Connection {
        self.connections
            .create(&AccessScope::for_tenant(TENANT), TENANT, settings(name))
            .await
            .unwrap()
    }

    async fn save(
        &self,
        connection: &Connection,
        merge_requests: Vec<MergeRequest>,
    ) -> Result<(), DomainError> {
        self.merge_requests
            .save(
                &AccessScope::for_tenant(TENANT),
                TENANT,
                connection.id,
                connection.version,
                merge_requests,
            )
            .await
    }

    async fn save_details(
        &self,
        connection: &Connection,
        details: Vec<MergeRequestDetails>,
    ) -> Result<(), DomainError> {
        self.merge_requests
            .save_details(
                &AccessScope::for_tenant(TENANT),
                connection.id,
                connection.version,
                details,
            )
            .await
    }

    async fn list(&self, connection: &Connection, project_id: i64) -> Vec<StoredMergeRequest> {
        self.merge_requests
            .list(&AccessScope::for_tenant(TENANT), connection.id, project_id)
            .await
            .unwrap()
    }

    async fn list_checking(&self, connection: &Connection, project_id: i64) -> Vec<i64> {
        self.merge_requests
            .list_checking(&AccessScope::for_tenant(TENANT), connection.id, project_id)
            .await
            .unwrap()
    }
}

fn read_at() -> DateTime<Utc> {
    DateTime::from_timestamp(1_798_538_400, 0).unwrap()
}

fn merge_request(project_id: i64, iid: i64, id: i64) -> MergeRequest {
    MergeRequest {
        id,
        iid,
        project_id,
        state: "opened".to_owned(),
        created_at: read_at() - Duration::days(2),
        updated_at: read_at() - Duration::milliseconds(382),
        closed_at: None,
        data_json: format!(r#"{{"id":{id},"iid":{iid}}}"#),
        extracted_at: read_at(),
    }
}

fn details(project_id: i64, iid: i64, status: &str) -> MergeRequestDetails {
    MergeRequestDetails {
        iid,
        project_id,
        details_json: r#"{"changes_count":"2"}"#.to_owned(),
        detailed_merge_status: status.to_owned(),
        extracted_at: read_at() + Duration::minutes(1),
    }
}

fn without_details(merge_request: MergeRequest) -> StoredMergeRequest {
    StoredMergeRequest {
        merge_request,
        details_json: None,
        detailed_merge_status: None,
    }
}

#[tokio::test]
async fn a_merge_request_saved_twice_is_one_row_with_the_second_values() {
    let store = Store::new().await;
    let scope = AccessScope::for_tenant(TENANT);
    let work = store.connection("work").await;

    let first = merge_request(RUNNER, 8_292, 593_529_466);
    store.save(&work, vec![first.clone()]).await.unwrap();
    assert_eq!(
        store.list(&work, RUNNER).await,
        [without_details(first.clone())]
    );

    let second = MergeRequest {
        state: "closed".to_owned(),
        updated_at: read_at() + Duration::hours(1),
        closed_at: Some(read_at() + Duration::hours(1)),
        data_json: r#"{"id":593529466,"iid":8292,"draft":true}"#.to_owned(),
        extracted_at: read_at() + Duration::hours(2),
        ..first.clone()
    };
    let new = merge_request(RUNNER, 8_293, 593_529_467);
    store
        .save(&work, vec![new.clone(), first, second.clone()])
        .await
        .unwrap();
    let merge_requests = &store.merge_requests;
    assert_eq!(
        merge_requests
            .find_by_iid(&scope, work.id, RUNNER, 8_292)
            .await
            .unwrap(),
        Some(without_details(second.clone()))
    );
    assert_eq!(
        store.list(&work, RUNNER).await,
        [without_details(second), without_details(new.clone())]
    );

    for deleted in [true, false] {
        assert_eq!(
            merge_requests
                .delete(&scope, work.id, RUNNER, 8_292)
                .await
                .unwrap(),
            deleted
        );
    }
    assert_eq!(store.list(&work, RUNNER).await, [without_details(new)]);
}

#[tokio::test]
async fn saving_a_merge_request_again_keeps_its_details() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let first = merge_request(RUNNER, 8_292, 593_529_466);
    let read = details(RUNNER, 8_292, "mergeable");
    store.save(&work, vec![first.clone()]).await.unwrap();

    store.save_details(&work, vec![read.clone()]).await.unwrap();
    let with_details = |merge_request| StoredMergeRequest {
        merge_request,
        details_json: Some(read.details_json.clone()),
        detailed_merge_status: Some(read.detailed_merge_status.clone()),
    };
    assert_eq!(
        store.list(&work, RUNNER).await,
        [with_details(MergeRequest {
            extracted_at: read.extracted_at,
            ..first.clone()
        })]
    );

    let second = MergeRequest {
        data_json: r#"{"id":593529466,"iid":8292,"draft":true}"#.to_owned(),
        extracted_at: read_at() + Duration::hours(2),
        ..first
    };
    store.save(&work, vec![second.clone()]).await.unwrap();
    assert_eq!(store.list(&work, RUNNER).await, [with_details(second)]);
}

#[tokio::test]
async fn details_of_a_merge_request_that_is_not_stored_create_no_row() {
    let store = Store::new().await;
    let work = store.connection("work").await;

    store
        .save_details(&work, vec![details(RUNNER, 8_292, "checking")])
        .await
        .unwrap();

    assert_eq!(store.list(&work, RUNNER).await, []);
}

#[tokio::test]
async fn merge_requests_with_checking_are_found_until_their_status_changes() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    store
        .save(
            &work,
            vec![
                merge_request(RUNNER, 1, 101),
                merge_request(RUNNER, 2, 102),
                merge_request(RUNNER, 3, 103),
                merge_request(RUNNER, 4, 104),
                merge_request(GITLAB, 1, 201),
            ],
        )
        .await
        .unwrap();
    assert_eq!(store.list_checking(&work, RUNNER).await, [0_i64; 0]);

    store
        .save_details(
            &work,
            vec![
                details(RUNNER, 3, "checking"),
                details(RUNNER, 1, "checking"),
                details(RUNNER, 2, "mergeable"),
                details(GITLAB, 1, "checking"),
            ],
        )
        .await
        .unwrap();
    assert_eq!(store.list_checking(&work, RUNNER).await, [1, 3]);
    assert_eq!(store.list_checking(&work, GITLAB).await, [1]);

    store
        .save_details(&work, vec![details(RUNNER, 1, "mergeable")])
        .await
        .unwrap();
    assert_eq!(store.list_checking(&work, RUNNER).await, [3]);
}

#[tokio::test]
async fn an_issue_and_a_merge_request_with_the_same_number_are_two_items() {
    let store = Store::new().await;
    let scope = AccessScope::for_tenant(TENANT);
    let work = store.connection("work").await;
    let merge_request = merge_request(RUNNER, 1_330, 901);
    let issue = Issue {
        id: 901,
        iid: 1_330,
        project_id: RUNNER,
        state: "closed".to_owned(),
        created_at: read_at(),
        updated_at: read_at(),
        closed_at: Some(read_at()),
        data_json: "{}".to_owned(),
        extracted_at: read_at(),
    };
    store
        .save(&work, vec![merge_request.clone()])
        .await
        .unwrap();
    store
        .issues
        .save(&scope, TENANT, work.id, work.version, vec![issue.clone()])
        .await
        .unwrap();

    assert!(
        store
            .merge_requests
            .delete(&scope, work.id, RUNNER, 1_330)
            .await
            .unwrap()
    );
    assert_eq!(store.list(&work, RUNNER).await, []);
    assert_eq!(
        store.issues.list(&scope, work.id, RUNNER).await.unwrap(),
        [issue]
    );
}

#[tokio::test]
async fn the_same_merge_request_can_be_stored_through_two_connections() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let lab = store.connection("lab").await;
    let stored = merge_request(RUNNER, 8_292, 593_529_466);
    store.save(&work, vec![stored.clone()]).await.unwrap();
    store.save(&lab, vec![stored.clone()]).await.unwrap();

    store
        .save_details(&lab, vec![details(RUNNER, 8_292, "checking")])
        .await
        .unwrap();

    assert_eq!(store.list(&work, RUNNER).await, [without_details(stored)]);
    assert_eq!(store.list_checking(&work, RUNNER).await, [0_i64; 0]);
    assert_eq!(store.list_checking(&lab, RUNNER).await, [8_292]);
}

#[tokio::test]
async fn an_old_version_stores_nothing() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let stored = merge_request(RUNNER, 8_292, 593_529_466);
    store.save(&work, vec![stored.clone()]).await.unwrap();
    let old_version = Connection {
        version: work.version - 1,
        ..work.clone()
    };

    let refused = store
        .save(
            &old_version,
            vec![merge_request(RUNNER, 8_293, 593_529_467)],
        )
        .await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    let refused = store
        .save_details(&old_version, vec![details(RUNNER, 8_292, "checking")])
        .await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));

    assert_eq!(store.list(&work, RUNNER).await, [without_details(stored)]);
}

#[tokio::test]
async fn a_tenant_cannot_reach_the_merge_request_of_another_tenant() {
    let store = Store::new().await;
    let other_scope = AccessScope::for_tenant(OTHER_TENANT);
    let work = store.connection("work").await;
    let checking = details(RUNNER, 8_292, "checking");
    store
        .save(&work, vec![merge_request(RUNNER, 8_292, 593_529_466)])
        .await
        .unwrap();
    store
        .save_details(&work, vec![checking.clone()])
        .await
        .unwrap();
    let before = store.list(&work, RUNNER).await;

    let merge_requests = &store.merge_requests;
    assert_eq!(
        merge_requests
            .find_by_iid(&other_scope, work.id, RUNNER, 8_292)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        merge_requests
            .list(&other_scope, work.id, RUNNER)
            .await
            .unwrap(),
        []
    );
    assert_eq!(
        merge_requests
            .list_checking(&other_scope, work.id, RUNNER)
            .await
            .unwrap(),
        [0_i64; 0]
    );
    assert!(
        !merge_requests
            .delete(&other_scope, work.id, RUNNER, 8_292)
            .await
            .unwrap()
    );
    let refused = merge_requests
        .save_details(&other_scope, work.id, work.version, vec![checking])
        .await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    assert_eq!(store.list(&work, RUNNER).await, before);
}
