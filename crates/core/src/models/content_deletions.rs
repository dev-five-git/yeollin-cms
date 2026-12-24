use sea_orm::entity::prelude::*;

/// Who deleted a content entry and when, for people who were still editing it
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "content_deletions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub entry_id: String,
    pub deleted_by: String,
    #[sea_orm(default_value = "NOW()")]
    pub deleted_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
