use sea_orm::entity::prelude::*;

/// Answers that were sent. The person sees them, whatever became of the mail
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "inquiries_replies")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    #[sea_orm(indexed)]
    pub entry_id: String,
    pub body: String,
    pub author: String,
    /// sending, sent, or failed
    pub state: String,
    /// Why the mail could not be sent, as the history of mails has it
    pub failure: Option<String>,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    pub sent_at: Option<DateTimeWithTimeZone>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [entry_id]
vespera::schema_type!(Schema from Model, name = "RepliesSchema");
impl ActiveModelBehavior for ActiveModel {}
