use sea_orm::entity::prelude::*;

/// Backups that the site went back to, and what is still to do because of them
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "restores")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// When the backup was made. Whatever was erased after that has to go again
    pub since: DateTimeWithTimeZone,
    /// Username of the administrator. Null for a command on the server
    pub asked_by: Option<String>,
    #[sea_orm(default_value = "NOW()")]
    pub restored_at: DateTimeWithTimeZone,
    /// Names of the plugins that have done their part. One that is not installed does it once it is
    pub done: Json,
}

impl ActiveModelBehavior for ActiveModel {}
