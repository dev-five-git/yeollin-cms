//! Values that tell nothing about a person, but whether they are the same.
//!
//! Someone who has left keeps their username from others, and cannot always come back at
//! once. Neither the username nor the address may stay for that. Usernames are easy to
//! guess, so these are slow to compute, with a salt that every site has of its own. They
//! do not depend on `JWT_SECRET`: with another one, nobody would be recognized anymore.

use argon2::Argon2;
use data_encoding::{BASE64, HEXLOWER};
use sea_orm::{sea_query::OnConflict, ConnectionTrait, EntityTrait, Set};
use yeollin_plugin::{PluginError, PluginResult};

use crate::models::salts;

const PURPOSE: &str = "people";
const SALT_BYTES: usize = 16;

/// What a value stands for, so that a username is never taken for an address.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Of {
    Username,
    Email,
    /// The provider with its ID of the person.
    Login,
}

impl Of {
    const fn name(self) -> &'static str {
        match self {
            Self::Username => "username",
            Self::Email => "email",
            Self::Login => "login",
        }
    }
}

/// Computes the values of one site.
#[derive(Clone, Debug)]
pub(crate) struct Digester(Vec<u8>);

impl Digester {
    /// With the salt of the site, which it gets the first time.
    pub(crate) async fn of_site(db: &impl ConnectionTrait) -> PluginResult<Self> {
        if let Some(own) = salts::Entity::find_by_id(PURPOSE).one(db).await? {
            return Self::from_text(&own.salt);
        }
        let fresh = BASE64.encode(&rand::random::<[u8; SALT_BYTES]>());
        // Two at the same time have to end up with the same one.
        salts::Entity::insert(salts::ActiveModel {
            purpose: Set(PURPOSE.to_string()),
            salt: Set(fresh),
        })
        .on_conflict(OnConflict::column(salts::Column::Purpose).do_nothing().to_owned())
        .exec_without_returning(db)
        .await?;
        let own = salts::Entity::find_by_id(PURPOSE).one(db).await?;
        Self::from_text(&own.ok_or_else(PluginError::internal)?.salt)
    }

    fn from_text(salt: &str) -> PluginResult<Self> {
        BASE64.decode(salt.as_bytes()).map(Self).map_err(|_| PluginError::internal())
    }

    /// The same for the same text, and nothing that leads back to it. Takes a moment, so
    /// call it where the server may block.
    fn compute(&self, of: Of, text: &str) -> PluginResult<String> {
        let mut value = [0; 32];
        Argon2::default()
            .hash_password_into(format!("{}:{text}", of.name()).as_bytes(), &self.0, &mut value)
            .map_err(|_| PluginError::internal())?;
        Ok(HEXLOWER.encode(&value))
    }

    pub(crate) async fn digest(&self, of: Of, text: &str) -> PluginResult<String> {
        let (own, text) = (self.clone(), text.to_string());
        tokio::task::spawn_blocking(move || own.compute(of, &text))
            .await
            .map_err(|_| PluginError::internal())?
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::Database;

    use super::*;

    #[tokio::test]
    async fn the_same_text_has_the_same_value_on_one_site_only() {
        let site = async || {
            let db = Database::connect("sqlite::memory:").await.unwrap();
            vespertide::vespertide_migration!(&db).await.unwrap();
            db
        };
        let (here, there) = (site().await, site().await);
        let first = Digester::of_site(&here).await.unwrap();
        let again = Digester::of_site(&here).await.unwrap();
        let other = Digester::of_site(&there).await.unwrap();

        let value = first.digest(Of::Username, "sky1004").await.unwrap();
        assert_eq!(value, again.digest(Of::Username, "sky1004").await.unwrap(), "after a restart");
        assert_ne!(value, first.digest(Of::Email, "sky1004").await.unwrap());
        assert_ne!(value, first.digest(Of::Username, "sky1005").await.unwrap());
        assert_ne!(value, other.digest(Of::Username, "sky1004").await.unwrap());
        assert!(!value.contains("sky"));
    }
}
