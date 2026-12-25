use sea_orm::entity::prelude::*;

/// What must stay gone after a restore, on its way out of the database
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "erasures")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// Plugin that it belongs to
    pub owner: String,
    /// A random one that nobody else gets, so it tells nothing about a person
    pub record_id: String,
    /// What the plugin has to do again. Never personal data
    pub note: Json,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
