//! How people join, as administrators set it.

use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{PluginError, PluginResult, SettingsChange, SettingsStore};

use crate::{models::accounts, PLUGIN_NAME};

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
}

impl Default for MemberSettings {
    fn default() -> Self {
        Self {
            password_sign_up: false,
            usernames: Usernames::default(),
            reset_url: String::new(),
            mask_list: true,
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

pub(crate) async fn check(change: SettingsChange<'_, MemberSettings>) -> Result<(), PluginError> {
    let SettingsChange { transaction, before, after, .. } = change;
    after.reset_url = after.reset_url.trim().to_string();
    if after.reset_url.is_empty() {
        if after.password_sign_up {
            return Err(refuse("RESET_URL_MISSING", "Joining with a password needs the page for a new one"));
        }
    } else if !is_page(&after.reset_url) {
        return Err(refuse("RESET_URL_FORMAT", "The page for a new password needs an https:// address"));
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
}
