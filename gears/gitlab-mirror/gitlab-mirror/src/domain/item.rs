use toolkit_macros::domain_model;

#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString, strum::IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum ItemType {
    Issue,
    MergeRequest,
}

impl ItemType {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemRef {
    pub item_type: ItemType,
    pub iid: i64,
}
