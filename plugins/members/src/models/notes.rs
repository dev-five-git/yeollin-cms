use sea_orm::entity::prelude::*;

/// What administrators wrote about a member
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_notes")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(indexed)]
    pub member_id: String,
    pub author: String,
    pub text: String,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    pub edited_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(belongs_to, from = "member_id", to = "id")]
    pub member: HasOne<super::accounts::Entity>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [member_id]
impl ActiveModelBehavior for ActiveModel {}
