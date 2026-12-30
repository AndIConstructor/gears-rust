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
use super::entity::merge_requests::{self, Column, Entity as MergeRequestEntity};
use super::error::map_scope_error;
use crate::domain::error::DomainError;
use crate::domain::merge_request::{MergeRequest, MergeRequestDetails, StoredMergeRequest};
use crate::domain::repo::MergeRequestRepository;

const CHECKING: &str = "checking";

pub struct SeaOrmMergeRequestRepository {
    db: Arc<DBProvider<DbError>>,
}

impl SeaOrmMergeRequestRepository {
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl MergeRequestRepository for SeaOrmMergeRequestRepository {
    async fn save(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        merge_requests: Vec<MergeRequest>,
    ) -> Result<(), DomainError> {
        let scope = scope.clone();
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    check_connection_version(tx, &scope, connection_id, version).await?;
                    let mut stored =
                        stored_keys(tx, &scope, connection_id, &merge_requests).await?;
                    for merge_request in merge_requests {
                        if stored.insert((merge_request.project_id, merge_request.iid)) {
                            insert_merge_request(
                                tx,
                                &scope,
                                tenant_id,
                                connection_id,
                                merge_request,
                            )
                            .await?;
                        } else {
                            update_merge_request(tx, &scope, connection_id, merge_request).await?;
                        }
                    }
                    Ok(())
                })
            })
            .await
    }

    async fn save_details(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        version: i64,
        details: Vec<MergeRequestDetails>,
    ) -> Result<(), DomainError> {
        let scope = scope.clone();
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    check_connection_version(tx, &scope, connection_id, version).await?;
                    for one in details {
                        update_details(tx, &scope, connection_id, one).await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    async fn find_by_iid(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
        iid: i64,
    ) -> Result<Option<StoredMergeRequest>, DomainError> {
        let conn = self.db.conn()?;
        let row = MergeRequestEntity::find()
            .secure()
            .scope_with(scope)
            .filter(merge_request_key(connection_id, project_id, iid))
            .one(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(row.map(StoredMergeRequest::from))
    }

    async fn list(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<Vec<StoredMergeRequest>, DomainError> {
        let conn = self.db.conn()?;
        let rows = MergeRequestEntity::find()
            .secure()
            .scope_with(scope)
            .filter(in_project(connection_id, project_id))
            .order_by(Column::Iid, Order::Asc)
            .all(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(rows.into_iter().map(StoredMergeRequest::from).collect())
    }

    async fn list_checking(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<Vec<i64>, DomainError> {
        let conn = self.db.conn()?;
        let condition =
            in_project(connection_id, project_id).add(Column::DetailedMergeStatus.eq(CHECKING));
        let keys = MergeRequestEntity::find()
            .secure()
            .scope_with(scope)
            .filter(condition)
            .order_by(Column::Iid, Order::Asc)
            .project_all(&conn, |select| {
                select
                    .select_only()
                    .columns([Column::ProjectId, Column::Iid])
                    .into_model::<MergeRequestKey>()
            })
            .await
            .map_err(map_scope_error)?;
        Ok(keys.into_iter().map(|key| key.iid).collect())
    }

    async fn delete(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
        iid: i64,
    ) -> Result<bool, DomainError> {
        let conn = self.db.conn()?;
        let result = MergeRequestEntity::delete_many()
            .secure()
            .scope_with(scope)
            .filter(merge_request_key(connection_id, project_id, iid))
            .exec(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(result.rows_affected > 0)
    }
}

fn in_project(connection_id: Uuid, project_id: i64) -> Condition {
    Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::ProjectId.eq(project_id))
}

fn merge_request_key(connection_id: Uuid, project_id: i64, iid: i64) -> Condition {
    in_project(connection_id, project_id).add(Column::Iid.eq(iid))
}

#[derive(FromQueryResult)]
struct MergeRequestKey {
    project_id: i64,
    iid: i64,
}

async fn stored_keys<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    merge_requests: &[MergeRequest],
) -> Result<HashSet<(i64, i64)>, DomainError> {
    let condition = Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::ProjectId.is_in(merge_requests.iter().map(|one| one.project_id)))
        .add(Column::Iid.is_in(merge_requests.iter().map(|one| one.iid)));
    let keys = MergeRequestEntity::find()
        .secure()
        .scope_with(scope)
        .filter(condition)
        .project_all(tx, |select| {
            select
                .select_only()
                .columns([Column::ProjectId, Column::Iid])
                .into_model::<MergeRequestKey>()
        })
        .await
        .map_err(map_scope_error)?;
    Ok(keys
        .into_iter()
        .map(|key| (key.project_id, key.iid))
        .collect())
}

async fn update_merge_request<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    merge_request: MergeRequest,
) -> Result<(), DomainError> {
    let key = merge_request_key(connection_id, merge_request.project_id, merge_request.iid);
    MergeRequestEntity::update_many()
        .secure()
        .scope_with(scope)
        .filter(key)
        .col_expr(Column::Id, Expr::value(merge_request.id))
        .col_expr(Column::State, Expr::value(merge_request.state))
        .col_expr(Column::CreatedAt, Expr::value(merge_request.created_at))
        .col_expr(Column::UpdatedAt, Expr::value(merge_request.updated_at))
        .col_expr(Column::ClosedAt, Expr::value(merge_request.closed_at))
        .col_expr(Column::DataJson, Expr::value(merge_request.data_json))
        .col_expr(Column::ExtractedAt, Expr::value(merge_request.extracted_at))
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

async fn update_details<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    details: MergeRequestDetails,
) -> Result<(), DomainError> {
    MergeRequestEntity::update_many()
        .secure()
        .scope_with(scope)
        .filter(merge_request_key(
            connection_id,
            details.project_id,
            details.iid,
        ))
        .col_expr(Column::DetailsJson, Expr::value(details.details_json))
        .col_expr(
            Column::DetailedMergeStatus,
            Expr::value(details.detailed_merge_status),
        )
        .col_expr(Column::ExtractedAt, Expr::value(details.extracted_at))
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

async fn insert_merge_request<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    tenant_id: Uuid,
    connection_id: Uuid,
    merge_request: MergeRequest,
) -> Result<(), DomainError> {
    let row = merge_requests::ActiveModel {
        tenant_id: Set(tenant_id),
        connection_id: Set(connection_id),
        project_id: Set(merge_request.project_id),
        iid: Set(merge_request.iid),
        id: Set(merge_request.id),
        state: Set(merge_request.state),
        created_at: Set(merge_request.created_at),
        updated_at: Set(merge_request.updated_at),
        closed_at: Set(merge_request.closed_at),
        data_json: Set(merge_request.data_json),
        details_json: Set(None),
        detailed_merge_status: Set(None),
        extracted_at: Set(merge_request.extracted_at),
    };
    MergeRequestEntity::insert(row.clone())
        .secure()
        .scope_with_model(scope, &row)
        .map_err(map_scope_error)?
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

impl From<merge_requests::Model> for StoredMergeRequest {
    fn from(row: merge_requests::Model) -> Self {
        Self {
            merge_request: MergeRequest {
                id: row.id,
                iid: row.iid,
                project_id: row.project_id,
                state: row.state,
                created_at: row.created_at,
                updated_at: row.updated_at,
                closed_at: row.closed_at,
                data_json: row.data_json,
                extracted_at: row.extracted_at,
            },
            details_json: row.details_json,
            detailed_merge_status: row.detailed_merge_status,
        }
    }
}
