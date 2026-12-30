#![allow(clippy::unwrap_used)]

mod common;

use std::slice;

use chrono::{DateTime, Duration, Utc};
use common::{OTHER_TENANT, TENANT, database, settings};
use gitlab_mirror::domain::connection::Connection;
use gitlab_mirror::domain::error::DomainError;
use gitlab_mirror::domain::item::{ItemRef, ItemType};
use gitlab_mirror::domain::note::{Note, Noteable};
use gitlab_mirror::domain::repo::{ConnectionRepository, NoteRepository};
use gitlab_mirror::infra::storage::connection_repo::SeaOrmConnectionRepository;
use gitlab_mirror::infra::storage::note_repo::SeaOrmNoteRepository;
use toolkit_security::AccessScope;

const RUNNER: i64 = 250_833;
const GITLAB: i64 = 278_964;

struct Store {
    connections: SeaOrmConnectionRepository,
    notes: SeaOrmNoteRepository,
}

impl Store {
    async fn new() -> Self {
        let db = database().await;
        Self {
            connections: SeaOrmConnectionRepository::new(db.clone()),
            notes: SeaOrmNoteRepository::new(db),
        }
    }

    async fn connection(&self, name: &str) -> Connection {
        self.connections
            .create(&AccessScope::for_tenant(TENANT), TENANT, settings(name))
            .await
            .unwrap()
    }

    async fn save(&self, connection: &Connection, notes: Vec<Note>) -> Result<(), DomainError> {
        self.notes
            .save(
                &AccessScope::for_tenant(TENANT),
                TENANT,
                connection.id,
                connection.version,
                notes,
            )
            .await
    }

    async fn replace(
        &self,
        connection: &Connection,
        noteable: Noteable,
        notes: Vec<Note>,
    ) -> Result<(), DomainError> {
        self.notes
            .replace(
                &AccessScope::for_tenant(TENANT),
                TENANT,
                connection.id,
                connection.version,
                noteable,
                notes,
            )
            .await
    }

    async fn list(&self, connection: &Connection, noteable: Noteable) -> Vec<Note> {
        self.notes
            .list(&AccessScope::for_tenant(TENANT), connection.id, noteable)
            .await
            .unwrap()
    }
}

fn read_at() -> DateTime<Utc> {
    DateTime::from_timestamp(1_798_538_400, 0).unwrap()
}

fn issue(project_id: i64, iid: i64) -> Noteable {
    Noteable {
        project_id,
        item: ItemRef {
            item_type: ItemType::Issue,
            iid,
        },
    }
}

fn merge_request(project_id: i64, iid: i64) -> Noteable {
    Noteable {
        project_id,
        item: ItemRef {
            item_type: ItemType::MergeRequest,
            iid,
        },
    }
}

fn note(id: i64, noteable: Noteable) -> Note {
    Note {
        id,
        noteable,
        discussion_id: format!("{id:040x}"),
        note_type: None,
        system: false,
        author_id: Some(39_912_584),
        created_at: read_at() - Duration::hours(1),
        updated_at: read_at() - Duration::hours(1),
        data_json: format!(r#"{{"id":{id},"body":"first"}}"#),
        extracted_at: read_at(),
    }
}

#[tokio::test]
async fn a_note_saved_twice_is_one_row_with_the_second_values() {
    let store = Store::new().await;
    let scope = AccessScope::for_tenant(TENANT);
    let work = store.connection("work").await;
    let merge_request = merge_request(RUNNER, 8_292);

    let first = note(4_545_155_180, merge_request);
    store.save(&work, vec![first.clone()]).await.unwrap();
    assert_eq!(
        store.list(&work, merge_request).await,
        slice::from_ref(&first)
    );

    let second = Note {
        note_type: Some("DiscussionNote".to_owned()),
        system: true,
        author_id: None,
        updated_at: read_at() + Duration::hours(1),
        data_json: r#"{"id":4545155180,"body":"second"}"#.to_owned(),
        extracted_at: read_at() + Duration::hours(2),
        ..first.clone()
    };
    store
        .save(&work, vec![first, second.clone()])
        .await
        .unwrap();
    assert_eq!(
        store.list(&work, merge_request).await,
        slice::from_ref(&second)
    );
    assert_eq!(
        store
            .notes
            .find_by_id(&scope, work.id, second.id)
            .await
            .unwrap(),
        Some(second.clone())
    );

    for deleted in [true, false] {
        assert_eq!(
            store
                .notes
                .delete(&scope, work.id, second.id)
                .await
                .unwrap(),
            deleted
        );
    }
    assert_eq!(store.list(&work, merge_request).await, []);
}

#[tokio::test]
async fn each_note_belongs_to_the_right_item() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let notes = [
        note(901, issue(RUNNER, 1_330)),
        note(902, merge_request(RUNNER, 1_330)),
        note(903, issue(GITLAB, 1_330)),
        note(904, issue(RUNNER, 1_331)),
    ];
    store.save(&work, notes.to_vec()).await.unwrap();

    for note in &notes {
        assert_eq!(
            store.list(&work, note.noteable).await,
            slice::from_ref(note)
        );
    }
}

#[tokio::test]
async fn notes_are_listed_from_the_oldest_to_the_newest() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let issue = issue(RUNNER, 1_330);
    let oldest = Note {
        created_at: read_at() - Duration::hours(2),
        ..note(903, issue)
    };
    let next = note(901, issue);
    let same_second = note(902, issue);
    store
        .save(
            &work,
            vec![same_second.clone(), next.clone(), oldest.clone()],
        )
        .await
        .unwrap();

    assert_eq!(store.list(&work, issue).await, [oldest, next, same_second]);
}

#[tokio::test]
async fn replace_deletes_the_notes_of_the_item_that_did_not_come_again() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let replaced = issue(RUNNER, 1_330);
    let others = [
        note(911, merge_request(RUNNER, 1_330)),
        note(912, issue(GITLAB, 1_330)),
        note(913, issue(RUNNER, 1_331)),
    ];
    store.save(&work, others.to_vec()).await.unwrap();
    let kept = note(901, replaced);
    store
        .save(&work, vec![kept.clone(), note(902, replaced)])
        .await
        .unwrap();

    let edited = Note {
        updated_at: read_at() + Duration::hours(1),
        data_json: r#"{"id":901,"body":"second"}"#.to_owned(),
        ..kept
    };
    let new = note(903, replaced);
    store
        .replace(&work, replaced, vec![edited.clone(), new.clone()])
        .await
        .unwrap();
    assert_eq!(store.list(&work, replaced).await, [edited, new]);

    store.replace(&work, replaced, Vec::new()).await.unwrap();
    assert_eq!(store.list(&work, replaced).await, []);

    for other in &others {
        assert_eq!(
            store.list(&work, other.noteable).await,
            slice::from_ref(other)
        );
    }
}

#[tokio::test]
async fn replace_through_one_connection_leaves_the_other_connection_alone() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let lab = store.connection("lab").await;
    let issue = issue(RUNNER, 1_330);
    let stored = note(901, issue);
    store.save(&work, vec![stored.clone()]).await.unwrap();
    store.save(&lab, vec![stored.clone()]).await.unwrap();

    store.replace(&lab, issue, Vec::new()).await.unwrap();

    assert_eq!(store.list(&lab, issue).await, []);
    assert_eq!(store.list(&work, issue).await, [stored]);
}

#[tokio::test]
async fn an_old_version_stores_and_deletes_nothing() {
    let store = Store::new().await;
    let work = store.connection("work").await;
    let issue = issue(RUNNER, 1_330);
    let stored = note(901, issue);
    store.save(&work, vec![stored.clone()]).await.unwrap();
    let old_version = Connection {
        version: work.version - 1,
        ..work.clone()
    };

    let refused = store.save(&old_version, vec![note(902, issue)]).await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    let refused = store.replace(&old_version, issue, Vec::new()).await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));

    assert_eq!(store.list(&work, issue).await, [stored]);
}

#[tokio::test]
async fn a_tenant_cannot_reach_the_note_of_another_tenant() {
    let store = Store::new().await;
    let other_scope = AccessScope::for_tenant(OTHER_TENANT);
    let work = store.connection("work").await;
    let issue = issue(RUNNER, 1_330);
    let stored = note(901, issue);
    store.save(&work, vec![stored.clone()]).await.unwrap();

    let notes = &store.notes;
    assert_eq!(
        notes
            .find_by_id(&other_scope, work.id, stored.id)
            .await
            .unwrap(),
        None
    );
    assert_eq!(notes.list(&other_scope, work.id, issue).await.unwrap(), []);
    assert!(
        !notes
            .delete(&other_scope, work.id, stored.id)
            .await
            .unwrap()
    );
    let refused = notes
        .replace(
            &other_scope,
            OTHER_TENANT,
            work.id,
            work.version,
            issue,
            Vec::new(),
        )
        .await;
    assert!(matches!(refused, Err(DomainError::ConnectionDataDeleted)));
    assert_eq!(store.list(&work, issue).await, [stored]);
}
