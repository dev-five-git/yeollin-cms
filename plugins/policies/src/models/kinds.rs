use sea_orm::entity::prelude::*;

/// Kinds of policies, such as terms of service
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "policies_kinds")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    /// Sites ask for the policy by it
    #[sea_orm(unique)]
    pub slug: String,
    /// By language
    pub names: Json,
    /// Order in the list
    #[sea_orm(default_value = 0)]
    pub place: i32,
}

vespera::schema_type!(Schema from Model, name = "KindsSchema");
impl ActiveModelBehavior for ActiveModel {}
