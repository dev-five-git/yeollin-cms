//! Signing in, and who is signed in.
//!
//! The site gets a random token, and the database only its hash. Every request looks the
//! person up again, so a restriction ends what is open at once.

use std::sync::LazyLock;

use chrono::{DateTime, Duration, FixedOffset, Utc};
use data_encoding::HEXLOWER;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, Set};
use sha2::{Digest, Sha256};
use yeollin_auth::{hash_password, verify_password};
use yeollin_plugin::{PluginError, PluginResult};

use crate::{
    leaving::restriction_of,
    models::{accounts, restrictions, sessions},
};

/// Since the last time that someone used the site, for people who asked to stay.
const STAYS: Duration = Duration::days(30);
/// Since they signed in, for everyone else.
const SHORT: Duration = Duration::hours(12);
/// How long the last time may be out of date, so that not every request writes.
const USED_AGAIN: Duration = Duration::minutes(10);

pub(crate) const MAX_FAILURES: i32 = 5;
pub(crate) const LOCK_MINUTES: u32 = 5;

/// Of a password that nobody knows. Checking it takes as long as for a real member, so the
/// time does not tell who is one.
static NOBODYS: LazyLock<Option<String>> = LazyLock::new(|| hash_password(&new_token()).ok());

pub(crate) fn new_token() -> String {
    HEXLOWER.encode(&rand::random::<[u8; 32]>())
}

/// Not slow, as nobody can guess the token.
pub(crate) fn hash_of(token: &str) -> String {
    HEXLOWER.encode(&Sha256::digest(token.as_bytes()))
}

/// Why someone cannot sign in although they are a member.
#[derive(Debug)]
pub(crate) enum Refused {
    /// The same for a wrong password and for nobody, so that it does not tell who is a member.
    Wrong,
    /// Too many wrong passwords. Another way to sign in still works.
    Locked,
    Restricted(restrictions::Model),
}

/// Whether the password is right, and whether the person may come in.
///
/// Failures count for the member and not for an address: the server of a site may ask for
/// all of its visitors.
pub(crate) async fn check_password(
    db: &impl ConnectionTrait,
    member: Option<&accounts::Model>,
    password: &str,
) -> PluginResult<Result<(), Refused>> {
    let now = Utc::now().fixed_offset();
    let locked = |own: &accounts::Model| own.locked_until.is_some_and(|until| until > now);
    if member.is_some_and(locked) {
        return Ok(Err(Refused::Locked));
    }
    let hash = member.and_then(|own| own.password_hash.clone());
    let known = hash.is_some();
    let password = password.to_string();
    let right = tokio::task::spawn_blocking(move || {
        let hash = hash.or_else(|| NOBODYS.clone())?;
        verify_password(&password, &hash).ok()
    })
    .await
    .map_err(|_| PluginError::internal())?
    .unwrap_or(false);
    let Some(member) = member.filter(|_| known) else {
        return Ok(Err(Refused::Wrong));
    };
    if !right {
        let failures = member.failures + 1;
        let full = failures >= MAX_FAILURES;
        change(db, &member.id, accounts::ActiveModel {
            failures: Set(if full { 0 } else { failures }),
            locked_until: Set(full.then(|| now + Duration::minutes(i64::from(LOCK_MINUTES)))),
            ..Default::default()
        })
        .await?;
        return Ok(Err(if full { Refused::Locked } else { Refused::Wrong }));
    }
    match restriction_of(db, &member.id, now).await? {
        Some(restriction) => Ok(Err(Refused::Restricted(restriction))),
        None => Ok(Ok(())),
    }
}

/// Let someone in. Answers the token, which nobody can read again.
pub(crate) async fn sign_in(
    db: &impl ConnectionTrait,
    member_id: &str,
    stays: bool,
) -> PluginResult<(String, DateTime<FixedOffset>)> {
    let now = Utc::now().fixed_offset();
    let token = new_token();
    let expires_at = now + if stays { STAYS } else { SHORT };
    sessions::Entity::insert(sessions::ActiveModel {
        member_id: Set(member_id.to_string()),
        token_hash: Set(hash_of(&token)),
        stays: Set(stays),
        used_at: Set(now),
        expires_at: Set(expires_at),
        ..Default::default()
    })
    .exec_without_returning(db)
    .await?;
    change(db, member_id, accounts::ActiveModel {
        failures: Set(0),
        locked_until: Set(None),
        signed_in_at: Set(Some(now)),
        ..Default::default()
    })
    .await?;
    // Nobody else looks for those that are over.
    sessions::Entity::delete_many().filter(sessions::Column::ExpiresAt.lte(now)).exec(db).await?;
    Ok((token, expires_at))
}

/// Who is signed in with this token, if anyone still is.
pub(crate) async fn member_of(
    db: &impl ConnectionTrait,
    token: &str,
) -> PluginResult<Option<(accounts::Model, sessions::Model)>> {
    let now = Utc::now().fixed_offset();
    let session = sessions::Entity::find()
        .filter(sessions::Column::TokenHash.eq(hash_of(token)))
        .filter(sessions::Column::ExpiresAt.gt(now))
        .one(db)
        .await?;
    let Some(mut session) = session else { return Ok(None) };
    let member = accounts::Entity::find_by_id(&session.member_id)
        .filter(accounts::Column::LeftAt.is_null())
        .one(db)
        .await?;
    let Some(member) = member else { return Ok(None) };
    if restriction_of(db, &member.id, now).await?.is_some() {
        return Ok(None);
    }
    if session.stays && now - session.used_at > USED_AGAIN {
        session.used_at = now;
        session.expires_at = now + STAYS;
        sessions::Entity::update_many()
            .set(sessions::ActiveModel {
                used_at: Set(session.used_at),
                expires_at: Set(session.expires_at),
                ..Default::default()
            })
            .filter(sessions::Column::Id.eq(session.id))
            .exec(db)
            .await?;
    }
    Ok(Some((member, session)))
}

async fn change(
    db: &impl ConnectionTrait,
    member_id: &str,
    change: accounts::ActiveModel,
) -> PluginResult<()> {
    accounts::Entity::update_many()
        .set(change)
        .filter(accounts::Column::Id.eq(member_id))
        .exec(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use sea_orm::Database;
    use yeollin_plugin::yeollin_core::migrate_core;

    use super::*;

    const PASSWORD: &str = "blue-door 27";

    #[tokio::test]
    async fn many_guesses_at_once_count_one_by_one() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        accounts::Entity::insert(accounts::ActiveModel {
            id: Set("sky".to_string()),
            password_hash: Set(hash_password(PASSWORD).ok()),
            kind_id: Set("general".to_string()),
            joined_at: Set(Utc::now().into()),
            ..Default::default()
        })
        .exec_without_returning(&db)
        .await
        .unwrap();
        let sky = accounts::Entity::find_by_id("sky").one(&db).await.unwrap().unwrap();

        let mut guesses = tokio::task::JoinSet::new();
        for number in 0..10 {
            let (db, sky) = (db.clone(), sky.clone());
            guesses.spawn(async move {
                check_password(&db, Some(&sky), &format!("guess {number}")).await.unwrap()
            });
        }
        let answers = guesses.join_all().await;
        let checked = answers.iter().filter(|own| matches!(own, Err(Refused::Wrong))).count();
        assert!(checked < 5, "{checked} guesses were told to be wrong");
        let sky = accounts::Entity::find_by_id("sky").one(&db).await.unwrap().unwrap();
        let answer = check_password(&db, Some(&sky), PASSWORD).await.unwrap();
        assert!(matches!(answer, Err(Refused::Locked)), "{answer:?}");
    }
}
