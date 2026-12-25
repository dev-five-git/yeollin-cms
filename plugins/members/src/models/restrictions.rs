use sea_orm::entity::prelude::*;

/// When members could not sign in
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_restrictions")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(indexed)]
    pub member_id: String,
    /// Sites may show it to the person
    pub reason: String,
    #[sea_orm(default_value = "NOW()")]
    pub starts_at: DateTimeWithTimeZone,
    /// Null without an end
    pub ends_at: Option<DateTimeWithTimeZone>,
    pub created_by: String,
    /// When someone ended it early
    pub lifted_at: Option<DateTimeWithTimeZone>,
    pub lifted_by: Option<String>,
    #[sea_orm(belongs_to, from = "member_id", to = "id")]
    pub member: HasOne<super::accounts::Entity>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [member_id]
impl ActiveModelBehavior for ActiveModel {}
