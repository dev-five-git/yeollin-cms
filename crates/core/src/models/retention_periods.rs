use sea_orm::entity::prelude::*;

/// How long to keep personal data of each kind, once an administrator has said so
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "retention_periods")]
pub struct Model {
    /// As the plugin calls it that has the data
    #[sea_orm(primary_key)]
    pub kind: String,
    /// 0 erases at once. Without a number nothing is erased by itself
    pub months: Option<i32>,
}

impl ActiveModelBehavior for ActiveModel {}
