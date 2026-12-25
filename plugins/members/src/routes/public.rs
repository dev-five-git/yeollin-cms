//! What people do on the site: join, sign in, look after what is known about them, leave.
//!
//! The site sends the token of a session as `Authorization: Bearer …`.

use axum::{
    http::{header::AUTHORIZATION, HeaderMap},
    Extension, Json,
};
use chrono::NaiveDate;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, Set};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{EventBus, Mailer, PluginError, PluginResult};

use crate::{
    digest::{Digester, Of},
    joining::{Entered, Prepared, Problems},
    leaving::{barred_until, last_day, leave, Leaving, Traces},
    models::{accounts, kinds, logins, sessions},
    password,
    rules::{self, email_key, Problem, MIN_PASSWORD_CHARS},
    session::{self, Refused},
    settings::{MemberSettings, Usernames},
};

/// What a site needs to know for its pages.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicMembersResponse {
    /// Whether people can join with a password.
    pub password_sign_up: bool,
    /// What they sign in with.
    pub usernames: Usernames,
    pub min_password_length: u32,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequest {
    /// Only where people choose one.
    pub username: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub password: Option<String>,
    /// The person has said to be 14 or older. Nobody can join without it.
    pub is_fourteen_or_older: Option<bool>,
    /// Language of mails to the person.
    pub locale: Option<String>,
    /// To stay signed in for 30 days after the last visit instead of 12 hours.
    pub stays: Option<bool>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SignInRequest {
    /// The email where that is what people sign in with.
    pub username: Option<String>,
    pub password: Option<String>,
    pub stays: Option<bool>,
}

/// Why someone cannot sign in. Whether to show the reason is up to the site.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct RestrictionNotice {
    pub reason: String,
    /// Last day on which the person cannot sign in, as the clocks of the site count days.
    /// Nothing without an end.
    pub until: Option<NaiveDate>,
}

/// Either a session or a restriction.
#[derive(Debug, Default, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SignedInResponse {
    pub token: Option<String>,
    pub expires_at: Option<String>,
    pub restriction: Option<RestrictionNotice>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberResponse {
    pub id: String,
    pub username: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    /// Slug of the kind of member.
    pub kind: String,
    pub locale: Option<String>,
    pub joined_at: String,
    /// Services that the person signs in with, such as `kakao`.
    pub logins: Vec<String>,
    pub has_password: bool,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMemberRequest {
    pub name: Option<String>,
    /// Empty to remove it.
    pub phone: Option<String>,
    pub locale: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeEmailRequest {
    pub email: Option<String>,
    /// The one of now.
    pub password: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
    /// The one of now.
    pub current: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LeaveRequest {
    /// The one of now.
    pub password: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ForgotRequest {
    pub email: Option<String>,
    /// Language of the mail.
    pub locale: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ResetRequest {
    /// Of the link in the mail.
    pub token: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DoneResponse {
    pub done: bool,
}

fn done() -> Json<DoneResponse> {
    Json(DoneResponse { done: true })
}

fn refused(problems: Problems) -> PluginError {
    PluginError::invalid_fields(problems.iter().map(|(field, problem)| (*field, problem.name())))
}

fn problem(field: &'static str, problem: Problem) -> PluginError {
    refused(Problems::from([(field, problem)]))
}

fn token_in(headers: &HeaderMap) -> Option<&str> {
    headers.get(AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ").map(str::trim)
}

/// Whoever is signed in on the site.
async fn current(
    db: &impl ConnectionTrait,
    headers: &HeaderMap,
) -> PluginResult<(accounts::Model, sessions::Model)> {
    let own = match token_in(headers) {
        Some(token) => session::member_of(db, token).await?,
        None => None,
    };
    own.ok_or_else(|| PluginError::unauthorized("Sign in first").with_code("SIGNED_OUT"))
}

fn wrong(refusal: Refused) -> PluginError {
    match refusal {
        Refused::Locked => PluginError::too_many_requests("Too many wrong passwords")
            .with_lock(session::MAX_FAILURES.unsigned_abs(), session::LOCK_MINUTES)
            .with_code("LOCKED"),
        // Whoever is restricted is not signed in, and hears of it when signing in.
        Refused::Wrong | Refused::Restricted(_) => {
            PluginError::unauthorized("The username or the password is wrong")
                .with_code("WRONG_PASSWORD")
        }
    }
}

/// Ask for the password once more before something that cannot be taken back.
async fn confirm(
    db: &impl ConnectionTrait,
    member: &accounts::Model,
    password: Option<String>,
) -> PluginResult<()> {
    let password = password.unwrap_or_default();
    session::check_password(db, Some(member), &password).await?.map_err(wrong)
}

/// Tell a site how people can join.
#[vespera::route(get, tags = ["members"])]
pub async fn public_members(
    Extension(events): Extension<EventBus>,
) -> Result<Json<PublicMembersResponse>, PluginError> {
    let settings = MemberSettings::read(events.database()).await?;
    Ok(Json(PublicMembersResponse {
        password_sign_up: settings.password_sign_up,
        usernames: settings.usernames,
        min_password_length: u32::try_from(MIN_PASSWORD_CHARS).unwrap_or_default(),
    }))
}

/// Join with a password. The person is signed in afterwards.
#[vespera::route(post, path = "/join", tags = ["members"])]
pub async fn join_site(
    Extension(events): Extension<EventBus>,
    Json(request): Json<JoinRequest>,
) -> Result<Json<SignedInResponse>, PluginError> {
    let db = events.database();
    let settings = MemberSettings::read(db).await?;
    if !settings.password_sign_up {
        let closed = "Nobody can join with a password here";
        return Err(PluginError::forbidden(closed).with_code("SIGN_UP_OFF"));
    }
    let chosen = settings.usernames == Usernames::Chosen;
    let newcomer = Entered {
        username: chosen.then(|| request.username.unwrap_or_default()),
        name: request.name.unwrap_or_default(),
        email: request.email.unwrap_or_default(),
        phone: request.phone.unwrap_or_default(),
        password: request.password.unwrap_or_default(),
        is_fourteen_or_older: request.is_fourteen_or_older.unwrap_or_default(),
        language: request.locale,
    }
    .check()
    .map_err(refused)?;
    let prepared = Prepared::of(newcomer, &Digester::of_site(db).await?).await?;

    let transaction = events.begin().await?;
    let id = prepared.join(transaction.connection()).await?.map_err(refused)?;
    let stays = request.stays.unwrap_or_default();
    let (token, until) = session::sign_in(transaction.connection(), &id, stays).await?;
    transaction.commit().await?;
    Ok(Json(SignedInResponse {
        token: Some(token),
        expires_at: Some(until.to_rfc3339()),
        restriction: None,
    }))
}

/// Sign in with a password. People who are restricted get no token, but the reason.
#[vespera::route(post, path = "/sign-in", tags = ["members"])]
pub async fn sign_in_member(
    Extension(events): Extension<EventBus>,
    Json(request): Json<SignInRequest>,
) -> Result<Json<SignedInResponse>, PluginError> {
    let db = events.database();
    let entered = request.username.unwrap_or_default().trim().to_lowercase();
    let own = match MemberSettings::read(db).await?.usernames {
        Usernames::Chosen => accounts::Column::UsernameKey.eq(entered),
        Usernames::Email => accounts::Column::EmailKey.eq(entered),
    };
    let member = accounts::Entity::find().filter(own).one(db).await?;
    let password = request.password.unwrap_or_default();
    match session::check_password(db, member.as_ref(), &password).await? {
        Err(Refused::Restricted(own)) => {
            let clock = Clock::read(db).await?;
            return Ok(Json(SignedInResponse {
                restriction: Some(RestrictionNotice {
                    reason: own.reason,
                    until: own.ends_at.map(|end| last_day(&clock, end)),
                }),
                ..Default::default()
            }));
        }
        Err(refusal) => return Err(wrong(refusal)),
        Ok(()) => {}
    }
    let member = member.ok_or_else(PluginError::internal)?;
    let transaction = events.begin().await?;
    let stays = request.stays.unwrap_or_default();
    let (token, until) = session::sign_in(transaction.connection(), &member.id, stays).await?;
    transaction.commit().await?;
    Ok(Json(SignedInResponse {
        token: Some(token),
        expires_at: Some(until.to_rfc3339()),
        restriction: None,
    }))
}

/// End the session of the token. Nothing happens if it has ended already.
#[vespera::route(post, path = "/sign-out", tags = ["members"])]
pub async fn sign_out_member(
    Extension(events): Extension<EventBus>,
    headers: HeaderMap,
) -> Result<Json<DoneResponse>, PluginError> {
    if let Some(token) = token_in(&headers) {
        sessions::Entity::delete_many()
            .filter(sessions::Column::TokenHash.eq(session::hash_of(token)))
            .exec(events.database())
            .await?;
    }
    Ok(done())
}

async fn shown(db: &impl ConnectionTrait, member: accounts::Model) -> PluginResult<MemberResponse> {
    let kind = kinds::Entity::find_by_id(&member.kind_id).one(db).await?;
    let logins = logins::Entity::find()
        .filter(logins::Column::MemberId.eq(&member.id))
        .order_by_asc(logins::Column::Id)
        .all(db)
        .await?;
    Ok(MemberResponse {
        id: member.id,
        username: member.username,
        name: member.name,
        email: member.email,
        phone: member.phone,
        kind: kind.map(|kind| kind.slug).unwrap_or_default(),
        locale: member.language,
        joined_at: member.joined_at.to_rfc3339(),
        logins: logins.into_iter().map(|login| login.provider).collect(),
        has_password: member.password_hash.is_some(),
    })
}

/// Read what is known about whoever is signed in.
#[vespera::route(get, path = "/me", tags = ["members"])]
pub async fn read_own_member(
    Extension(events): Extension<EventBus>,
    headers: HeaderMap,
) -> Result<Json<MemberResponse>, PluginError> {
    let (member, _) = current(events.database(), &headers).await?;
    Ok(Json(shown(events.database(), member).await?))
}

/// Change the name, the phone number, or the language of mails.
#[vespera::route(patch, path = "/me", tags = ["members"])]
pub async fn update_own_member(
    Extension(events): Extension<EventBus>,
    headers: HeaderMap,
    Json(request): Json<UpdateMemberRequest>,
) -> Result<Json<MemberResponse>, PluginError> {
    let db = events.database();
    let (mut member, _) = current(db, &headers).await?;
    let mut problems = Problems::new();
    if let Some(name) = request.name {
        match rules::name(&name) {
            Ok(name) => member.name = Some(name),
            Err(problem) => {
                problems.insert("name", problem);
            }
        }
    }
    if let Some(phone) = request.phone {
        match rules::phone(&phone) {
            Ok(phone) => member.phone = phone,
            Err(problem) => {
                problems.insert("phone", problem);
            }
        }
    }
    if !problems.is_empty() {
        return Err(refused(problems));
    }
    member.language = request.locale.or(member.language);
    accounts::Entity::update_many()
        .set(accounts::ActiveModel {
            name: Set(member.name.clone()),
            phone: Set(member.phone.clone()),
            language: Set(member.language.clone()),
            ..Default::default()
        })
        .filter(accounts::Column::Id.eq(&member.id))
        .exec(db)
        .await?;
    Ok(Json(shown(db, member).await?))
}

/// Change the email, with the password once more.
#[vespera::route(post, path = "/email", tags = ["members"])]
pub async fn change_member_email(
    Extension(events): Extension<EventBus>,
    headers: HeaderMap,
    Json(request): Json<ChangeEmailRequest>,
) -> Result<Json<MemberResponse>, PluginError> {
    let db = events.database();
    let (mut member, _) = current(db, &headers).await?;
    let email = rules::email(&request.email.unwrap_or_default())
        .map_err(|reason| problem("email", reason))?;
    confirm(db, &member, request.password).await?;
    let key = email_key(&email);
    let digest = Digester::of_site(db).await?.digest(Of::Email, &key).await?;

    let transaction = events.begin().await?;
    let other = accounts::Entity::find()
        .filter(accounts::Column::EmailKey.eq(&key))
        .filter(accounts::Column::Id.ne(&member.id))
        .one(transaction.connection())
        .await?;
    // The same answer as when someone joins.
    if other.is_some() || barred_until(transaction.connection(), &digest).await?.is_some() {
        return Err(problem("email", Problem::Taken));
    }
    accounts::Entity::update_many()
        .set(accounts::ActiveModel {
            email: Set(Some(email.clone())),
            email_key: Set(Some(key)),
            ..Default::default()
        })
        .filter(accounts::Column::Id.eq(&member.id))
        .exec(transaction.connection())
        .await?;
    password::end_links(transaction.connection(), &member.id).await?;
    transaction.commit().await?;
    member.email = Some(email);
    Ok(Json(shown(db, member).await?))
}

/// Choose another password. Every session ends, and the person gets a new one.
#[vespera::route(post, path = "/password", tags = ["members"])]
pub async fn change_member_password(
    Extension(events): Extension<EventBus>,
    headers: HeaderMap,
    Json(request): Json<ChangePasswordRequest>,
) -> Result<Json<SignedInResponse>, PluginError> {
    let db = events.database();
    let (member, own) = current(db, &headers).await?;
    let entered = request.password.unwrap_or_default();
    rules::password(&entered, member.username.as_deref(), member.email.as_deref())
        .map_err(|reason| problem("password", reason))?;
    confirm(db, &member, request.current).await?;
    let hash = password::hashed(entered).await?;

    let transaction = events.begin().await?;
    password::change(transaction.connection(), &member.id, hash).await?;
    let (token, until) =
        session::sign_in(transaction.connection(), &member.id, own.stays).await?;
    transaction.commit().await?;
    Ok(Json(SignedInResponse {
        token: Some(token),
        expires_at: Some(until.to_rfc3339()),
        restriction: None,
    }))
}

/// Leave, with the password once more. Nobody can take it back.
#[vespera::route(post, path = "/leave", tags = ["members"])]
pub async fn leave_site(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    headers: HeaderMap,
    Json(request): Json<LeaveRequest>,
) -> Result<Json<DoneResponse>, PluginError> {
    let db = events.database();
    let (member, _) = current(db, &headers).await?;
    confirm(db, &member, request.password).await?;
    let leaving = Leaving::now(db, &member, None).await?;
    let traces = Traces::of(db, &Digester::of_site(db).await?, &member, &leaving).await?;

    let transaction = events.begin().await?;
    leave(transaction.connection(), mailer, &member, leaving, traces, None).await?;
    transaction.commit().await?;
    Ok(done())
}

/// Ask for a link to choose another password. The answer is always the same.
#[vespera::route(post, path = "/forgot", tags = ["members"])]
pub async fn forgot_member_password(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Json(request): Json<ForgotRequest>,
) -> Result<Json<DoneResponse>, PluginError> {
    let email = rules::email(&request.email.unwrap_or_default())
        .map_err(|reason| problem("email", reason))?;
    let settings = MemberSettings::read(events.database()).await?;
    let transaction = events.begin().await?;
    password::send_link(transaction.connection(), mailer, &settings, &email, request.locale)
        .await?;
    transaction.commit().await?;
    Ok(done())
}

/// Choose another password with the link of a mail. It works once, and ends every session.
#[vespera::route(post, path = "/reset", tags = ["members"])]
pub async fn reset_member_password(
    Extension(events): Extension<EventBus>,
    Json(request): Json<ResetRequest>,
) -> Result<Json<DoneResponse>, PluginError> {
    let token = request.token.unwrap_or_default();
    let member = password::member_of_link(events.database(), &token).await?;
    let entered = request.password.unwrap_or_default();
    rules::password(&entered, member.username.as_deref(), member.email.as_deref())
        .map_err(|reason| problem("password", reason))?;
    let hash = password::hashed(entered).await?;

    let transaction = events.begin().await?;
    // Two at once would both have found it unused.
    let member = password::member_of_link(transaction.connection(), &token).await?;
    password::change(transaction.connection(), &member.id, hash).await?;
    transaction.commit().await?;
    Ok(done())
}
