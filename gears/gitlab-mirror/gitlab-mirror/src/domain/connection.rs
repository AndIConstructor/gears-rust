use toolkit_macros::domain_model;
use uuid::Uuid;

#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString, strum::IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum ConnectionState {
    Active,
    Deleting,
}

impl ConnectionState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionSettings {
    pub name: String,
    pub server_url: String,
    pub credential_key: String,
}

#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub id: Uuid,
    pub settings: ConnectionSettings,
    pub version: i64,
    pub state: ConnectionState,
}
