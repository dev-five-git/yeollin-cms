use sea_orm::entity::prelude::*;

/// What requests have made, so that one that comes again makes nothing else
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "made_records")]
pub struct Model {
    /// What the screen calls the request
    #[sea_orm(primary_key)]
    pub number: String,
    /// Username of the administrator who sent it
    #[sea_orm(primary_key)]
    pub actor: String,
    /// What it makes, such as forms
    #[sea_orm(primary_key)]
    pub kind: String,
    /// ID of what it has made. Never what was in it, which has to be gone once that is erased
    pub record_id: String,
    #[sea_orm(indexed, default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [created_at]
impl ActiveModelBehavior for ActiveModel {}
