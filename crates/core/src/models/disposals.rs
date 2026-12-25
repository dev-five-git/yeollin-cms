use sea_orm::entity::prelude::*;

/// What was erased when and why, without anything about whom
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "disposals")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// As the plugin calls it that had the data
    pub kind: String,
    /// What people called it then, by language, as the plugin may be gone one day
    pub title: Option<Json>,
    /// How many there were
    pub items: i32,
    /// expired, left, request, unneeded, or other
    pub reason: String,
    /// In the words of the administrator, for other
    pub detail: Option<String>,
    /// Username of the administrator. Nobody if it happened by itself
    pub actor: Option<String>,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [created_at]
impl ActiveModelBehavior for ActiveModel {}
