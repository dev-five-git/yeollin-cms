use sea_orm::entity::prelude::*;

/// Slugs that boards had before, so the public API can tell where they went
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "boards_old_slugs")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub slug: String,
    #[sea_orm(indexed)]
    pub board_id: String,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [board_id]
vespera::schema_type!(Schema from Model, name = "OldSlugsSchema");
impl ActiveModelBehavior for ActiveModel {}
