//! The server that sends the mails, and who they are from.

use std::{future::Future, pin::Pin};

use reqwest::Url;
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, EntityTrait, IntoActiveModel,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{yeollin_core::is_email, MailState, PluginError, PluginResult, Seal};

use crate::models::servers;

const ONLY: i32 = 1;
const MAX_CHARS: usize = 254;
/// What the seal of the password is for.
const PASSWORD: &str = "mail/password";

/// How the connection is encrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum Security {
    /// It begins without, and nothing is sent before it is. Mostly port 587.
    StartTls,
    /// From the beginning. Mostly port 465.
    Tls,
    /// Not at all, for servers in the same network. Mostly port 25.
    None,
}

impl Security {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::StartTls => "startTls",
            Self::Tls => "tls",
            Self::None => "none",
        }
    }

    pub(crate) fn of(server: &servers::Model) -> Self {
        match server.security.as_str() {
            "tls" => Self::Tls,
            "none" => Self::None,
            _ => Self::StartTls,
        }
    }
}

/// What is left out stays as it is.
#[derive(Clone, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SaveMailSettingsRequest {
    /// Empty for the name of the site.
    pub from_name: Option<String>,
    pub from_address: Option<String>,
    /// Empty for the address of the sender.
    pub reply_to: Option<String>,
    /// Address of the admin, such as `https://cms.example.com`. Links in mails lead there.
    pub admin_url: Option<String>,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub security: Option<Security>,
    /// Empty to connect without an account, which also forgets the password.
    pub username: Option<String>,
    /// Only to change it. Another host or username needs it again.
    pub password: Option<String>,
}

/// The settings with the password itself. It is empty if nobody can read it anymore, see
/// [`needs_password`].
pub(crate) async fn saved(
    db: &impl ConnectionTrait,
    seal: &Seal,
) -> PluginResult<Option<servers::Model>> {
    let Some(mut server) = servers::Entity::find_by_id(ONLY).one(db).await? else {
        return Ok(None);
    };
    server.password = seal.open(PASSWORD, &server.password).unwrap_or_else(|error| {
        tracing::warn!(%error, "Someone has to enter the password for mails again");
        String::new()
    });
    Ok(Some(server))
}

/// Whether someone has to enter the password again, as the server has another signing key
/// than when it was saved.
pub(crate) fn needs_password(server: &servers::Model) -> bool {
    !server.username.is_empty() && server.password.is_empty()
}

/// For the plugins that send something, whoever is using them.
pub(crate) fn state<'a>(
    db: &'a DatabaseConnection,
    seal: &'a Seal,
) -> Pin<Box<dyn Future<Output = PluginResult<MailState>> + Send + 'a>> {
    Box::pin(async move {
        Ok(match saved(db, seal).await? {
            None => MailState::NotSetUp,
            Some(server) if needs_password(&server) => MailState::NeedsPassword,
            Some(_) => MailState::Ready,
        })
    })
}

/// The settings after a change, which may not be saved yet.
pub(crate) fn changed(
    before: Option<&servers::Model>,
    request: SaveMailSettingsRequest,
    actor: &str,
) -> PluginResult<servers::Model> {
    let text = |new: Option<String>, old: fn(&servers::Model) -> &String| {
        new.map(|text| text.trim().to_string())
            .or_else(|| before.map(|before| old(before).clone()))
            .unwrap_or_default()
    };
    let refuse = |code: &'static str, message: &str| Err(PluginError::bad_request(message).with_code(code));
    let is_address = |text: &str| is_email(text) && text.chars().count() <= MAX_CHARS;

    let from_name = text(request.from_name, |before| &before.from_name);
    if from_name.chars().count() > MAX_CHARS || from_name.chars().any(char::is_control) {
        return refuse("INVALID_FROM_NAME", "`fromName` is too long or has line breaks");
    }
    let from_address = text(request.from_address, |before| &before.from_address);
    if !is_address(&from_address) {
        return refuse("INVALID_FROM_ADDRESS", "`fromAddress` must be an email address");
    }
    let reply_to = text(request.reply_to, |before| &before.reply_to);
    if !reply_to.is_empty() && !is_address(&reply_to) {
        return refuse("INVALID_REPLY_TO", "`replyTo` must be an email address");
    }
    let admin_url = text(request.admin_url, |before| &before.admin_url);
    let admin_url = admin_url.trim_end_matches('/').to_string();
    let is_page = Url::parse(&admin_url).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
    });
    if !is_page || admin_url.chars().any(char::is_whitespace) {
        return refuse("INVALID_ADMIN_URL", "`adminUrl` must be an address such as https://cms.example.com");
    }
    let host = text(request.host, |before| &before.host);
    let is_host = !host.is_empty()
        && host.chars().count() <= MAX_CHARS
        && !host.chars().any(|letter| letter.is_whitespace() || "/@?#".contains(letter));
    if !is_host {
        return refuse("INVALID_HOST", "`host` must be the name or the IP address of a server");
    }
    let port = request.port.or(before.map(|before| before.port)).unwrap_or(587);
    if !(1..=65535).contains(&port) {
        return refuse("INVALID_PORT", "`port` must be between 1 and 65535");
    }
    let security = request.security.or(before.map(Security::of)).unwrap_or(Security::StartTls);
    let username = text(request.username, |before| &before.username);
    let password = if username.is_empty() {
        String::new()
    } else if let Some(password) = request.password.filter(|password| !password.is_empty()) {
        password
    } else {
        // Otherwise someone could have the password sent to a server of their own, although
        // nobody can read it here.
        match before {
            Some(before) if before.host == host && before.username == username => before.password.clone(),
            _ => String::new(),
        }
    };
    if !username.is_empty() && password.is_empty() {
        return refuse("PASSWORD_REQUIRED", "The account of this server needs its password");
    }
    Ok(servers::Model {
        id: ONLY,
        from_name,
        from_address,
        reply_to,
        admin_url,
        host,
        port,
        security: security.name().to_string(),
        username,
        password,
        updated_at: chrono::Utc::now().into(),
        updated_by: actor.to_string(),
    })
}

pub(crate) async fn save(
    db: &impl ConnectionTrait,
    seal: &Seal,
    is_new: bool,
    mut server: servers::Model,
) -> PluginResult<()> {
    server.password = seal.seal(PASSWORD, &server.password)?;
    let row = server.into_active_model().reset_all();
    if is_new { row.insert(db).await? } else { row.update(db).await? };
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::{json, Value};

    use super::*;

    fn request(changes: Value) -> SaveMailSettingsRequest {
        serde_json::from_value(changes).unwrap()
    }

    fn before() -> servers::Model {
        let all = json!({
            "fromAddress": "no-reply@example.com", "adminUrl": "https://cms.example.com/",
            "host": "smtp.example.com", "username": "no-reply", "password": "secret",
        });
        changed(None, request(all), "admin").unwrap()
    }

    #[rstest]
    #[case::name(json!({ "fromName": " 한빛 " }), Ok("secret"))]
    #[case::another_port(json!({ "port": 465, "security": "tls" }), Ok("secret"))]
    #[case::new_password(json!({ "password": "other" }), Ok("other"))]
    #[case::left_empty(json!({ "password": "" }), Ok("secret"))]
    #[case::without_an_account(json!({ "username": "" }), Ok(""))]
    #[case::another_server(json!({ "host": "smtp.attacker.example" }), Err("PASSWORD_REQUIRED"))]
    #[case::another_server_with_its_password(json!({ "host": "smtp.example.org", "password": "new" }), Ok("new"))]
    #[case::another_account(json!({ "username": "someone" }), Err("PASSWORD_REQUIRED"))]
    #[case::no_sender(json!({ "fromAddress": "" }), Err("INVALID_FROM_ADDRESS"))]
    #[case::sender_without_a_domain(json!({ "fromAddress": "no-reply@example" }), Err("INVALID_FROM_ADDRESS"))]
    #[case::header_in_the_name(json!({ "fromName": "a\nBcc: b" }), Err("INVALID_FROM_NAME"))]
    #[case::reply(json!({ "replyTo": "info" }), Err("INVALID_REPLY_TO"))]
    #[case::host_with_a_path(json!({ "host": "smtp.example.com/x" }), Err("INVALID_HOST"))]
    #[case::port(json!({ "port": 70000 }), Err("INVALID_PORT"))]
    #[case::script(json!({ "adminUrl": "javascript:alert(1)" }), Err("INVALID_ADMIN_URL"))]
    #[case::account_in_the_admin(json!({ "adminUrl": "https://a:b@example.com" }), Err("INVALID_ADMIN_URL"))]
    #[case::no_admin(json!({ "adminUrl": "" }), Err("INVALID_ADMIN_URL"))]
    fn a_change_keeps_the_password_to_its_server(
        #[case] changes: Value,
        #[case] expected: Result<&str, &str>,
    ) {
        let after = changed(Some(&before()), request(changes), "admin");
        match expected {
            Ok(password) => assert_eq!(after.unwrap().password, password),
            Err(code) => assert_eq!(after.unwrap_err().code(), code),
        }
    }

    #[test]
    fn the_address_of_the_admin_has_no_slash_at_the_end() {
        assert_eq!(before().admin_url, "https://cms.example.com");
    }
}
