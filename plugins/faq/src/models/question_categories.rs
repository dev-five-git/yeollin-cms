use sea_orm::entity::prelude::*;

/// Categories of the questions
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "faq_question_categories")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    /// By language
    pub names: Json,
    /// Order of the categories
    #[sea_orm(indexed, default_value = 0)]
    pub place: i32,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [place]
vespera::schema_type!(Schema from Model, name = "QuestionCategoriesSchema");
impl ActiveModelBehavior for ActiveModel {}
