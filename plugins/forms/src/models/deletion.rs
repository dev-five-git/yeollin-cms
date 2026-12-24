use sea_orm::entity::prelude::*;

/// Who deleted a form, for people who still have it open.
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "forms_deletions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub form_id: String,
    pub deleted_by: String,
    #[sea_orm(default_value = "NOW()")]
    pub deleted_at: DateTimeWithTimeZone,
}

vespera::schema_type!(Schema from Model, name = "FormDeletionsSchema");
impl ActiveModelBehavior for ActiveModel {}
