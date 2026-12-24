use sea_orm::entity::prelude::*;

/// Files that came with a response. Only administrators can open them.
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "forms_files")]
pub struct Model {
    /// Also the key in the storage.
    #[sea_orm(primary_key)]
    pub id: String,
    #[sea_orm(indexed)]
    pub form_id: String,
    #[sea_orm(indexed)]
    pub submission_id: String,
    pub field_id: String,
    pub name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

vespera::schema_type!(Schema from Model, name = "FormFilesSchema");
impl ActiveModelBehavior for ActiveModel {}
