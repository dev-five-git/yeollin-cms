//! Signing in, and who is signed in.
//!
//! The site gets a random token, and the database only its hash. Every request looks the
//! person up again, so a restriction ends what is open at once.

use std::{future::Future, pin::Pin, sync::LazyLock};

use axum::http::{header::AUTHORIZATION, HeaderMap};
use chrono::{DateTime, Duration, FixedOffset, Utc};
use data_encoding::HEXLOWER;
use sea_orm::{
    sea_query::{CaseStatement, Expr},
    ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter, Set,
};
use sha2::{Digest, Sha256};
use yeollin_auth::{hash_password, verify_password};
use yeollin_plugin::{PluginError, PluginResult, ShownVisitor, VisitorBook};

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
///
/// Not for use in a transaction, which would hide an attempt from others until it is over.
pub(crate) async fn check_password(
    db: &impl ConnectionTrait,
    member: Option<&accounts::Model>,
    password: &str,
) -> PluginResult<Result<(), Refused>> {
    let now = Utc::now().fixed_offset();
    let member = member.filter(|own| own.password_hash.is_some());
    let mut left = 0;
    if let Some(member) = member {
        match take_attempt(db, &member.id, now).await? {
            Some(attempts) => left = attempts,
            None => return Ok(Err(Refused::Locked)),
        }
    }
    let hash = member.and_then(|own| own.password_hash.clone());
    let password = password.to_string();
    let right = tokio::task::spawn_blocking(move || {
        let hash = hash.or_else(|| NOBODYS.clone())?;
        verify_password(&password, &hash).ok()
    })
    .await
    .map_err(|_| PluginError::internal())?
    .unwrap_or(false);
    let Some(member) = member else {
        return Ok(Err(Refused::Wrong));
    };
    if !right {
        return Ok(Err(if left == 0 { Refused::Locked } else { Refused::Wrong }));
    }
    change(db, &member.id, accounts::ActiveModel {
        failures: Set(0),
        locked_until: Set(None),
        ..Default::default()
    })
    .await?;
    match restriction_of(db, &member.id, now).await? {
        Some(restriction) => Ok(Err(Refused::Restricted(restriction))),
        None => Ok(Ok(())),
    }
}

/// Spend one attempt before the password is checked, and tell how many are left. Nothing if
/// there are none, and for as long as the lock lasts.
///
/// The database adds to what it has at that moment. Many guesses at once would otherwise all
/// begin with the same number, and count as one.
async fn take_attempt(
    db: &impl ConnectionTrait,
    member_id: &str,
    now: DateTime<FixedOffset>,
) -> PluginResult<Option<i32>> {
    let failures = accounts::Column::Failures;
    let more = sea_orm::ExprTrait::add(Expr::col(failures), 1);
    // A lock that is over leaves its failures behind.
    let count = CaseStatement::new()
        .case(failures.gte(MAX_FAILURES), 1)
        .finally(more);
    let lock = CaseStatement::new()
        .case(failures.eq(MAX_FAILURES - 1), now + Duration::minutes(i64::from(LOCK_MINUTES)))
        .finally(None::<DateTime<FixedOffset>>);
    let open = Condition::any()
        .add(accounts::Column::LockedUntil.is_null())
        .add(accounts::Column::LockedUntil.lte(now));
    let taken = accounts::Entity::update_many()
        .col_expr(failures, count.into())
        .col_expr(accounts::Column::LockedUntil, lock.into())
        .filter(accounts::Column::Id.eq(member_id))
        .filter(open)
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        return Ok(None);
    }
    let own = accounts::Entity::find_by_id(member_id).one(db).await?;
    Ok(own.map(|own| (MAX_FAILURES - own.failures).max(0)))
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

/// The token of whoever sends a request, if it has one.
pub(crate) fn token_in(headers: &HeaderMap) -> Option<&str> {
    headers.get(AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ").map(str::trim)
}

pub(crate) fn signed_out() -> PluginError {
    PluginError::unauthorized("Sign in first").with_code("SIGNED_OUT")
}

/// For other plugins, which know members by their ID only.
fn find_visitor<'a>(
    db: &'a DatabaseConnection,
    headers: &'a HeaderMap,
) -> Pin<Box<dyn Future<Output = PluginResult<Option<String>>> + Send + 'a>> {
    Box::pin(async move {
        let Some(token) = token_in(headers) else { return Ok(None) };
        let (member, _) = member_of(db, token).await?.ok_or_else(signed_out)?;
        Ok(Some(member.id))
    })
}

fn show_visitor<'a>(
    db: &'a DatabaseConnection,
    id: &'a str,
) -> Pin<Box<dyn Future<Output = PluginResult<Option<ShownVisitor>>> + Send + 'a>> {
    Box::pin(async move {
        let found = accounts::Entity::find_by_id(id).one(db).await?;
        Ok(found.map(|own| ShownVisitor {
            page: format!("/members?id={}", own.id),
            // Whoever came from another service may have told neither.
            name: own.username.or(own.email).or(own.name).unwrap_or(own.id),
        }))
    })
}

pub(crate) const VISITORS: VisitorBook = VisitorBook { find: find_visitor, show: show_visitor };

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
    use rstest::rstest;
    use sea_orm::Database;
    use yeollin_plugin::yeollin_core::migrate_core;

    use super::*;

    const PASSWORD: &str = "blue-door 27";

    /// A site with one member.
    async fn site() -> DatabaseConnection {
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
        db
    }

    async fn sky(db: &DatabaseConnection) -> accounts::Model {
        accounts::Entity::find_by_id("sky").one(db).await.unwrap().unwrap()
    }

    #[rstest]
    #[case::member("Bearer {token}", Ok(Some("sky")))]
    #[case::nobody_in_particular("", Ok(None))]
    #[case::other_way_to_sign_in("Basic {token}", Ok(None))]
    #[case::session_that_is_over("Bearer {token}0", Err(()))]
    #[tokio::test]
    async fn others_hear_who_sends_a_request(
        #[case] sent: &str,
        #[case] expected: Result<Option<&str>, ()>,
    ) {
        let db = site().await;
        let (token, _) = sign_in(&db, "sky", false).await.unwrap();
        let mut headers = HeaderMap::new();
        if !sent.is_empty() {
            headers.insert(AUTHORIZATION, sent.replace("{token}", &token).parse().unwrap());
        }
        let found = find_visitor(&db, &headers).await.map_err(|_| ());
        assert_eq!(found, expected.map(|id| id.map(String::from)));
    }

    #[rstest]
    #[case::username(Some("sky1004"), Some("sky@example.com"), Some("김하늘"), "sky1004")]
    #[case::email(None, Some("sky@example.com"), Some("김하늘"), "sky@example.com")]
    #[case::name(None, None, Some("김하늘"), "김하늘")]
    #[case::nothing(None, None, None, "sky")]
    #[tokio::test]
    async fn administrators_see_whom_an_id_belongs_to(
        #[case] username: Option<&str>,
        #[case] email: Option<&str>,
        #[case] name: Option<&str>,
        #[case] expected: &str,
    ) {
        let db = site().await;
        let own = accounts::ActiveModel {
            username: Set(username.map(String::from)),
            email: Set(email.map(String::from)),
            name: Set(name.map(String::from)),
            ..Default::default()
        };
        let one = accounts::Entity::update_many().set(own).filter(accounts::Column::Id.eq("sky"));
        one.exec(&db).await.unwrap();
        let shown = show_visitor(&db, "sky").await.unwrap().unwrap();
        assert_eq!((shown.name.as_str(), shown.page.as_str()), (expected, "/members?id=sky"));
        assert_eq!(show_visitor(&db, "nobody").await.unwrap(), None);
    }

    #[tokio::test]
    async fn many_guesses_at_once_count_one_by_one() {
        let db = site().await;
        let member = sky(&db).await;
        let mut guesses = tokio::task::JoinSet::new();
        for number in 0..10 {
            let (db, member) = (db.clone(), member.clone());
            guesses.spawn(async move {
                check_password(&db, Some(&member), &format!("guess {number}")).await.unwrap()
            });
        }
        let answers = guesses.join_all().await;
        let checked = answers.iter().filter(|own| matches!(own, Err(Refused::Wrong))).count();
        assert!(checked < 5, "{checked} guesses were told to be wrong");
        let answer = check_password(&db, Some(&sky(&db).await), PASSWORD).await.unwrap();
        assert!(matches!(answer, Err(Refused::Locked)), "{answer:?}");
    }

    #[tokio::test]
    async fn attempts_come_back_with_the_right_password_or_after_the_lock() {
        let db = site().await;
        let now = Utc::now().fixed_offset();
        for left in [4, 3] {
            assert_eq!(take_attempt(&db, "sky", now).await.unwrap(), Some(left));
        }
        assert!(check_password(&db, Some(&sky(&db).await), PASSWORD).await.unwrap().is_ok());
        for left in [4, 3, 2, 1, 0] {
            assert_eq!(take_attempt(&db, "sky", now).await.unwrap(), Some(left));
        }
        let minutes = |minutes: i64| now + Duration::minutes(minutes);
        assert_eq!(take_attempt(&db, "sky", minutes(4)).await.unwrap(), None);
        assert_eq!(take_attempt(&db, "sky", minutes(5)).await.unwrap(), Some(4));
        assert_eq!(take_attempt(&db, "sky", minutes(5)).await.unwrap(), Some(3));
    }
}
