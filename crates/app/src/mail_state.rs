//! Whether mails can go out, for screens on which people choose who gets one.

use axum::{Extension, Json};
use sea_orm::DatabaseConnection;
use serde::Serialize;
use vespera::Schema;
use yeollin_plugin::{MailState, Mailer, PluginError, Seal};

#[derive(Debug, Serialize, Schema)]
pub struct MailStateResponse {
    /// Nothing if no plugin of the application sends mails.
    pub state: Option<MailState>,
}

/// Tell whether mails can go out now. Everyone who is signed in may know, but only
/// administrators can do something about it.
#[vespera::route(get, path = "/api/mail-state", tags = ["system"])]
pub async fn get_mail_state(
    Extension(db): Extension<DatabaseConnection>,
    Extension(mailer): Extension<Mailer>,
    Extension(seal): Extension<Seal>,
) -> Result<Json<MailStateResponse>, PluginError> {
    Ok(Json(MailStateResponse { state: mailer.state(&db, &seal).await? }))
}
