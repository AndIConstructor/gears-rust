use std::sync::Arc;

use async_trait::async_trait;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, Condition, EntityTrait, Order, Set};
use toolkit_db::secure::{
    DBRunner, ScopeError, SecureDeleteExt, SecureEntityExt, SecureInsertExt, SecureUpdateExt,
};
use toolkit_db::{DBProvider, DbError};
use toolkit_security::AccessScope;
use uuid::Uuid;

use super::entity::connections::{self, Column, Entity as ConnectionEntity};
use super::error::map_scope_error;
use crate::domain::connection::{Connection, ConnectionSettings, ConnectionState};
use crate::domain::error::DomainError;
use crate::domain::repo::ConnectionRepository;

const FIRST_VERSION: i64 = 1;

pub struct SeaOrmConnectionRepository {
    db: Arc<DBProvider<DbError>>,
}

impl SeaOrmConnectionRepository {
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl ConnectionRepository for SeaOrmConnectionRepository {
    async fn create(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        settings: ConnectionSettings,
    ) -> Result<Connection, DomainError> {
        let connection = Connection {
            id: Uuid::new_v4(),
            settings,
            version: FIRST_VERSION,
            state: ConnectionState::Active,
        };
        let row = active_model(tenant_id, &connection);
        let conn = self.db.conn()?;
        ConnectionEntity::insert(row.clone())
            .secure()
            .scope_with_model(scope, &row)
            .map_err(map_scope_error)?
            .exec(&conn)
            .await
            .map_err(|error| map_write_error(error, &connection.settings.name))?;
        Ok(connection)
    }

    async fn find_by_name(
        &self,
        scope: &AccessScope,
        name: &str,
    ) -> Result<Option<Connection>, DomainError> {
        let conn = self.db.conn()?;
        find_one(&conn, scope, Condition::all().add(Column::Name.eq(name))).await
    }

    async fn list(&self, scope: &AccessScope) -> Result<Vec<Connection>, DomainError> {
        let conn = self.db.conn()?;
        ConnectionEntity::find()
            .secure()
            .scope_with(scope)
            .order_by(Column::Name, Order::Asc)
            .all(&conn)
            .await
            .map_err(map_scope_error)?
            .into_iter()
            .map(Connection::try_from)
            .collect()
    }

    async fn update(
        &self,
        scope: &AccessScope,
        id: Uuid,
        settings: ConnectionSettings,
    ) -> Result<Option<Connection>, DomainError> {
        let conn = self.db.conn()?;
        ConnectionEntity::update_many()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(Column::Id.eq(id)))
            .col_expr(Column::Name, Expr::value(settings.name.as_str()))
            .col_expr(Column::ServerUrl, Expr::value(settings.server_url.as_str()))
            .col_expr(
                Column::CredentialKey,
                Expr::value(settings.credential_key.as_str()),
            )
            .exec(&conn)
            .await
            .map_err(|error| map_write_error(error, &settings.name))?;
        find_one(&conn, scope, Condition::all().add(Column::Id.eq(id))).await
    }

    async fn delete(&self, scope: &AccessScope, id: Uuid) -> Result<bool, DomainError> {
        let conn = self.db.conn()?;
        let result = ConnectionEntity::delete_many()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(Column::Id.eq(id)))
            .exec(&conn)
            .await
            .map_err(map_scope_error)?;
        Ok(result.rows_affected > 0)
    }
}

pub(super) async fn check_connection_version<C: DBRunner>(
    tx: &C,
    scope: &AccessScope,
    connection_id: Uuid,
    version: i64,
) -> Result<(), DomainError> {
    let connection = ConnectionEntity::find()
        .secure()
        .scope_with(scope)
        .filter(Condition::all().add(Column::Id.eq(connection_id)))
        .lock_shared()
        .one(tx)
        .await
        .map_err(map_scope_error)?;
    if connection.is_some_and(|connection| connection.version == version) {
        Ok(())
    } else {
        Err(DomainError::ConnectionDataDeleted)
    }
}

async fn find_one<C: DBRunner>(
    conn: &C,
    scope: &AccessScope,
    condition: Condition,
) -> Result<Option<Connection>, DomainError> {
    ConnectionEntity::find()
        .secure()
        .scope_with(scope)
        .filter(condition)
        .one(conn)
        .await
        .map_err(map_scope_error)?
        .map(Connection::try_from)
        .transpose()
}

fn active_model(tenant_id: Uuid, connection: &Connection) -> connections::ActiveModel {
    connections::ActiveModel {
        tenant_id: Set(tenant_id),
        id: Set(connection.id),
        name: Set(connection.settings.name.clone()),
        server_url: Set(connection.settings.server_url.clone()),
        credential_key: Set(connection.settings.credential_key.clone()),
        version: Set(connection.version),
        state: Set(connection.state.as_str().to_owned()),
    }
}

impl TryFrom<connections::Model> for Connection {
    type Error = DomainError;

    fn try_from(row: connections::Model) -> Result<Self, Self::Error> {
        let state = row.state.parse::<ConnectionState>().map_err(|_| {
            DomainError::Internal(format!(
                "connection {} has an unknown state in the database",
                row.id
            ))
        })?;
        Ok(Self {
            id: row.id,
            settings: ConnectionSettings {
                name: row.name,
                server_url: row.server_url,
                credential_key: row.credential_key,
            },
            version: row.version,
            state,
        })
    }
}

fn map_write_error(error: ScopeError, name: &str) -> DomainError {
    if error.is_unique_violation() {
        return DomainError::ConnectionExists {
            name: name.to_owned(),
        };
    }
    map_scope_error(error)
}
