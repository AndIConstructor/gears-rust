use chrono::{DateTime, Utc};
use toolkit_macros::domain_model;

use crate::domain::item::ItemRef;

#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noteable {
    pub project_id: i64,
    pub item: ItemRef,
}

#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_field_names)]
pub struct Note {
    pub id: i64,
    pub noteable: Noteable,
    pub discussion_id: String,
    pub note_type: Option<String>,
    pub system: bool,
    pub author_id: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub data_json: String,
    pub extracted_at: DateTime<Utc>,
}
