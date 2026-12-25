use sea_orm::entity::prelude::*;

/// People who joined the site
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_accounts")]
pub struct Model {
    /// Random and never used again
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    /// Chosen by the person. Null for those who only sign in with another service
    pub username: Option<String>,
    /// The username while nobody else may have it. Null once the person has left
    #[sea_orm(unique)]
    pub username_key: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    /// The email while it belongs to this member. Null once the person has left
    #[sea_orm(unique)]
    pub email_key: Option<String>,
    /// Digits only
    pub phone: Option<String>,
    pub password_hash: Option<String>,
    #[sea_orm(indexed)]
    pub kind_id: String,
    /// That mails to the person are in
    pub language: Option<String>,
    /// When the person said to be 14 or older
    pub adult_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub joined_at: DateTimeWithTimeZone,
    /// Last time
    pub signed_in_at: Option<DateTimeWithTimeZone>,
    /// Since when the person is no member anymore
    #[sea_orm(indexed)]
    pub left_at: Option<DateTimeWithTimeZone>,
    /// The administrator. Null if the person did it
    pub left_by: Option<String>,
    pub left_reason: Option<String>,
    /// Fixed when the person left, whatever the settings say later
    #[sea_orm(indexed)]
    pub erase_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(has_many)]
    pub restrictions: HasMany<super::restrictions::Entity>,
    #[sea_orm(has_many)]
    pub sessions: HasMany<super::sessions::Entity>,
    #[sea_orm(has_many)]
    pub logins: HasMany<super::logins::Entity>,
    #[sea_orm(has_many)]
    pub resets: HasMany<super::resets::Entity>,
    #[sea_orm(has_many)]
    pub notes: HasMany<super::notes::Entity>,
    #[sea_orm(has_many)]
    pub consents: HasMany<super::consents::Entity>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [kind_id]
// (unnamed) on [joined_at]
// (unnamed) on [left_at]
// (unnamed) on [erase_at]
impl ActiveModelBehavior for ActiveModel {}
