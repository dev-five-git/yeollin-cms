use sea_orm::entity::prelude::*;

/// Files that visitors download from a post
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "boards_attachments")]
pub struct Model {
    /// Also the name of the file in the storage
    #[sea_orm(primary_key)]
    pub id: String,
    /// Where someone uploaded it
    pub board_id: String,
    /// The content entry of its post. Null until someone saves the post with it
    #[sea_orm(indexed)]
    pub entry_id: Option<String>,
    #[sea_orm(default_value = 0)]
    pub position: i32,
    pub name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub uploaded_by: String,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [entry_id]
vespera::schema_type!(Schema from Model, name = "AttachmentsSchema");
impl ActiveModelBehavior for ActiveModel {}
