//! People who join with a username or an email, and a password.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, FixedOffset, Utc};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, Set};
use yeollin_plugin::{yeollin_core::random_id, PluginError, PluginResult};

use crate::{
    digest::{Digester, Of},
    leaving::barred_until,
    models::{accounts, kinds, retired_usernames},
    password::hashed,
    rules::{self, email_key, Problem},
    social::Person,
};

/// On the whole site, as one address may ask for many people.
const MOST_PER_HOUR: u64 = 1_000;

/// What someone enters.
#[derive(Clone, Debug, Default)]
pub(crate) struct Entered {
    /// Left out on sites where the email is the username.
    pub username: Option<String>,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub password: String,
    /// The person says to be 14 or older. The law wants the consent of a parent below that.
    pub is_fourteen_or_older: bool,
    pub language: Option<String>,
}

/// What was entered, as it is stored.
#[derive(Clone, Debug)]
pub(crate) struct Newcomer {
    username: Option<String>,
    name: String,
    email: String,
    phone: Option<String>,
    password: String,
    language: Option<String>,
}

/// Fields with the reason why they cannot stay as they are.
pub(crate) type Problems = BTreeMap<&'static str, Problem>;

pub(crate) fn refused(problems: Problems) -> PluginError {
    PluginError::invalid_fields(problems.iter().map(|(field, problem)| (*field, problem.name())))
}

pub(crate) fn problem(field: &'static str, problem: Problem) -> PluginError {
    refused(Problems::from([(field, problem)]))
}

impl Entered {
    /// Everything that is wrong at once, so that nobody corrects one field at a time.
    pub(crate) fn check(self) -> Result<Newcomer, Problems> {
        let mut problems = Problems::new();
        let mut note = |field, problem| {
            problems.insert(field, problem);
        };
        let username = match self.username.as_deref().map(rules::username) {
            Some(Err(problem)) => {
                note("username", problem);
                None
            }
            Some(Ok(username)) => Some(username),
            None => None,
        };
        let name = rules::name(&self.name).map_err(|problem| note("name", problem)).ok();
        let email = rules::email(&self.email).map_err(|problem| note("email", problem)).ok();
        let phone = rules::phone(&self.phone).map_err(|problem| note("phone", problem)).ok();
        let entered = self.username.as_deref().map(str::trim);
        if let Err(problem) = rules::password(&self.password, entered, Some(self.email.trim())) {
            note("password", problem);
        }
        if !self.is_fourteen_or_older {
            note("isFourteenOrOlder", Problem::Missing);
        }
        match (problems.is_empty(), name, email, phone) {
            (true, Some(name), Some(email), Some(phone)) => Ok(Newcomer {
                username,
                name,
                email,
                phone,
                password: self.password,
                language: self.language,
            }),
            _ => Err(problems),
        }
    }
}

async fn ensure_room(db: &impl ConnectionTrait, now: DateTime<FixedOffset>) -> PluginResult<()> {
    let recent = accounts::Entity::find()
        .filter(accounts::Column::JoinedAt.gte(now - Duration::hours(1)))
        // Hundreds that an administrator registers at once keep nobody out.
        .filter(accounts::Column::RegisteredBy.is_null())
        .count(db)
        .await?;
    if recent >= MOST_PER_HOUR {
        return Err(PluginError::too_many_requests(
            "Too many people are joining at the moment. Please try again later.",
        ));
    }
    Ok(())
}

/// The kind that new members are of.
pub(crate) async fn default_kind(db: &impl ConnectionTrait) -> PluginResult<kinds::Model> {
    kinds::Entity::find()
        .filter(kinds::Column::IsDefault.eq(true))
        .one(db)
        .await?
        .ok_or_else(PluginError::internal)
}

/// Make someone a member whom another service knows, and who has said to be 14 or older.
/// Whether the email is free is up to the caller.
pub(crate) async fn join_from(
    db: &impl ConnectionTrait,
    person: &Person,
    language: Option<String>,
) -> PluginResult<String> {
    let now = Utc::now().fixed_offset();
    ensure_room(db, now).await?;
    let id = random_id();
    accounts::Entity::insert(accounts::ActiveModel {
        id: Set(id.clone()),
        name: Set(person.name.clone()),
        email: Set(person.email.clone()),
        email_key: Set(person.email.as_deref().map(email_key)),
        kind_id: Set(default_kind(db).await?.id),
        language: Set(language),
        age_checked_at: Set(Some(now)),
        joined_at: Set(now),
        ..Default::default()
    })
    .exec_without_returning(db)
    .await?;
    Ok(id)
}

/// Values and the password hash, which take a moment. Compute them before the transaction.
pub(crate) struct Prepared {
    newcomer: Newcomer,
    password_hash: String,
    username_digest: Option<String>,
    email_digest: String,
}

impl Prepared {
    pub(crate) async fn of(newcomer: Newcomer, digester: &Digester) -> PluginResult<Self> {
        let password_hash = hashed(newcomer.password.clone()).await?;
        let username_digest = match &newcomer.username {
            Some(username) => Some(digester.digest(Of::Username, username).await?),
            None => None,
        };
        let email_digest = digester.digest(Of::Email, &email_key(&newcomer.email)).await?;
        Ok(Self { newcomer, password_hash, username_digest, email_digest })
    }

    /// Make the person a member, unless someone else has the username or the email.
    ///
    /// People who cannot come back yet hear the same as if the address were taken. A word
    /// of its own would tell anyone who asks that this person was restricted.
    pub(crate) async fn join(
        self,
        db: &impl ConnectionTrait,
    ) -> PluginResult<Result<String, Problems>> {
        let now = Utc::now().fixed_offset();
        ensure_room(db, now).await?;

        let mut problems = Problems::new();
        if let (Some(username), Some(digest)) = (&self.newcomer.username, &self.username_digest) {
            let own = accounts::Column::UsernameKey.eq(username);
            let retired = retired_usernames::Entity::find_by_id(digest).one(db).await?;
            if retired.is_some()
                || accounts::Entity::find().filter(own).one(db).await?.is_some()
            {
                problems.insert("username", Problem::Taken);
            }
        }
        let own = accounts::Column::EmailKey.eq(email_key(&self.newcomer.email));
        let barred = barred_until(db, &self.email_digest).await?;
        if barred.is_some() || accounts::Entity::find().filter(own).one(db).await?.is_some() {
            problems.insert("email", Problem::Taken);
        }
        if !problems.is_empty() {
            return Ok(Err(problems));
        }

        let kind = default_kind(db).await?;
        let id = random_id();
        let Newcomer { username, name, email, phone, language, .. } = self.newcomer;
        accounts::Entity::insert(accounts::ActiveModel {
            id: Set(id.clone()),
            username_key: Set(username.clone()),
            username: Set(username),
            name: Set(Some(name)),
            email_key: Set(Some(email_key(&email))),
            email: Set(Some(email)),
            phone: Set(phone),
            password_hash: Set(Some(self.password_hash)),
            kind_id: Set(kind.id),
            language: Set(language),
            age_checked_at: Set(Some(now)),
            joined_at: Set(now),
            ..Default::default()
        })
        .exec_without_returning(db)
        .await?;
        Ok(Ok(id))
    }
}
