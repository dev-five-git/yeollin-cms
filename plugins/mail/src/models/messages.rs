use sea_orm::entity::prelude::*;

/// Mails that were sent, wait to be sent, or could not be
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "mail_messages")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    pub template: String,
    /// Address. Only shown in part
    #[sea_orm(indexed)]
    pub recipient: String,
    /// Random ID of the recipient at the plugin that sent it. Null for administrators
    #[sea_orm(indexed)]
    pub person: Option<String>,
    /// Random ID of what it tells, at the plugin that sent it
    pub about: Option<String>,
    /// Language of the recipient, if it is known
    pub locale: Option<String>,
    /// What stands in the template. Null once nobody can send it anymore
    pub values: Option<Json>,
    #[sea_orm(indexed)]
    pub status: String,
    #[sea_orm(default_value = 0)]
    pub attempts: i32,
    /// Why the last attempt failed
    pub reason: Option<String>,
    pub next_attempt_at: Option<DateTimeWithTimeZone>,
    /// Later it is of no use, such as with a link that has ended
    pub useful_until: Option<DateTimeWithTimeZone>,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    pub finished_at: Option<DateTimeWithTimeZone>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [recipient]
// (unnamed) on [person]
// (unnamed) on [status]
// (unnamed) on [created_at]
vespera::schema_type!(Schema from Model, name = "MessagesSchema");
impl ActiveModelBehavior for ActiveModel {}
