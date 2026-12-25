use sea_orm::entity::prelude::*;

/// Where members are signed in
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_sessions")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(indexed)]
    pub member_id: String,
    #[sea_orm(unique)]
    pub token_hash: String,
    /// Whether the person asked to stay signed in
    pub stays: bool,
    #[sea_orm(default_value = "NOW()")]
    pub used_at: DateTimeWithTimeZone,
    #[sea_orm(indexed)]
    pub expires_at: DateTimeWithTimeZone,
    #[sea_orm(belongs_to, from = "member_id", to = "id")]
    pub member: HasOne<super::accounts::Entity>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [member_id]
// (unnamed) on [expires_at]
impl ActiveModelBehavior for ActiveModel {}
