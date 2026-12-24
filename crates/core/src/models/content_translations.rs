use sea_orm::entity::prelude::*;

/// Content entries in the languages other than the default one, which the entry itself holds
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "content_translations")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub entry_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub locale: String,
    pub title: String,
    pub fields: Json,
    #[sea_orm(default_value = false)]
    pub complete: bool,
    #[sea_orm(default_value = 0)]
    pub source_revision: i32,
    pub updated_by: String,
    #[sea_orm(default_value = "NOW()")]
    pub updated_at: DateTimeWithTimeZone,
    #[sea_orm(default_value = 1)]
    pub content_edit: i32,
}

impl ActiveModelBehavior for ActiveModel {}
