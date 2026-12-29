use chrono::{DateTime, Utc};
use toolkit_macros::domain_model;

#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString, strum::IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum ProjectState {
    Active,
    Gone,
}

impl ProjectState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: i64,
    pub path_with_namespace: Option<String>,
    pub state: ProjectState,
    pub gone_at: Option<DateTime<Utc>>,
    pub visibility: String,
    pub default_branch: Option<String>,
    pub data_json: String,
    pub extracted_at: DateTime<Utc>,
}
