use sea_orm::entity::prelude::*;
use toolkit_db_macros::Scopable;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
#[sea_orm(table_name = "gitlab_mirror__projects")]
#[secure(
    tenant_col = "tenant_id",
    resource_col = "project_id",
    no_owner,
    no_type
)]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub tenant_id: Uuid,
    #[sea_orm(primary_key, auto_increment = false)]
    pub connection_id: Uuid,
    #[sea_orm(primary_key, auto_increment = false)]
    pub project_id: i64,
    pub path_with_namespace: Option<String>,
    pub path_lower: Option<String>,
    pub state: String,
    pub gone_at: Option<DateTimeUtc>,
    pub visibility: String,
    pub default_branch: Option<String>,
    pub data_json: String,
    pub extracted_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
