use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Deleted accounts that the activity log still mentions
///
/// It tells people by their username, so nobody else may take one of these. Someone
/// new with an old one would seem to have done what the person before did.
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "auth_retired_usernames")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub username: String,
    /// The last one they had.
    pub name: Option<String>,
    #[sea_orm(default_value = "NOW()")]
    pub retired_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
