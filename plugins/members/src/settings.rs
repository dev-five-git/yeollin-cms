//! How people join, as administrators set it.

use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{PluginError, PluginResult, SettingsChange, SettingsStore};

use crate::{
    finding::with_password,
    models::{accounts, logins, services},
    social::Service,
    PLUGIN_NAME,
};

/// What people sign in with besides their password.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum Usernames {
    /// One that they choose.
    #[default]
    Chosen,
    /// Their email.
    Email,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default)]
pub struct MemberSettings {
    /// Whether people can join with a password
    pub password_sign_up: bool,
    /// What people sign in with. Nobody can change it once there are members
    pub usernames: Usernames,
    /// Page of your site where people choose another password. Mails lead there
    pub reset_url: String,
    /// Whether the list hides parts of names, emails, and phone numbers
    pub mask_list: bool,
    /// Other services that people can join with. Those who have can go on after one is off
    pub services: Vec<Service>,
    /// Pages of your site that people come back to from a service
    pub return_urls: Vec<String>,
}

impl Default for MemberSettings {
    fn default() -> Self {
        Self {
            password_sign_up: false,
            usernames: Usernames::default(),
            reset_url: String::new(),
            mask_list: true,
            services: vec![],
            return_urls: vec![],
        }
    }
}

impl MemberSettings {
    pub(crate) async fn read(db: &impl ConnectionTrait) -> PluginResult<Self> {
        Ok(SettingsStore::read_persisted(db, PLUGIN_NAME).await?)
    }
}

fn refuse(code: &'static str, message: &str) -> PluginError {
    PluginError::bad_request(message).with_code(code)
}

/// The site of the customer, which people reach over the internet.
fn is_page(url: &str) -> bool {
    url.strip_prefix("https://").is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        !host.is_empty() && !host.contains('@') && !rest.contains(char::is_whitespace)
    }) && !url.contains('#')
}

/// Without a page: `https://admin.example.com`. A server on the same computer is only for trying
/// things out.
pub(crate) fn is_server(origin: &str) -> bool {
    let host = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://").filter(|rest| is_this_computer(rest)));
    host.is_some_and(|host| {
        !host.is_empty() && !host.contains(['/', '?', '#', '@']) && !host.contains(char::is_whitespace)
    })
}

fn is_this_computer(rest: &str) -> bool {
    let host = rest.split(['/', '?', '#', ':']).next().unwrap_or_default();
    matches!(host, "localhost" | "127.0.0.1")
}

/// People come back to it with a ticket.
fn is_return_url(url: &str) -> bool {
    let here = url.strip_prefix("http://").filter(|rest| is_this_computer(rest));
    is_page(url) || here.is_some_and(|rest| is_page(&format!("https://{rest}")))
}

/// Whether any member does, also from one that is off.
pub(crate) async fn comes_from_a_service(db: &impl ConnectionTrait) -> PluginResult<bool> {
    let own = logins::Entity::find().filter(logins::Column::SubjectKey.is_not_null());
    Ok(own.one(db).await?.is_some())
}

pub(crate) async fn check(change: SettingsChange<'_, MemberSettings>) -> Result<(), PluginError> {
    let SettingsChange { transaction, before, after, .. } = change;
    after.reset_url = after.reset_url.trim().to_string();
    if after.reset_url.is_empty() {
        if after.password_sign_up {
            return Err(refuse("RESET_URL_MISSING", "Joining with a password needs the page for a new one"));
        }
        // Nobody could come back who forgets it, or has not chosen one since an import.
        let own = accounts::Entity::find().filter(with_password());
        if own.one(transaction.connection()).await?.is_some() {
            return Err(refuse("RESET_URL_IN_USE", "There are members who need the page for a new password"));
        }
    } else if !is_page(&after.reset_url) {
        return Err(refuse("RESET_URL_FORMAT", "The page for a new password needs an https:// address"));
    }
    after.services.sort_unstable();
    after.services.dedup();
    after.return_urls = std::mem::take(&mut after.return_urls)
        .into_iter()
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty())
        .collect();
    if after.return_urls.iter().any(|url| !is_return_url(url)) {
        return Err(refuse("RETURN_URL_FORMAT", "The pages to come back to need https:// addresses"));
    }
    let mut seen = std::collections::HashSet::new();
    if !after.return_urls.iter().all(|url| seen.insert(url)) {
        return Err(refuse("RETURN_URL_TWICE", "A page to come back to is there twice"));
    }
    if !after.password_sign_up && after.services.is_empty() {
        return Err(refuse("NO_WAY_TO_JOIN", "People need at least one way to join"));
    }
    if after.return_urls.is_empty() {
        if !after.services.is_empty() {
            return Err(refuse("RETURN_URL_MISSING", "Other services need a page to come back to"));
        }
        if comes_from_a_service(transaction.connection()).await? {
            return Err(refuse("RETURN_URL_IN_USE", "There are members who come back from a service"));
        }
    }
    for service in after.services.iter().filter(|own| !before.services.contains(own)) {
        let own = services::Entity::find_by_id(service.name());
        if own.one(transaction.connection()).await?.is_none() {
            return Err(refuse("SERVICE_NOT_SET_UP", "Enter the keys of the service first"));
        }
    }
    if after.usernames != before.usernames {
        let anyone = accounts::Entity::find()
            .filter(accounts::Column::LeftAt.is_null())
            .one(transaction.connection())
            .await?;
        if anyone.is_some() {
            return Err(refuse("HAS_MEMBERS", "There are members who sign in the other way"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::plain("https://www.example.com/reset", true)]
    #[case::with_a_query("https://www.example.com/?page=reset", true)]
    #[case::not_encrypted("http://www.example.com/reset", false)]
    #[case::nothing_behind("https://", false)]
    #[case::someone_elses("https://www.example.com@attacker.example/reset", false)]
    #[case::a_fragment("https://www.example.com/#reset", false)]
    #[case::a_script("javascript:alert(1)", false)]
    fn pages_of_a_site(#[case] url: &str, #[case] expected: bool) {
        assert_eq!(is_page(url), expected);
    }

    #[rstest]
    #[case::site("https://www.example.com/auth/callback", true)]
    #[case::this_computer("http://localhost:3000/auth", true)]
    #[case::looks_like_this_computer("http://localhost.attacker.example/auth", false)]
    #[case::not_encrypted("http://www.example.com/auth", false)]
    fn pages_to_come_back_to(#[case] url: &str, #[case] expected: bool) {
        assert_eq!(is_return_url(url), expected);
    }

    #[rstest]
    #[case::usual("https://admin.example.com", true)]
    #[case::with_a_port("https://admin.example.com:8443", true)]
    #[case::this_computer("http://127.0.0.1:4390", true)]
    #[case::a_page("https://admin.example.com/members", false)]
    #[case::not_encrypted("http://admin.example.com", false)]
    #[case::nothing("https://", false)]
    fn addresses_of_this_server(#[case] origin: &str, #[case] expected: bool) {
        assert_eq!(is_server(origin), expected);
    }
}
