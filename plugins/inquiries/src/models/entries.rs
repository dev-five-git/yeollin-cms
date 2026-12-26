use sea_orm::entity::prelude::*;

/// What visitors ask, and how far the answer is
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "inquiries_entries")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    /// Counts all inquiries of the site from 1. Never used again
    #[sea_orm(unique)]
    pub number: i32,
    pub name: String,
    pub email: String,
    pub title: String,
    /// Every character as it was sent
    pub body: String,
    /// Language of the person, in which the answer goes out
    pub locale: Option<String>,
    /// Of whoever was signed in. Null once the member is erased
    #[sea_orm(indexed)]
    pub member_id: Option<String>,
    /// What the person agreed to, in the words of that time
    pub consent: String,
    /// The long text that came with it
    pub consent_details: String,
    /// received, working, or done
    #[sea_orm(indexed)]
    pub state: String,
    /// Username of the administrator who looks after it
    #[sea_orm(indexed)]
    pub assignee: Option<String>,
    /// An answer that nobody has sent yet
    pub draft: Option<String>,
    pub draft_by: Option<String>,
    pub draft_at: Option<DateTimeWithTimeZone>,
    /// Counts every change of the draft, also when it goes
    #[sea_orm(default_value = 0)]
    pub draft_revision: i32,
    /// ID of the failed answer whose text the draft has. Null for another answer
    pub draft_for: Option<String>,
    /// How long it stays once it is done, as the person was told. Null until the site has a period
    pub keeps_months: Option<i32>,
    pub done_at: Option<DateTimeWithTimeZone>,
    /// Night on which it is erased. Only of those that are done
    #[sea_orm(indexed)]
    pub erase_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [member_id]
// (unnamed) on [state]
// (unnamed) on [assignee]
// (unnamed) on [erase_at]
// (unnamed) on [created_at]
vespera::schema_type!(Schema from Model, name = "EntriesSchema");
impl ActiveModelBehavior for ActiveModel {}
