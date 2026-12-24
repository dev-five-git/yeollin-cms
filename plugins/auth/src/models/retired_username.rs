use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Usernames of deleted accounts, which nobody else may take
///
/// The activity log tells people by their username. Someone new with an old one
/// would seem to have done what the person before did.
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "auth_retired_usernames")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub username: String,
    #[sea_orm(default_value = "NOW()")]
    pub retired_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
