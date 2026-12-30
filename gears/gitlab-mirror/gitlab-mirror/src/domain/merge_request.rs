use chrono::{DateTime, Utc};
use toolkit_macros::domain_model;

#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeRequest {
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

#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeRequestDetails {
    pub iid: i64,
    pub project_id: i64,
    pub details_json: String,
    pub detailed_merge_status: String,
    pub extracted_at: DateTime<Utc>,
}

#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredMergeRequest {
    pub merge_request: MergeRequest,
    pub details_json: Option<String>,
    pub detailed_merge_status: Option<String>,
}
