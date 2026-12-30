use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, Condition, EntityTrait, FromQueryResult, Order, QuerySelect, Set};
use toolkit_db::secure::{
    DBRunner, SecureDeleteExt, SecureEntityExt, SecureInsertExt, SecureUpdateExt,
};
use toolkit_db::{DBProvider, DbError};
use toolkit_security::AccessScope;
use uuid::Uuid;

use super::connection_repo::check_connection_version;
use super::entity::notes::{self, Column, Entity as NoteEntity};
use super::error::map_scope_error;
use crate::domain::error::DomainError;
use crate::domain::item::{ItemRef, ItemType};
use crate::domain::note::{Note, Noteable};
use crate::domain::repo::NoteRepository;

pub struct SeaOrmNoteRepository {
    db: Arc<DBProvider<DbError>>,
}

impl SeaOrmNoteRepository {
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl NoteRepository for SeaOrmNoteRepository {
    async fn save(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        notes: Vec<Note>,
    ) -> Result<(), DomainError> {
        let scope = scope.clone();
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    check_connection_version(tx, &scope, connection_id, version).await?;
                    save_notes(tx, &scope, tenant_id, connection_id, notes).await
                })
            })
            .await
    }

    async fn replace(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        noteable: Noteable,
        notes: Vec<Note>,
    ) -> Result<(), DomainError> {
        let scope = scope.clone();
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    check_connection_version(tx, &scope, connection_id, version).await?;
                    delete_missing_notes(tx, &scope, connection_id, noteable, &notes).await?;
                    save_notes(tx, &scope, tenant_id, connection_id, notes).await
                })
            })
            .await
    }

    async fn find_by_id(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        id: i64,
    ) -> Result<Option<Note>, DomainError> {
        let conn = self.db.conn()?;
        NoteEntity::find()
            .secure()
            .scope_with(scope)
            .filter(note_key(connection_id, id))
            .one(&conn)
            .await
            .map_err(map_scope_error)?
            .map(Note::try_from)
            .transpose()
    }

    async fn list(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        noteable: Noteable,
    ) -> Result<Vec<Note>, DomainError> {
        let conn = self.db.conn()?;
        NoteEntity::find()
            .secure()
            .scope_with(scope)
            .filter(notes_of(connection_id, noteable))
            .order_by(Column::CreatedAt, Order::Asc)
            .order_by(Column::Id, Order::Asc)
            .all(&conn)
            .await
            .map_err(map_scope_error)?
            .into_iter()
            .map(Note::try_from)
            .collect()
    }

    async fn delete(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        id: i64,
    ) -> Result<bool, DomainError> {
        let conn = self.db.conn()?;
        let result = NoteEntity::delete_many()
            .secure()
            .scope_with(scope)
            .filter(note_key(connection_id, id))
            .exec(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(result.rows_affected > 0)
    }
}

fn note_key(connection_id: Uuid, id: i64) -> Condition {
    Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::Id.eq(id))
}

fn notes_of(connection_id: Uuid, noteable: Noteable) -> Condition {
    Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::ProjectId.eq(noteable.project_id))
        .add(Column::ItemType.eq(noteable.item.item_type.as_str()))
        .add(Column::ItemIid.eq(noteable.item.iid))
}

#[derive(FromQueryResult)]
struct NoteKey {
    id: i64,
}

async fn stored_ids<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    notes: &[Note],
) -> Result<HashSet<i64>, DomainError> {
    let condition = Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::Id.is_in(notes.iter().map(|note| note.id)));
    let keys = NoteEntity::find()
        .secure()
        .scope_with(scope)
        .filter(condition)
        .project_all(tx, |select| {
            select
                .select_only()
                .columns([Column::Id])
                .into_model::<NoteKey>()
        })
        .await
        .map_err(map_scope_error)?;
    Ok(keys.into_iter().map(|key| key.id).collect())
}

async fn delete_missing_notes<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    noteable: Noteable,
    notes: &[Note],
) -> Result<(), DomainError> {
    let missing = notes_of(connection_id, noteable)
        .add(Column::Id.is_not_in(notes.iter().map(|note| note.id)));
    NoteEntity::delete_many()
        .secure()
        .scope_with(scope)
        .filter(missing)
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

async fn save_notes<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    tenant_id: Uuid,
    connection_id: Uuid,
    notes: Vec<Note>,
) -> Result<(), DomainError> {
    let mut stored = stored_ids(tx, scope, connection_id, &notes).await?;
    for note in notes {
        if stored.insert(note.id) {
            insert_note(tx, scope, tenant_id, connection_id, note).await?;
        } else {
            update_note(tx, scope, connection_id, note).await?;
        }
    }
    Ok(())
}

async fn update_note<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    note: Note,
) -> Result<(), DomainError> {
    let item = note.noteable.item;
    NoteEntity::update_many()
        .secure()
        .scope_with(scope)
        .filter(note_key(connection_id, note.id))
        .col_expr(Column::ProjectId, Expr::value(note.noteable.project_id))
        .col_expr(Column::ItemType, Expr::value(item.item_type.as_str()))
        .col_expr(Column::ItemIid, Expr::value(item.iid))
        .col_expr(Column::DiscussionId, Expr::value(note.discussion_id))
        .col_expr(Column::NoteType, Expr::value(note.note_type))
        .col_expr(Column::System, Expr::value(note.system))
        .col_expr(Column::AuthorId, Expr::value(note.author_id))
        .col_expr(Column::CreatedAt, Expr::value(note.created_at))
        .col_expr(Column::UpdatedAt, Expr::value(note.updated_at))
        .col_expr(Column::DataJson, Expr::value(note.data_json))
        .col_expr(Column::ExtractedAt, Expr::value(note.extracted_at))
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

async fn insert_note<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    tenant_id: Uuid,
    connection_id: Uuid,
    note: Note,
) -> Result<(), DomainError> {
    let item = note.noteable.item;
    let row = notes::ActiveModel {
        tenant_id: Set(tenant_id),
        connection_id: Set(connection_id),
        id: Set(note.id),
        project_id: Set(note.noteable.project_id),
        item_type: Set(item.item_type.as_str().to_owned()),
        item_iid: Set(item.iid),
        discussion_id: Set(note.discussion_id),
        note_type: Set(note.note_type),
        system: Set(note.system),
        author_id: Set(note.author_id),
        created_at: Set(note.created_at),
        updated_at: Set(note.updated_at),
        data_json: Set(note.data_json),
        extracted_at: Set(note.extracted_at),
    };
    NoteEntity::insert(row.clone())
        .secure()
        .scope_with_model(scope, &row)
        .map_err(map_scope_error)?
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

impl TryFrom<notes::Model> for Note {
    type Error = DomainError;

    fn try_from(row: notes::Model) -> Result<Self, Self::Error> {
        let item_type = row.item_type.parse::<ItemType>().map_err(|_| {
            DomainError::Internal(format!(
                "note {} has an unknown item type in the database",
                row.id
            ))
        })?;
        Ok(Self {
            id: row.id,
            noteable: Noteable {
                project_id: row.project_id,
                item: ItemRef {
                    item_type,
                    iid: row.item_iid,
                },
            },
            discussion_id: row.discussion_id,
            note_type: row.note_type,
            system: row.system,
            author_id: row.author_id,
            created_at: row.created_at,
            updated_at: row.updated_at,
            data_json: row.data_json,
            extracted_at: row.extracted_at,
        })
    }
}
