use async_trait::async_trait;
use toolkit_security::AccessScope;
use uuid::Uuid;

use crate::domain::connection::{Connection, ConnectionSettings};
use crate::domain::error::DomainError;

#[async_trait]
pub trait ConnectionRepository: Send + Sync {
    async fn create(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        settings: ConnectionSettings,
    ) -> Result<Connection, DomainError>;

    async fn find_by_name(
        &self,
        scope: &AccessScope,
        name: &str,
    ) -> Result<Option<Connection>, DomainError>;

    async fn list(&self, scope: &AccessScope) -> Result<Vec<Connection>, DomainError>;

    async fn update(
        &self,
        scope: &AccessScope,
        id: Uuid,
        settings: ConnectionSettings,
    ) -> Result<Option<Connection>, DomainError>;

    async fn delete(&self, scope: &AccessScope, id: Uuid) -> Result<bool, DomainError>;
}
