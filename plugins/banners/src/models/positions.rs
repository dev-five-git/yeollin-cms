use sea_orm::entity::prelude::*;

/// Places of the site that show banners
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "banners_positions")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    /// What sites ask for. It never changes
    #[sea_orm(unique)]
    pub slug: String,
    /// For administrators
    pub name: String,
    /// Order of the positions
    #[sea_orm(indexed, default_value = 0)]
    pub place: i32,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [place]
vespera::schema_type!(Schema from Model, name = "PositionsSchema");
impl ActiveModelBehavior for ActiveModel {}
