use sea_orm::entity::prelude::*;

/// Kinds of members, such as people and organizations
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_kinds")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    /// Sites know it by this, so nobody can change it
    #[sea_orm(unique)]
    pub slug: String,
    #[sea_orm(unique)]
    pub name: String,
    /// Order in the list
    #[sea_orm(default_value = 0)]
    pub place: i32,
    /// New members are of this one
    #[sea_orm(default_value = false)]
    pub is_default: bool,
}

impl ActiveModelBehavior for ActiveModel {}
