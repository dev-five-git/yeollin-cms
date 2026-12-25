use sea_orm::entity::prelude::*;

/// Links for a new password
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_resets")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(indexed)]
    pub member_id: String,
    #[sea_orm(unique)]
    pub token_hash: String,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    pub expires_at: DateTimeWithTimeZone,
    pub used_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(belongs_to, from = "member_id", to = "id")]
    pub member: HasOne<super::accounts::Entity>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [member_id]
impl ActiveModelBehavior for ActiveModel {}
