use std::sync::Arc;

use async_trait::async_trait;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, Condition, EntityTrait, Order, Set};
use toolkit_db::secure::{
    DBRunner, SecureDeleteExt, SecureEntityExt, SecureInsertExt, SecureUpdateExt,
};
use toolkit_db::{DBProvider, DbError};
use toolkit_security::AccessScope;
use uuid::Uuid;

use super::connection_repo::check_connection_version;
use super::entity::projects::{self, Column, Entity as ProjectEntity};
use super::error::map_scope_error;
use crate::domain::error::DomainError;
use crate::domain::project::{Project, ProjectState};
use crate::domain::repo::ProjectRepository;
use crate::domain::validate::validate_project_path;

pub struct SeaOrmProjectRepository {
    db: Arc<DBProvider<DbError>>,
}

impl SeaOrmProjectRepository {
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl ProjectRepository for SeaOrmProjectRepository {
    async fn save(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        projects: Vec<Project>,
    ) -> Result<(), DomainError> {
        for path in projects
            .iter()
            .filter_map(|p| p.path_with_namespace.as_deref())
        {
            validate_project_path(path)?;
        }
        let scope = scope.clone();
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    check_connection_version(tx, &scope, connection_id, version).await?;
                    let stored = stored_project_ids(tx, &scope, connection_id, &projects).await?;
                    clear_paths(tx, &scope, connection_id, &stored).await?;
                    for project in projects {
                        if stored.contains(&project.id) {
                            update_project(tx, &scope, connection_id, project).await?;
                        } else {
                            insert_project(tx, &scope, tenant_id, connection_id, project).await?;
                        }
                    }
                    Ok(())
                })
            })
            .await
    }

    async fn find_by_id(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<Option<Project>, DomainError> {
        let conn = self.db.conn()?;
        find_one(&conn, scope, project_key(connection_id, project_id)).await
    }

    async fn find_by_path(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        path: &str,
    ) -> Result<Option<Project>, DomainError> {
        let conn = self.db.conn()?;
        let condition = Condition::all()
            .add(Column::ConnectionId.eq(connection_id))
            .add(Column::PathLower.eq(path.to_ascii_lowercase()));
        find_one(&conn, scope, condition).await
    }

    async fn list(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
    ) -> Result<Vec<Project>, DomainError> {
        let conn = self.db.conn()?;
        ProjectEntity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(Column::ConnectionId.eq(connection_id)))
            .order_by(Column::ProjectId, Order::Asc)
            .all(&conn)
            .await
            .map_err(map_scope_error)?
            .into_iter()
            .map(Project::try_from)
            .collect()
    }

    async fn delete(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<bool, DomainError> {
        let conn = self.db.conn()?;
        let result = ProjectEntity::delete_many()
            .secure()
            .scope_with(scope)
            .filter(project_key(connection_id, project_id))
            .exec(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(result.rows_affected > 0)
    }
}

fn project_key(connection_id: Uuid, project_id: i64) -> Condition {
    Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::ProjectId.eq(project_id))
}

fn path_lower(project: &Project) -> Option<String> {
    project
        .path_with_namespace
        .as_deref()
        .map(str::to_ascii_lowercase)
}

async fn find_one<C: DBRunner>(
    conn: &C,
    scope: &AccessScope,
    condition: Condition,
) -> Result<Option<Project>, DomainError> {
    ProjectEntity::find()
        .secure()
        .scope_with(scope)
        .filter(condition)
        .one(conn)
        .await
        .map_err(map_scope_error)?
        .map(Project::try_from)
        .transpose()
}

async fn stored_project_ids<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    projects: &[Project],
) -> Result<Vec<i64>, DomainError> {
    let condition = Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::ProjectId.is_in(projects.iter().map(|project| project.id)));
    let rows = ProjectEntity::find()
        .secure()
        .scope_with(scope)
        .filter(condition)
        .all(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(rows.into_iter().map(|row| row.project_id).collect())
}

async fn clear_paths<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    project_ids: &[i64],
) -> Result<(), DomainError> {
    let condition = Condition::all()
        .add(Column::ConnectionId.eq(connection_id))
        .add(Column::ProjectId.is_in(project_ids.iter().copied()));
    ProjectEntity::update_many()
        .secure()
        .scope_with(scope)
        .filter(condition)
        .col_expr(
            Column::PathWithNamespace,
            Expr::value(Option::<String>::None),
        )
        .col_expr(Column::PathLower, Expr::value(Option::<String>::None))
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

async fn update_project<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    project: Project,
) -> Result<(), DomainError> {
    ProjectEntity::update_many()
        .secure()
        .scope_with(scope)
        .filter(project_key(connection_id, project.id))
        .col_expr(Column::PathLower, Expr::value(path_lower(&project)))
        .col_expr(
            Column::PathWithNamespace,
            Expr::value(project.path_with_namespace),
        )
        .col_expr(Column::State, Expr::value(project.state.as_str()))
        .col_expr(Column::GoneAt, Expr::value(project.gone_at))
        .col_expr(Column::Visibility, Expr::value(project.visibility))
        .col_expr(Column::DefaultBranch, Expr::value(project.default_branch))
        .col_expr(Column::DataJson, Expr::value(project.data_json))
        .col_expr(Column::ExtractedAt, Expr::value(project.extracted_at))
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

async fn insert_project<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    tenant_id: Uuid,
    connection_id: Uuid,
    project: Project,
) -> Result<(), DomainError> {
    let path_lower = path_lower(&project);
    let row = projects::ActiveModel {
        tenant_id: Set(tenant_id),
        connection_id: Set(connection_id),
        project_id: Set(project.id),
        path_with_namespace: Set(project.path_with_namespace),
        path_lower: Set(path_lower),
        state: Set(project.state.as_str().to_owned()),
        gone_at: Set(project.gone_at),
        visibility: Set(project.visibility),
        default_branch: Set(project.default_branch),
        data_json: Set(project.data_json),
        extracted_at: Set(project.extracted_at),
    };
    ProjectEntity::insert(row.clone())
        .secure()
        .scope_with_model(scope, &row)
        .map_err(map_scope_error)?
        .exec(tx)
        .await
        .map_err(map_scope_error)?;
    Ok(())
}

impl TryFrom<projects::Model> for Project {
    type Error = DomainError;

    fn try_from(row: projects::Model) -> Result<Self, Self::Error> {
        let state = row.state.parse::<ProjectState>().map_err(|_| {
            DomainError::Internal(format!(
                "project {} has an unknown state in the database",
                row.project_id
            ))
        })?;
        Ok(Self {
            id: row.project_id,
            path_with_namespace: row.path_with_namespace,
            state,
            gone_at: row.gone_at,
            visibility: row.visibility,
            default_branch: row.default_branch,
            data_json: row.data_json,
            extracted_at: row.extracted_at,
        })
    }
}
