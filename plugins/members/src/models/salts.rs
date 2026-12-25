use sea_orm::entity::prelude::*;

/// What makes the values that tell nothing different on every site
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_salts")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub purpose: String,
    pub salt: String,
}

impl ActiveModelBehavior for ActiveModel {}
