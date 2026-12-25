use sea_orm::entity::prelude::*;

/// Files that came with an inquiry. Only administrators can open them
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "inquiries_files")]
pub struct Model {
    /// Also the key in the storage
    #[sea_orm(primary_key)]
    pub id: String,
    #[sea_orm(indexed)]
    pub entry_id: String,
    pub name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [entry_id]
// (unnamed) on [created_at]
vespera::schema_type!(Schema from Model, name = "FilesSchema");
impl ActiveModelBehavior for ActiveModel {}
