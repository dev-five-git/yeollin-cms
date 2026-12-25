use sea_orm::entity::prelude::*;

/// What members are asked about a kind of policy
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_documents")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub kind_id: String,
    /// nothing, required, or optional
    pub asks: String,
}

impl ActiveModelBehavior for ActiveModel {}
