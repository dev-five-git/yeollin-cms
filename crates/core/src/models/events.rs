use sea_orm::entity::prelude::*;

/// Transactional event outbox for inline and deferred plugin subscribers
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "events")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(indexed)]
    pub name: String,
    pub payload: Json,
    #[sea_orm(indexed, default_value = false)]
    pub audit: bool,
    /// access, personal, or change. They are kept for different times.
    #[sea_orm(default_value = "change")]
    pub audit_kind: String,
    /// Username of the administrator who did it. Null for visitors and the server
    #[sea_orm(indexed)]
    pub actor: Option<String>,
    /// What it was done to, in words that people search for
    pub subject: Option<String>,
    /// IP address that the request came from. Null for the server
    pub address: Option<String>,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    #[sea_orm(indexed)]
    pub processed_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(default_value = 0)]
    pub delivery_attempts: i32,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub available_at: DateTimeWithTimeZone,
    pub last_error: Option<String>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [name]
// (unnamed) on [audit]
// (unnamed) on [actor]
// (unnamed) on [created_at]
// (unnamed) on [processed_at]
// (unnamed) on [available_at]
impl ActiveModelBehavior for ActiveModel {}
