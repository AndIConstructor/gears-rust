use crate::domain::error::DomainError;

const MAX_NAME_LENGTH: usize = 255;
const RESERVED_NAME: &str = "v1";
const MAX_PROJECT_PATH_LENGTH: usize = 1024;

pub fn validate_connection_name(name: &str) -> Result<(), DomainError> {
    let is_allowed = name.len() <= MAX_NAME_LENGTH
        && name != RESERVED_NAME
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if is_allowed {
        Ok(())
    } else {
        Err(DomainError::InvalidConnectionName)
    }
}

pub fn validate_project_path(path: &str) -> Result<(), DomainError> {
    if path.len() <= MAX_PROJECT_PATH_LENGTH {
        Ok(())
    } else {
        Err(DomainError::ProjectPathTooLong)
    }
}
