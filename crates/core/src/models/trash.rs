use sea_orm::entity::prelude::*;

/// What people deleted, for as long as it can come back
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "trash")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    #[sea_orm(indexed)]
    pub kind: String,
    pub name: String,
    pub deleted_by: String,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub deleted_at: DateTimeWithTimeZone,
    pub storage: Option<String>,
    #[sea_orm(default_value = 0)]
    pub size_bytes: i64,
    pub data: Json,
    /// Another item that it came with, and comes back with
    #[sea_orm(indexed)]
    pub parent_id: Option<String>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [kind]
// (unnamed) on [deleted_at]
// (unnamed) on [parent_id]
impl ActiveModelBehavior for ActiveModel {}
