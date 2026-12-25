use sea_orm::entity::prelude::*;

/// Administrator-defined public forms.
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "forms_definitions")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    #[sea_orm(unique)]
    pub name: String,
    pub description: String,
    pub fields: Json,
    pub success_message: String,
    /// By language. Empty in forms from before there were several.
    #[sea_orm(default_value = "{}")]
    pub success_messages: Json,
    #[sea_orm(indexed, default_value = true)]
    pub enabled: bool,
    #[sea_orm(default_value = 100)]
    pub max_submissions_per_hour: i32,
    /// Addresses that hear of every response.
    #[sea_orm(default_value = "[]")]
    pub notify: Json,
    /// How long responses stay. 0 is until someone erases them, and nothing is the period
    /// of the site.
    pub keeps_months: Option<i32>,
    /// Number of the newest response, even if it is deleted.
    #[sea_orm(default_value = 0)]
    pub last_number: i32,
    /// Last edit of every part that someone changed, by its name.
    #[sea_orm(default_value = "{}")]
    pub edits: Json,
    pub created_by: String,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    #[sea_orm(default_value = "NOW()")]
    pub updated_at: DateTimeWithTimeZone,
}

vespera::schema_type!(Schema from Model, name = "FormDefinitionsSchema");
impl ActiveModelBehavior for ActiveModel {}
