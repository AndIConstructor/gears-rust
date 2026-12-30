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
use super::entity::issues::{self, Column, Entity as IssueEntity};
use super::error::map_scope_error;
use crate::domain::error::DomainError;
use crate::domain::issue::Issue;
use crate::domain::repo::IssueRepository;

pub struct SeaOrmIssueRepository {
    db: Arc<DBProvider<DbError>>,
}

impl SeaOrmIssueRepository {
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl IssueRepository for SeaOrmIssueRepository {
    async fn save(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        issues: Vec<Issue>,
    ) -> Result<(), DomainError> {
        let scope = scope.clone();
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    check_connection_version(tx, &scope, connection_id, version).await?;
                    let mut stored = stored_issues(tx, &scope, connection_id, &issues).await?;
                    for issue in issues {
                        if stored.insert((issue.project_id, issue.iid)) {
                            insert_issue(tx, &scope, tenant_id, connection_id, issue).await?;
                        } else {
                            update_issue(tx, &scope, connection_id, issue).await?;
                        }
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
    ) -> Result<Option<Issue>, DomainError> {
        let conn = self.db.conn()?;
        let row = IssueEntity::find()
            .secure()
            .scope_with(scope)
            .filter(issue_key(connection_id, project_id, iid))
            .one(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(row.map(Issue::from))
    }

    async fn list(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<Vec<Issue>, DomainError> {
        let conn = self.db.conn()?;
        let condition = Condition::all()
            .add(Column::ConnectionId.eq(connection_id))
            .add(Column::ProjectId.eq(project_id));
        let rows = IssueEntity::find()
            .secure()
            .scope_with(scope)
            .filter(condition)
            .order_by(Column::Iid, Order::Asc)
            .all(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(rows.into_iter().map(Issue::from).collect())
    }

    async fn delete(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
        iid: i64,
    ) -> Result<bool, DomainError> {
        let conn = self.db.conn()?;
        let result = IssueEntity::delete_many()
            .secure()
            .scope_with(scope)
            .filter(issue_key(connection_id, project_id, iid))
            .exec(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(result.rows_affected > 0)
    }
}

fn issue_key(connection_id: Uuid, project_id: i64, iid: i64) -> Condition {
    Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::ProjectId.eq(project_id))
        .add(Column::Iid.eq(iid))
}

#[derive(FromQueryResult)]
struct StoredIssue {
    project_id: i64,
    iid: i64,
}

async fn stored_issues<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    issues: &[Issue],
) -> Result<HashSet<(i64, i64)>, DomainError> {
    let condition = Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::ProjectId.is_in(issues.iter().map(|issue| issue.project_id)))
        .add(Column::Iid.is_in(issues.iter().map(|issue| issue.iid)));
    let rows = IssueEntity::find()
        .secure()
        .scope_with(scope)
        .filter(condition)
        .project_all(tx, |select| {
            select
                .select_only()
                .columns([Column::ProjectId, Column::Iid])
                .into_model::<StoredIssue>()
        })
        .await
        .map_err(map_scope_error)?;
    Ok(rows
        .into_iter()
        .map(|row| (row.project_id, row.iid))
        .collect())
}

async fn update_issue<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    issue: Issue,
) -> Result<(), DomainError> {
    IssueEntity::update_many()
        .secure()
        .scope_with(scope)
        .filter(issue_key(connection_id, issue.project_id, issue.iid))
        .col_expr(Column::Id, Expr::value(issue.id))
        .col_expr(Column::State, Expr::value(issue.state))
        .col_expr(Column::CreatedAt, Expr::value(issue.created_at))
        .col_expr(Column::UpdatedAt, Expr::value(issue.updated_at))
        .col_expr(Column::ClosedAt, Expr::value(issue.closed_at))
        .col_expr(Column::DataJson, Expr::value(issue.data_json))
        .col_expr(Column::ExtractedAt, Expr::value(issue.extracted_at))
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

async fn insert_issue<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    tenant_id: Uuid,
    connection_id: Uuid,
    issue: Issue,
) -> Result<(), DomainError> {
    let row = issues::ActiveModel {
        tenant_id: Set(tenant_id),
        connection_id: Set(connection_id),
        project_id: Set(issue.project_id),
        iid: Set(issue.iid),
        id: Set(issue.id),
        state: Set(issue.state),
        created_at: Set(issue.created_at),
        updated_at: Set(issue.updated_at),
        closed_at: Set(issue.closed_at),
        data_json: Set(issue.data_json),
        extracted_at: Set(issue.extracted_at),
    };
    IssueEntity::insert(row.clone())
        .secure()
        .scope_with_model(scope, &row)
        .map_err(map_scope_error)?
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

impl From<issues::Model> for Issue {
    fn from(row: issues::Model) -> Self {
        Self {
            id: row.id,
            iid: row.iid,
            project_id: row.project_id,
            state: row.state,
            created_at: row.created_at,
            updated_at: row.updated_at,
            closed_at: row.closed_at,
            data_json: row.data_json,
            extracted_at: row.extracted_at,
        }
    }
}
