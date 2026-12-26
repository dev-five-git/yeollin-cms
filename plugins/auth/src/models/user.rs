use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Authenticated principals for the auth plugin
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "auth_users")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    #[sea_orm(unique)]
    pub username: String,
    pub password_hash: String,
    pub role: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub locale: Option<String>,
    /// Set while the password is a temporary one that has to be replaced.
    pub password_expires_at: Option<DateTimeWithTimeZone>,
    /// Set while two-step verification is on. See [`crate::otp`].
    pub otp_nonce: Option<String>,
    /// Tells whether the server still has the signing key of the time when the app was connected.
    pub otp_key: Option<String>,
    pub otp_enabled_at: Option<DateTimeWithTimeZone>,
    /// Time step of the last accepted code, so no code works twice.
    pub otp_last_step: Option<i64>,
    /// Not known for accounts that last signed in before this was recorded.
    pub last_sign_in_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    #[sea_orm(default_value = "NOW()")]
    pub updated_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
