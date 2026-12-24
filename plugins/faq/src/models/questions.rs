use sea_orm::entity::prelude::*;

/// What a question has besides its content
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "faq_questions")]
pub struct Model {
    /// The content entry with the question and its answer
    #[sea_orm(primary_key)]
    pub entry_id: String,
    /// Null for questions without a category
    #[sea_orm(indexed)]
    pub category_id: Option<String>,
    /// Order in the category
    #[sea_orm(default_value = 0)]
    pub place: i32,
    /// Goes up when someone chooses another category
    #[sea_orm(default_value = 0)]
    pub options_edit: i32,
    pub options_edited_at: Option<DateTimeWithTimeZone>,
    pub options_edited_by: Option<String>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [category_id]
vespera::schema_type!(Schema from Model, name = "QuestionsSchema");
impl ActiveModelBehavior for ActiveModel {}
