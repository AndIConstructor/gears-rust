use async_trait::async_trait;
use toolkit_security::AccessScope;
use uuid::Uuid;

use crate::domain::connection::{Connection, ConnectionSettings};
use crate::domain::error::DomainError;
use crate::domain::issue::Issue;
use crate::domain::merge_request::{MergeRequest, MergeRequestDetails, StoredMergeRequest};
use crate::domain::note::{Note, Noteable};
use crate::domain::project::Project;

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

#[async_trait]
pub trait ProjectRepository: Send + Sync {
    async fn save(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        projects: Vec<Project>,
    ) -> Result<(), DomainError>;

    async fn find_by_id(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<Option<Project>, DomainError>;

    async fn find_by_path(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        path: &str,
    ) -> Result<Option<Project>, DomainError>;

    async fn list(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
    ) -> Result<Vec<Project>, DomainError>;

    async fn delete(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<bool, DomainError>;
}

#[async_trait]
pub trait IssueRepository: Send + Sync {
    async fn save(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        issues: Vec<Issue>,
    ) -> Result<(), DomainError>;

    async fn find_by_iid(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
        iid: i64,
    ) -> Result<Option<Issue>, DomainError>;

    async fn list(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<Vec<Issue>, DomainError>;

    async fn delete(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
        iid: i64,
    ) -> Result<bool, DomainError>;
}

#[async_trait]
pub trait MergeRequestRepository: Send + Sync {
    async fn save(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        merge_requests: Vec<MergeRequest>,
    ) -> Result<(), DomainError>;

    async fn save_details(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        version: i64,
        details: Vec<MergeRequestDetails>,
    ) -> Result<(), DomainError>;

    async fn find_by_iid(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
        iid: i64,
    ) -> Result<Option<StoredMergeRequest>, DomainError>;

    async fn list(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<Vec<StoredMergeRequest>, DomainError>;

    async fn list_checking(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
    ) -> Result<Vec<i64>, DomainError>;

    async fn delete(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        project_id: i64,
        iid: i64,
    ) -> Result<bool, DomainError>;
}

#[async_trait]
pub trait NoteRepository: Send + Sync {
    async fn save(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        notes: Vec<Note>,
    ) -> Result<(), DomainError>;

    async fn replace(
        &self,
        scope: &AccessScope,
        tenant_id: Uuid,
        connection_id: Uuid,
        version: i64,
        noteable: Noteable,
        notes: Vec<Note>,
    ) -> Result<(), DomainError>;

    async fn find_by_id(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        id: i64,
    ) -> Result<Option<Note>, DomainError>;

    async fn list(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        noteable: Noteable,
    ) -> Result<Vec<Note>, DomainError>;

    async fn delete(
        &self,
        scope: &AccessScope,
        connection_id: Uuid,
        id: i64,
    ) -> Result<bool, DomainError>;
}
