//! The server for mails, mounted at `/api/mail/settings`.

use axum::{Extension, Json};
use sea_orm::DatabaseConnection;
use serde::Serialize;
use vespera::Schema;
use yeollin_plugin::{names::unreadable, Authorize, CurrentUser, EventBus, PluginError, Seal};

use crate::{
    audit::{changes_of, SettingsChanged},
    models::servers,
    server::{changed, save, saved, SaveMailSettingsRequest, Security},
};

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MailSettingsResponse {
    /// Whether someone has saved them. Mails fail until then.
    pub is_set_up: bool,
    /// Empty for the name of the site.
    pub from_name: String,
    pub from_address: String,
    /// Empty for the address of the sender.
    pub reply_to: String,
    /// Address of the admin. Links in mails lead there.
    pub admin_url: String,
    pub host: String,
    pub port: i32,
    pub security: Security,
    /// Empty to connect without an account.
    pub username: String,
    /// Nobody can read the password itself. With a `username` but without one, someone has to
    /// enter it again, as the server has got another `JWT_SECRET`.
    pub has_password: bool,
}

impl From<Option<servers::Model>> for MailSettingsResponse {
    fn from(server: Option<servers::Model>) -> Self {
        let Some(server) = server else {
            return Self {
                is_set_up: false,
                from_name: String::new(),
                from_address: String::new(),
                reply_to: String::new(),
                admin_url: String::new(),
                host: String::new(),
                port: 587,
                security: Security::StartTls,
                username: String::new(),
                has_password: false,
            };
        };
        Self {
            is_set_up: true,
            security: Security::of(&server),
            has_password: !server.password.is_empty(),
            from_name: server.from_name,
            from_address: server.from_address,
            reply_to: server.reply_to,
            admin_url: server.admin_url,
            host: server.host,
            port: server.port,
            username: server.username,
        }
    }
}

/// Read which server sends the mails, without its password.
#[vespera::route(get, tags = ["mail"])]
pub async fn get_mail_settings(
    Extension(db): Extension<DatabaseConnection>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<MailSettingsResponse>, PluginError> {
    current.require_role("admin")?;
    Ok(Json(saved(&db, &seal).await?.into()))
}

/// Change which server sends the mails. What is left out stays as it is.
///
/// Another host or username needs the password again, so that nobody can have it sent to a
/// server of their own.
#[vespera::route(patch, tags = ["mail"])]
pub async fn save_mail_settings(
    Extension(events): Extension<EventBus>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SaveMailSettingsRequest>,
) -> Result<Json<MailSettingsResponse>, PluginError> {
    current.require_role("admin")?;
    let actor = current.sub;
    let mut transaction = events.begin().await?;
    let before = saved(transaction.connection(), &seal).await?;
    let after = changed(before.as_ref(), request, &actor)?;
    let changes = changes_of(before.as_ref(), &after).map_err(unreadable)?;
    if !changes.is_empty() {
        save(transaction.connection(), &seal, before.is_none(), after.clone()).await?;
        transaction.emit(&SettingsChanged { actor, changes }).await?;
        transaction.commit().await?;
    }
    Ok(Json(Some(after).into()))
}
