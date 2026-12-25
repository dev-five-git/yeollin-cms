use sea_orm::entity::prelude::*;

/// What administrators wrote about an inquiry for each other
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "inquiries_notes")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(indexed)]
    pub entry_id: String,
    pub author: String,
    pub text: String,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    pub edited_at: Option<DateTimeWithTimeZone>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [entry_id]
vespera::schema_type!(Schema from Model, name = "NotesSchema");
impl ActiveModelBehavior for ActiveModel {}
