use sea_orm::entity::prelude::*;

/// Categories of the posts of a board
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "boards_categories")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    #[sea_orm(indexed)]
    pub board_id: String,
    /// By language
    pub names: Json,
    #[sea_orm(default_value = 0)]
    pub position: i32,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [board_id]
vespera::schema_type!(Schema from Model, name = "CategoriesSchema");
impl ActiveModelBehavior for ActiveModel {}
