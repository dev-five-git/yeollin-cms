use sea_orm::entity::prelude::*;

/// What members agreed to, or did not, one row each time
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_consents")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(indexed)]
    pub member_id: String,
    /// Kind of policy
    #[sea_orm(indexed)]
    pub kind_id: String,
    pub version_id: String,
    /// Of the version, as the person saw it
    pub number: i32,
    /// agreed, refused, or withdrawn
    pub decision: String,
    #[sea_orm(default_value = "NOW()")]
    pub decided_at: DateTimeWithTimeZone,
    #[sea_orm(belongs_to, from = "member_id", to = "id")]
    pub member: HasOne<super::accounts::Entity>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [member_id]
// (unnamed) on [kind_id]
impl ActiveModelBehavior for ActiveModel {}
