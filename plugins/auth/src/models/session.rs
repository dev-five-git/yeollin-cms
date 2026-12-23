use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Refresh-token sessions for the auth plugin
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "auth_sessions")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    #[sea_orm(indexed)]
    pub user_id: i32,
    /// Shared by a sign-in and every renewal of it. Access tokens carry it.
    #[sea_orm(indexed)]
    pub family: Option<String>,
    #[sea_orm(unique)]
    pub refresh_token_hash: String,
    pub last_used_at: Option<DateTimeWithTimeZone>,
    pub expires_at: DateTimeWithTimeZone,
    pub revoked_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
