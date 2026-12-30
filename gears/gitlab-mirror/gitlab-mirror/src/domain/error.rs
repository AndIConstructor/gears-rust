use thiserror::Error;
use toolkit_macros::domain_model;

pub const INVALID_CONNECTION_NAME: &str = "The name must have 1 to 255 characters out of A-Z, a-z, 0-9, '-', '_' and '.', \
    start with a letter or a digit, and not be 'v1'";

#[domain_model]
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("Connection '{name}' was not found")]
    ConnectionNotFound { name: String },

    #[error("Connection '{name}' already exists")]
    ConnectionExists { name: String },

    #[error("{}", INVALID_CONNECTION_NAME)]
    InvalidConnectionName,

    #[error("The connection or its data was deleted while the sync was running")]
    ConnectionDataDeleted,

    #[error("The path of the project is longer than 1024 characters")]
    ProjectPathTooLong,

    #[error("Access forbidden: {0}")]
    Forbidden(String),

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Database error: {0}")]
    Database(#[from] toolkit_db::DbError),
}
