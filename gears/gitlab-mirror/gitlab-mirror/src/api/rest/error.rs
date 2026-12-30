use toolkit_canonical_errors::{CanonicalError, resource_error};
use toolkit_db::DbError;
use tracing::{error, warn};

use crate::domain::error::{DomainError, INVALID_CONNECTION_NAME};

#[resource_error(gts_id!("cf.core.gitlab_mirror.connection.v1~"))]
struct ConnectionError;

const INTERNAL_DETAIL: &str = "The mirror could not complete this request";

fn db_error_kind(error: &DbError) -> &'static str {
    match error {
        DbError::Sea(_) => "query",
        DbError::Io(_) => "io",
        DbError::Lock(_) => "lock",
        _ => "other",
    }
}

impl From<DomainError> for CanonicalError {
    #[allow(
        clippy::cognitive_complexity,
        reason = "one flat match, the tracing macros raise the count"
    )]
    fn from(domain_error: DomainError) -> Self {
        match domain_error {
            DomainError::ConnectionNotFound { name } => {
                ConnectionError::not_found(format!("Connection '{name}' was not found"))
                    .with_resource(name)
                    .create()
            }
            DomainError::ConnectionExists { name } => {
                ConnectionError::already_exists(format!("Connection '{name}' already exists"))
                    .with_resource(name)
                    .create()
            }
            DomainError::InvalidConnectionName => ConnectionError::invalid_argument()
                .with_field_violation("name", INVALID_CONNECTION_NAME, "VALIDATION_ERROR")
                .create(),
            DomainError::Forbidden(detail) => {
                warn!(%detail, "gitlab-mirror access denied");
                ConnectionError::not_found("Connection was not found or is not accessible")
                    .with_resource("connection")
                    .create()
            }
            internal @ (DomainError::ConnectionDataDeleted
            | DomainError::ProjectPathTooLong
            | DomainError::Internal(_)) => {
                error!(detail = %internal, "gitlab-mirror internal error");
                CanonicalError::internal(INTERNAL_DETAIL).create()
            }
            DomainError::Database(db_error) => {
                error!(
                    kind = db_error_kind(&db_error),
                    "gitlab-mirror database error"
                );
                CanonicalError::internal(INTERNAL_DETAIL).create()
            }
        }
    }
}
