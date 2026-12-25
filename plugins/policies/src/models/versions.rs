use sea_orm::entity::prelude::*;

/// What a version of a policy has besides its text
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "policies_versions")]
pub struct Model {
    /// The content entry with the text
    #[sea_orm(primary_key)]
    pub entry_id: String,
    #[sea_orm(indexed)]
    pub kind_id: String,
    /// Counted from 1 in its kind
    pub number: i32,
    /// First day in force. Null while someone is writing it
    pub effective_on: Option<Date>,
    /// Since when nobody can change it. It never goes back to null
    pub started_at: Option<DateTimeWithTimeZone>,
    /// Last day in force, once another version has taken its place
    pub ended_on: Option<Date>,
    /// Languages that sites had it in when it ended, the default one of then first
    pub shown_in: Option<Json>,
    /// Goes up when someone changes the day
    #[sea_orm(default_value = 0)]
    pub options_edit: i32,
    pub options_edited_at: Option<DateTimeWithTimeZone>,
    pub options_edited_by: Option<String>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [kind_id]
vespera::schema_type!(Schema from Model, name = "VersionsSchema");
impl ActiveModelBehavior for ActiveModel {}
