use chrono::{DateTime, Utc};
use toolkit_macros::domain_model;

#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub id: i64,
    pub iid: i64,
    pub project_id: i64,
    pub state: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub data_json: String,
    pub extracted_at: DateTime<Utc>,
}
