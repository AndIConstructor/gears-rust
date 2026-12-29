use toolkit_db::secure::ScopeError;

use crate::domain::error::DomainError;

pub(super) fn map_scope_error(error: ScopeError) -> DomainError {
    match error {
        ScopeError::Db(error) => DomainError::Database(error.into()),
        ScopeError::Denied(_) | ScopeError::TenantNotInScope { .. } => {
            DomainError::Forbidden(error.to_string())
        }
        other => DomainError::Internal(other.to_string()),
    }
}
