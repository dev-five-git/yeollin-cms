use sea_orm::entity::prelude::*;

/// Accounts of other services that members sign in with
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_logins")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(indexed)]
    pub member_id: String,
    pub provider: String,
    /// The provider and its ID of the person. Null once the person has left
    #[sea_orm(unique)]
    pub subject_key: Option<String>,
    #[sea_orm(default_value = "NOW()")]
    pub connected_at: DateTimeWithTimeZone,
    #[sea_orm(belongs_to, from = "member_id", to = "id")]
    pub member: HasOne<super::accounts::Entity>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [member_id]
impl ActiveModelBehavior for ActiveModel {}
