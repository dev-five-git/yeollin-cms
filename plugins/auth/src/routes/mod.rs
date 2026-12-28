//! auth plugin routes, mounted under the plugin API namespace.

pub mod otp;
pub mod security;
pub mod setup;

use std::{net::IpAddr, sync::Arc};

use axum::{extract::Path, http::HeaderMap, Extension, Json};
use sea_orm::{
    sea_query::Expr,
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_auth::{cookies, generate_access_token, hash_password, verify_password},
    yeollin_core::Made,
    Authorize, AuthConfig, ClientIp, CurrentUser, EventBus, EventTransaction, PluginError,
};

use crate::models::{retired_username, session, user};
use crate::security::SecuritySettings;
use crate::{
    audit, live, normalize_username, throttle,
    token::{self, TemporaryPassword},
    validate_password, visits,
};

/// Roles this plugin will store.
///
/// Role matching is exact, so `Editor` would grant nothing while looking
/// deliberate. An unrecognised role is refused at the boundary rather than
/// written and discovered later.
const KNOWN_ROLES: [&str; 2] = ["admin", "user"];

/// What requests that create an account make.
const ACCOUNTS: &str = "auth/users";

/// Languages the admin interface is translated into.
const INTERFACE_LOCALES: [&str; 2] = ["ko", "en"];

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    /// Code from the authenticator app, for accounts with two-step verification.
    pub otp_code: Option<String>,
    /// Recovery code to use instead of the app.
    pub recovery_code: Option<String>,
    /// From an `OTP_SETUP_REQUIRED` answer. Together with `otpCode` it connects
    /// the app that signs in from now on. Alone it asks for the same secret again.
    pub enrollment: Option<String>,
    /// Password to use from now on, for accounts that hold a temporary one.
    pub new_password: Option<String>,
}

// Snake_case on the wire, unlike the rest of the API: these two types keep the
// token contract the sign-in page was already written against.
#[derive(Deserialize, Schema)]
pub struct RefreshRequest {
    /// From the cookie of the browser if this is missing.
    pub refresh_token: Option<String>,
}

impl RefreshRequest {
    /// The token, and whether it is from a cookie.
    fn presented(self, headers: &HeaderMap) -> Option<(String, bool)> {
        let kept = || cookies::read(headers, cookies::REFRESH_TOKEN).map(|own| (own.to_string(), true));
        self.refresh_token.map(|own| (own, false)).or_else(kept)
    }
}

#[derive(Serialize, Schema)]
pub struct TokenResponse {
    /// Both tokens are left out if they are in cookies, for the pages of the admin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    pub token_type: String,
    pub expires_in: i64,
    /// Shown once, if signing in also connected an authenticator app.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_codes: Option<Vec<String>>,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UserResponse {
    pub username: String,
    pub role: String,
    /// Name to greet the account by, when one was given.
    pub name: Option<String>,
    /// Interface language the account chose, if it ever did.
    pub locale: Option<String>,
    /// When two-step verification was turned on, if it is.
    pub otp_enabled_at: Option<String>,
    /// How many recovery codes are left if the app no longer works, as the server has another
    /// signing key. Each sign-in takes one until an app is connected again.
    pub recovery_codes_left: Option<u64>,
    /// Whether everyone needs two-step verification, so it cannot be turned off.
    pub otp_required: bool,
    /// How long the page may sit unused before it signs the person out.
    pub idle_timeout_seconds: u64,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileRequest {
    pub locale: Option<String>,
    pub name: Option<String>,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LogoutResponse {
    pub success: bool,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UserSummary {
    pub id: i32,
    pub username: String,
    /// Null for accounts from before names were asked for.
    pub name: Option<String>,
    pub role: String,
    pub otp_enabled: bool,
    /// Null if the person never signed in, or did so before this was recorded.
    pub last_sign_in_at: Option<String>,
    /// Until when the password is a temporary one, if it is. May be in the past.
    pub temporary_password_until: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListUsersResponse {
    pub users: Vec<UserSummary>,
    pub total: u64,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserRequest {
    pub username: String,
    pub name: String,
    pub role: String,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct TemporaryPasswordResponse {
    pub user: UserSummary,
    /// Shown once. The server only keeps a hash of it.
    pub temporary_password: String,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoleRequest {
    pub role: String,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteUserResponse {
    pub success: bool,
}

/// The tokens in cookies, which leaves nothing for the scripts of the page, or in the answer.
fn hand_over(headers: &HeaderMap, in_cookies: bool, mut tokens: TokenResponse) -> (HeaderMap, Json<TokenResponse>) {
    let mut own = HeaderMap::new();
    if in_cookies {
        if let (Some(access), Some(refresh)) = (tokens.access_token.take(), tokens.refresh_token.take()) {
            own = cookies::keep(headers, &access, &refresh);
        }
    }
    (own, Json(tokens))
}

/// Identical for an unknown user and a wrong password, so the endpoint cannot be
/// used to enumerate valid usernames.
fn invalid_credentials() -> PluginError {
    PluginError::unauthorized("Invalid credentials").with_code("INVALID_CREDENTIALS")
}

fn invalid_token() -> PluginError {
    PluginError::unauthorized("Invalid token").with_code("INVALID_TOKEN")
}

/// Start a session, or continue the one whose `family` is given.
async fn issue_tokens(
    db: &impl ConnectionTrait,
    config: &AuthConfig,
    account: &user::Model,
    family: Option<String>,
) -> Result<TokenResponse, PluginError> {
    let family = family.unwrap_or_else(token::generate_session_family);
    let claims = serde_json::json!({ live::SESSION_CLAIM: &family });
    let access_token =
        generate_access_token(config, &account.username, Some(&account.role), Some(claims))
            .map_err(|error| {
            tracing::error!(%error, "failed to sign access token");
            PluginError::internal().with_code("TOKEN_ERROR")
        })?;

    let refresh_token = token::generate_refresh_token();
    let now = chrono::Utc::now();
    let expires_at = now
        + chrono::Duration::from_std(config.refresh_token_expiry)
            .unwrap_or_else(|_| chrono::Duration::days(7));

    session::ActiveModel {
        user_id: Set(account.id),
        family: Set(Some(family)),
        last_used_at: Set(Some(now.into())),
        refresh_token_hash: Set(token::hash_refresh_token(&refresh_token)),
        expires_at: Set(expires_at.into()),
        revoked_at: Set(None),
        created_at: Set(now.into()),
        ..Default::default()
    }
    .insert(db)
    .await?;

    Ok(TokenResponse {
        access_token: Some(access_token),
        refresh_token: Some(refresh_token),
        token_type: "Bearer".to_string(),
        expires_in: config.access_token_expiry.as_secs() as i64,
        recovery_codes: None,
    })
}

/// Exchange a username and password for a token pair.
///
/// An account with two-step verification answers `OTP_REQUIRED` until the same
/// request also carries a code. One with a temporary password answers
/// `PASSWORD_CHANGE_REQUIRED` until it carries a new password. If everyone needs
/// two-step verification, one without it answers `OTP_SETUP_REQUIRED` until the
/// request connects an app.
///
/// If the server has another signing key than when an app was connected, its codes are of no
/// use. The account answers `OTP_DISCONNECTED` until the request carries a recovery code, which
/// is only used up once an app is connected if everyone needs one.
///
/// With the header `Yeollin-Session: cookie`, the tokens come in cookies that no script can read.
#[vespera::route(post, path = "/login", tags = ["auth"])]
pub async fn login(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(events): Extension<EventBus>,
    Extension(ClientIp(source)): Extension<ClientIp>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<TokenResponse>), PluginError> {
    let settings = SecuritySettings::load(&db).await?;
    let outcome = sign_in(&db, &config, &settings, source, &body).await;

    let known = user::Entity::find()
        .filter(user::Column::Username.eq(normalize_username(&body.username)))
        .one(&db)
        .await?;
    let visit = audit::Visit {
        username: known.map(|account| account.username),
        browser: visits::browser(&headers),
    };
    visits::record_sign_in(&events, visit, source, &outcome).await;
    Ok(hand_over(&headers, cookies::are_asked_for(&headers), outcome?))
}

async fn sign_in(
    db: &DatabaseConnection,
    config: &AuthConfig,
    settings: &SecuritySettings,
    source: IpAddr,
    body: &LoginRequest,
) -> Result<TokenResponse, PluginError> {
    settings.admit(source)?;
    let limit = settings.attempts();
    let bucket = throttle::key(&body.username, &source.to_string());

    if throttle::is_locked(&bucket, limit) {
        tracing::warn!(%source, "sign-in throttled");
        return Err(locked(limit));
    }

    // A missing account still counts as a failure, so absent usernames cannot be
    // probed at a higher rate than real ones.
    let Some(account) = user::Entity::find()
        .filter(user::Column::Username.eq(normalize_username(&body.username)))
        .one(db)
        .await?
    else {
        throttle::record_failure(&bucket, limit);
        return Err(invalid_credentials());
    };

    let matches = verify_password(&body.password, &account.password_hash).map_err(|error| {
        tracing::error!(%error, "password verification failed");
        PluginError::internal()
    })?;

    if !matches {
        throttle::record_failure(&bucket, limit);
        return Err(invalid_credentials());
    }

    throttle::clear(&bucket);
    let new_password = replacement_password(&account, body)?;
    let is_cut_off = otp::is_cut_off(config, &account);
    let has_to_connect = settings.require_otp && (is_cut_off || account.otp_nonce.is_none());
    let mut recovery = None;
    if is_cut_off {
        let code = body.recovery_code.as_deref();
        recovery = otp::verify_recovery(db, &account, limit, code, has_to_connect).await?;
    } else if let Some(nonce) = &account.otp_nonce {
        otp::verify_second_step(
            db,
            config,
            &account,
            nonce,
            limit,
            body.otp_code.as_deref(),
            body.recovery_code.as_deref(),
        )
        .await?;
    }
    // Only after the second step, so a temporary password alone changes nothing.
    if let Some(new_password) = new_password {
        apply_new_password(db, account.clone(), new_password).await?;
    }
    let recovery_codes = if has_to_connect {
        let (enrollment, code) = (body.enrollment.as_deref(), body.otp_code.as_deref());
        Some(otp::connect_app(db, config, &account, enrollment, code, recovery).await?)
    } else {
        None
    };
    user::Entity::update_many()
        .col_expr(
            user::Column::LastSignInAt,
            Expr::value(chrono::Utc::now().fixed_offset()),
        )
        .filter(user::Column::Id.eq(account.id))
        .exec(db)
        .await?;
    let tokens = issue_tokens(db, config, &account, None).await?;
    Ok(TokenResponse {
        recovery_codes,
        ..tokens
    })
}

fn locked(limit: throttle::Limit) -> PluginError {
    PluginError::too_many_requests("Too many attempts. Try again later.")
        .with_lock(limit.failures, limit.minutes)
}

/// The password that replaces a temporary one before the first session starts.
fn replacement_password<'a>(
    account: &user::Model,
    body: &'a LoginRequest,
) -> Result<Option<&'a str>, PluginError> {
    let Some(expires_at) = account.password_expires_at else {
        return Ok(None);
    };
    if expires_at < chrono::Utc::now() {
        return Err(PluginError::unauthorized("The temporary password has expired")
            .with_code("TEMPORARY_PASSWORD_EXPIRED"));
    }
    let new_password = body.new_password.as_deref().ok_or_else(|| {
        PluginError::unauthorized("Choose a new password").with_code("PASSWORD_CHANGE_REQUIRED")
    })?;
    validate_password(new_password, &account.username, account.email.as_deref())
        .map_err(PluginError::bad_request)?;
    if new_password == body.password {
        return Err(PluginError::bad_request(
            "The new password must differ from the temporary one",
        ));
    }
    Ok(Some(new_password))
}

/// Exchange a refresh token for a new pair, invalidating the presented one. The new pair comes
/// the way the old token went: in cookies if it is from a cookie.
#[vespera::route(post, path = "/refresh", tags = ["auth"])]
pub async fn refresh(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(ClientIp(source)): Extension<ClientIp>,
    headers: HeaderMap,
    Json(body): Json<RefreshRequest>,
) -> Result<(HeaderMap, Json<TokenResponse>), PluginError> {
    let settings = SecuritySettings::load(&db).await?;
    settings.admit(source)?;
    let (presented, in_cookies) = body.presented(&headers).ok_or_else(invalid_token)?;
    let presented = token::hash_refresh_token(&presented);

    let stored = session::Entity::find()
        .filter(session::Column::RefreshTokenHash.eq(presented))
        .one(&db)
        .await?
        .ok_or_else(invalid_token)?;

    let now = chrono::Utc::now();
    if !live::is_live(&stored, now, &settings) {
        return Err(invalid_token());
    }
    let account = user::Entity::find_by_id(stored.user_id)
        .one(&db)
        .await?
        .ok_or_else(invalid_token)?;

    // In one transaction, so that no request in between finds the session gone.
    let transaction = db.begin().await?;
    // The update decides: of two requests with the same token, only one goes on.
    let spent = session::Entity::update_many()
        .col_expr(session::Column::RevokedAt, Expr::value(now.fixed_offset()))
        .filter(session::Column::Id.eq(stored.id))
        .filter(session::Column::RevokedAt.is_null())
        .exec(&transaction)
        .await?;
    if spent.rows_affected != 1 {
        return Err(invalid_token());
    }
    let tokens = issue_tokens(&transaction, &config, &account, stored.family).await?;
    transaction.commit().await?;
    Ok(hand_over(&headers, in_cookies, tokens))
}

/// End the session that the presented refresh token belongs to, and take it out of the browser if
/// it is from a cookie
#[vespera::route(post, path = "/logout", tags = ["auth"])]
pub async fn logout(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    headers: HeaderMap,
    Json(body): Json<RefreshRequest>,
) -> Result<(HeaderMap, Json<LogoutResponse>), PluginError> {
    let left = |answer: HeaderMap| Ok((answer, Json(LogoutResponse { success: true })));
    // The access token may still be there without it.
    let Some((presented, in_cookies)) = body.presented(&headers) else {
        return left(cookies::forget(&headers));
    };
    let presented = token::hash_refresh_token(&presented);

    if let Some(stored) = session::Entity::find()
        .filter(session::Column::RefreshTokenHash.eq(presented))
        .one(&db)
        .await?
    {
        // The whole sign-in and not only this token, which a renewal may have
        // replaced while this request was on its way.
        let same_session = match stored.family {
            Some(family) => session::Column::Family.eq(family),
            None => session::Column::Id.eq(stored.id),
        };
        let ended = session::Entity::update_many()
            .col_expr(
                session::Column::RevokedAt,
                Expr::value(chrono::Utc::now().fixed_offset()),
            )
            .filter(same_session)
            .filter(session::Column::RevokedAt.is_null())
            .exec(&db)
            .await?;
        let account = user::Entity::find_by_id(stored.user_id).one(&db).await?;
        if let Some(account) = account.filter(|_| ended.rows_affected > 0) {
            let visit = audit::Visit {
                username: Some(account.username),
                browser: visits::browser(&headers),
            };
            visits::record(&events, &audit::SignedOut(visit)).await;
        }
    }

    // Always reports success: whether the token existed is not the caller's business.
    left(if in_cookies { cookies::forget(&headers) } else { HeaderMap::new() })
}

/// Describe the caller identified by the access token
#[vespera::route(get, path = "/me", tags = ["auth"])]
pub async fn me(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<UserResponse>, PluginError> {
    // Read rather than echoed from the token, which outlives a role change.
    let settings = SecuritySettings::load(&db).await?;
    let account = current_account(&db, &current).await?;
    Ok(Json(profile(&db, &config, account, &settings).await?))
}

/// Save the caller's own name and preferences. What is left out stays.
#[vespera::route(patch, path = "/me", tags = ["auth"])]
pub async fn update_me(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(body): Json<UpdateProfileRequest>,
) -> Result<Json<UserResponse>, PluginError> {
    let unknown = |locale: &String| !INTERFACE_LOCALES.contains(&locale.as_str());
    if body.locale.as_ref().is_some_and(unknown) {
        return Err(PluginError::bad_request(format!(
            "Locale must be one of: {}",
            INTERFACE_LOCALES.join(", ")
        )));
    }
    let name = body
        .name
        .map(|name| setup::validate_name(&name).map_err(PluginError::bad_request))
        .transpose()?;

    let account = current_account(&db, &current).await?;
    let username = account.username.clone();
    let before = account.name.clone();
    let mut changed: user::ActiveModel = account.into();
    if let Some(locale) = body.locale {
        changed.locale = Set(Some(locale));
    }
    let renamed = name.filter(|name| before.as_ref() != Some(name));
    if let Some(name) = &renamed {
        changed.name = Set(Some(name.clone()));
    }
    changed.updated_at = Set(chrono::Utc::now().into());

    let mut transaction = events.begin().await?;
    let account = changed.update(transaction.connection()).await?;
    if let Some(to) = renamed {
        let from = before;
        transaction.emit(&audit::UserRenamed { username, from, to }).await?;
    }
    transaction.commit().await?;
    let settings = SecuritySettings::load(&db).await?;
    Ok(Json(profile(&db, &config, account, &settings).await?))
}

async fn current_account(
    db: &DatabaseConnection,
    current: &CurrentUser,
) -> Result<user::Model, PluginError> {
    user::Entity::find()
        .filter(user::Column::Username.eq(normalize_username(&current.sub)))
        .one(db)
        .await?
        .ok_or_else(invalid_credentials)
}

async fn profile(
    db: &DatabaseConnection,
    config: &AuthConfig,
    account: user::Model,
    settings: &SecuritySettings,
) -> Result<UserResponse, PluginError> {
    let recovery_codes_left = if otp::is_cut_off(config, &account) {
        Some(otp::count_recovery_codes(db, account.id).await?)
    } else {
        None
    };
    Ok(UserResponse {
        recovery_codes_left,
        username: account.username,
        role: account.role,
        name: account.name,
        locale: account.locale,
        otp_enabled_at: account.otp_enabled_at.map(|at| at.to_rfc3339()),
        otp_required: settings.require_otp,
        idle_timeout_seconds: settings.idle_timeout().as_secs(),
    })
}

/// What to call an account in a sentence.
#[derive(Debug, Serialize, Schema)]
pub struct AccountNameResponse {
    /// Null if the account has no name or is gone.
    pub name: Option<String>,
}

/// Tell the name behind a username that content or a record mentions
#[vespera::route(get, path = "/names/{username}", tags = ["auth"])]
pub async fn account_name(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Path(username): Path<String>,
) -> Result<Json<AccountNameResponse>, PluginError> {
    current.require_staff()?;
    let account = user::Entity::find()
        .filter(user::Column::Username.eq(normalize_username(&username)))
        .one(&db)
        .await?;
    Ok(Json(AccountNameResponse {
        name: account
            .and_then(|account| account.name)
            .filter(|name| !name.trim().is_empty()),
    }))
}

/// List every account. Administrators only.
#[vespera::route(get, path = "/users", tags = ["auth"])]
pub async fn list_users(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListUsersResponse>, PluginError> {
    // Authentication alone would let any signed-in account read the roster.
    current.require_role("admin")?;

    let accounts = user::Entity::find()
        .order_by_asc(user::Column::Id)
        .all(&db)
        .await?;

    Ok(Json(ListUsersResponse {
        total: accounts.len() as u64,
        users: accounts.into_iter().map(summarize).collect(),
    }))
}

fn summarize(account: user::Model) -> UserSummary {
    UserSummary {
        id: account.id,
        username: account.username,
        name: account.name,
        role: account.role,
        otp_enabled: account.otp_nonce.is_some(),
        last_sign_in_at: account.last_sign_in_at.map(|at| at.to_rfc3339()),
        temporary_password_until: account.password_expires_at.map(|at| at.to_rfc3339()),
        created_at: account.created_at.to_rfc3339(),
    }
}

fn validate_role(raw: &str) -> Result<String, PluginError> {
    let role = raw.trim().to_lowercase();
    if KNOWN_ROLES.contains(&role.as_str()) {
        return Ok(role);
    }
    Err(PluginError::bad_request(format!(
        "Unknown role. Allowed roles are {}.",
        KNOWN_ROLES.join(", ")
    )))
}

async fn find_account(db: &DatabaseConnection, id: i32) -> Result<user::Model, PluginError> {
    user::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("No such user"))
}

/// Refuse a change that would leave the deployment with no administrator.
///
/// Nobody could then promote one back, since promotion itself requires the role.
/// Recovery would mean editing the database by hand.
async fn guard_last_administrator(
    db: &impl ConnectionTrait,
    account: &user::Model,
) -> Result<(), PluginError> {
    if account.role != "admin" {
        return Ok(());
    }

    let administrators = user::Entity::find()
        .filter(user::Column::Role.eq("admin"))
        .count(db)
        .await?;

    if administrators <= 1 {
        return Err(PluginError::conflict(
            "This is the only administrator. Promote another account first.",
        )
        .with_code("LAST_ADMINISTRATOR"));
    }
    Ok(())
}

/// End every session of an account whose password changed.
///
/// A password change is how a compromise is contained, so a refresh token minted
/// before it must stop working.
pub(crate) async fn revoke_sessions(
    db: &impl ConnectionTrait,
    user_id: i32,
) -> Result<(), sea_orm::DbErr> {
    session::Entity::delete_many()
        .filter(session::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(())
}

fn temporary_password() -> Result<TemporaryPassword, PluginError> {
    TemporaryPassword::generate().map_err(|error| {
        tracing::error!(%error, "could not hash password");
        PluginError::internal()
    })
}

/// Create an account with a temporary password, which the person replaces when
/// they first sign in. Administrators only.
#[vespera::route(post, path = "/users", tags = ["auth"])]
pub async fn create_user(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(body): Json<CreateUserRequest>,
) -> Result<Json<TemporaryPasswordResponse>, PluginError> {
    current.require_role("admin")?;

    let username = normalize_username(&body.username);
    setup::validate_username(&username)
        .map_err(|error| PluginError::bad_request(error).with_code("USERNAME_INVALID"))?;
    let name = setup::validate_name(&body.name).map_err(PluginError::bad_request)?;
    let role = validate_role(&body.role)?;
    let temporary = temporary_password()?;

    let mut transaction = events.begin().await?;
    if let Some(made) = transaction.made_before(ACCOUNTS, &current.sub).await? {
        if let Some(account) = untouched(transaction.connection(), &made, &username).await? {
            return start_over(transaction, account, (name, role), temporary, current.sub).await;
        }
    }
    let retired = retired_username::Entity::find_by_id(&username)
        .one(transaction.connection())
        .await?;
    if retired.is_some() {
        return Err(
            PluginError::conflict("That username belonged to a deleted account")
                .with_code("USERNAME_RETIRED"),
        );
    }
    let now = chrono::Utc::now();
    let created = user::ActiveModel {
        username: Set(username),
        name: Set(Some(name)),
        password_hash: Set(temporary.hash),
        password_expires_at: Set(Some(temporary.expires_at.into())),
        role: Set(role),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
        ..Default::default()
    }
    .insert(transaction.connection())
    .await;

    // The unique index decides, not a prior lookup: two concurrent creates would
    // both pass a check-then-insert and one would surface as a 500.
    let account = created.map_err(|error| match error.sql_err() {
        Some(sea_orm::SqlErr::UniqueConstraintViolation(_)) => {
            PluginError::conflict("That username is taken").with_code("USERNAME_TAKEN")
        }
        _ => PluginError::from(error),
    })?;

    transaction.made(ACCOUNTS, &current.sub, &account.id.to_string()).await?;
    transaction
        .emit(&audit::UserCreated {
            username: account.username.clone(),
            role: account.role.clone(),
            by: current.sub,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(TemporaryPasswordResponse {
        user: summarize(account),
        temporary_password: temporary.password,
    }))
}

/// The account that the same request has made before, if nobody has done anything with it.
async fn untouched(
    db: &impl ConnectionTrait,
    made: &Made,
    username: &str,
) -> Result<Option<user::Model>, PluginError> {
    let account = user::Entity::find().filter(user::Column::Username.eq(username)).one(db).await?;
    Ok(account.filter(|account| {
        account.id.to_string() == made.record_id
            && account.last_sign_in_at.is_none()
            && account.updated_at <= made.at
    }))
}

/// The answer with the temporary password got lost, and the server only keeps its hash. So
/// the account gets another one, with what the administrator has entered by now.
async fn start_over(
    mut transaction: EventTransaction,
    account: user::Model,
    (name, role): (String, String),
    temporary: TemporaryPassword,
    by: String,
) -> Result<Json<TemporaryPasswordResponse>, PluginError> {
    let from = account.role.clone();
    let mut changed: user::ActiveModel = account.into();
    changed.name = Set(Some(name));
    changed.role = Set(role);
    let account = changed.update(transaction.connection()).await?;
    let expires_at = Some(temporary.expires_at);
    let account = set_password(transaction.connection(), account, temporary.hash, expires_at).await?;
    transaction.made(ACCOUNTS, &by, &account.id.to_string()).await?;
    let username = account.username.clone();
    if account.role != from {
        let to = account.role.clone();
        let changed = audit::RoleChanged { username: username.clone(), from, to, by: by.clone() };
        transaction.emit(&changed).await?;
    }
    transaction.emit(&audit::PasswordReset { username, by }).await?;
    transaction.commit().await?;
    Ok(Json(TemporaryPasswordResponse {
        user: summarize(account),
        temporary_password: temporary.password,
    }))
}

/// Change the role of someone else. Administrators only.
#[vespera::route(patch, path = "/users/{id}", tags = ["auth"])]
pub async fn update_user_role(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i32>,
    Json(body): Json<UpdateRoleRequest>,
) -> Result<Json<UserSummary>, PluginError> {
    current.require_role("admin")?;

    let role = validate_role(&body.role)?;
    let account = find_account(&db, id).await?;
    if role == account.role {
        return Ok(Json(summarize(account)));
    }
    if account.username == normalize_username(&current.sub) {
        return Err(PluginError::conflict(
            "Another administrator has to change your own role.",
        ));
    }

    let mut transaction = events.begin().await?;
    if role != "admin" {
        guard_last_administrator(transaction.connection(), &account).await?;
    }

    let from = account.role.clone();
    let mut changed: user::ActiveModel = account.into();
    changed.role = Set(role);
    changed.updated_at = Set(chrono::Utc::now().into());
    let account = changed.update(transaction.connection()).await?;

    transaction
        .emit(&audit::RoleChanged {
            username: account.username.clone(),
            from,
            to: account.role.clone(),
            by: current.sub,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(summarize(account)))
}

/// Delete an account and every session it holds. Nobody else can take its username
/// while the activity log mentions it. Administrators only.
#[vespera::route(delete, path = "/users/{id}", tags = ["auth"])]
pub async fn delete_user(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i32>,
) -> Result<Json<DeleteUserResponse>, PluginError> {
    current.require_role("admin")?;

    let account = find_account(&db, id).await?;

    if account.username == normalize_username(&current.sub) {
        return Err(PluginError::conflict(
            "You cannot delete the account you are signed in as.",
        ));
    }

    let mut transaction = events.begin().await?;
    let connection = transaction.connection();
    guard_last_administrator(connection, &account).await?;
    revoke_sessions(connection, account.id).await?;
    otp::delete_recovery_codes(connection, account.id).await?;
    user::Entity::delete_by_id(account.id).exec(connection).await?;
    retired_username::ActiveModel {
        username: Set(account.username.clone()),
        name: Set(account.name),
        retired_at: Set(chrono::Utc::now().into()),
    }
    .insert(connection)
    .await?;

    transaction
        .emit(&audit::UserDeleted {
            username: account.username,
            by: current.sub,
        })
        .await?;
    transaction.commit().await?;

    Ok(Json(DeleteUserResponse { success: true }))
}

/// Check the caller's own password again before a sensitive change.
async fn confirm_password(
    db: &DatabaseConnection,
    account: &user::Model,
    password: &str,
) -> Result<(), PluginError> {
    // Without a limit, a stolen access token could be used to guess the password.
    let limit = SecuritySettings::load(db).await?.attempts();
    let bucket = throttle::key(&account.username, "password-check");
    if throttle::is_locked(&bucket, limit) {
        return Err(locked(limit));
    }

    let matches = verify_password(password, &account.password_hash).map_err(|error| {
        tracing::error!(%error, "password verification failed");
        PluginError::internal()
    })?;
    if !matches {
        throttle::record_failure(&bucket, limit);
        return Err(invalid_credentials());
    }
    throttle::clear(&bucket);
    Ok(())
}

/// Change your own password. Every other session ends; the reply carries a new
/// session for this one.
#[vespera::route(post, path = "/password", tags = ["auth"])]
pub async fn change_password(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(current): Extension<CurrentUser>,
    headers: HeaderMap,
    Json(body): Json<ChangePasswordRequest>,
) -> Result<(HeaderMap, Json<TokenResponse>), PluginError> {
    let account = current_account(&db, &current).await?;
    validate_password(&body.new_password, &account.username, account.email.as_deref())
        .map_err(PluginError::bad_request)?;

    // Proving the current password is what stops a stolen access token from
    // becoming a permanent takeover.
    confirm_password(&db, &account, &body.current_password).await?;

    apply_new_password(&db, account.clone(), &body.new_password).await?;
    // Every session is gone now, so give this device a new one.
    let tokens = issue_tokens(&db, &config, &account, None).await?;
    Ok(hand_over(&headers, cookies::are_asked_for(&headers), tokens))
}

/// Give someone else a temporary password and end their sessions. Administrators
/// only.
#[vespera::route(post, path = "/users/{id}/password", tags = ["auth"])]
pub async fn reset_password(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i32>,
) -> Result<Json<TemporaryPasswordResponse>, PluginError> {
    current.require_role("admin")?;

    let account = find_account(&db, id).await?;
    // Changing your own asks for the current one, which this route does not.
    if account.username == normalize_username(&current.sub) {
        return Err(PluginError::conflict(
            "Change your own password from your account page.",
        ));
    }
    let temporary = temporary_password()?;

    let mut transaction = events.begin().await?;
    let account = set_password(
        transaction.connection(),
        account,
        temporary.hash,
        Some(temporary.expires_at),
    )
    .await?;
    transaction
        .emit(&audit::PasswordReset {
            username: account.username.clone(),
            by: current.sub,
        })
        .await?;
    transaction.commit().await?;

    Ok(Json(TemporaryPasswordResponse {
        user: summarize(account),
        temporary_password: temporary.password,
    }))
}

/// Turn off two-step verification for someone who lost their app and recovery
/// codes. Administrators only.
#[vespera::route(delete, path = "/users/{id}/otp", tags = ["auth"])]
pub async fn reset_user_otp(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i32>,
) -> Result<Json<UserSummary>, PluginError> {
    current.require_role("admin")?;

    let account = find_account(&db, id).await?;
    // Turning off your own asks for the password, which this route does not.
    if account.username == normalize_username(&current.sub) {
        return Err(PluginError::conflict(
            "Turn off your own two-step verification from your account page.",
        ));
    }

    let mut transaction = events.begin().await?;
    let account = otp::remove(transaction.connection(), account).await?;
    transaction
        .emit(&audit::OtpReset {
            username: account.username.clone(),
            by: current.sub,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(summarize(account)))
}

async fn apply_new_password(
    db: &impl ConnectionTrait,
    account: user::Model,
    new_password: &str,
) -> Result<(), PluginError> {
    let password_hash = hash_password(new_password).map_err(|error| {
        tracing::error!(%error, "could not hash password");
        PluginError::internal()
    })?;
    set_password(db, account, password_hash, None).await?;
    Ok(())
}

/// Every session ends with the old password.
async fn set_password(
    db: &impl ConnectionTrait,
    account: user::Model,
    password_hash: String,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
) -> Result<user::Model, PluginError> {
    let mut changed: user::ActiveModel = account.into();
    changed.password_hash = Set(password_hash);
    changed.password_expires_at = Set(expires_at.map(Into::into));
    changed.updated_at = Set(chrono::Utc::now().into());
    let account = changed.update(db).await?;

    revoke_sessions(db, account.id).await?;
    Ok(account)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use rstest::rstest;
    use sea_orm::Database;
    use yeollin_plugin::yeollin_core::{migrate_core, requested_as};

    #[test]
    fn a_known_role_is_accepted() {
        assert_eq!(validate_role("admin").unwrap(), "admin");
        assert_eq!(validate_role("user").unwrap(), "user");
    }

    #[test]
    fn a_role_is_normalised_before_matching() {
        assert_eq!(validate_role("  ADMIN ").unwrap(), "admin");
    }

    #[test]
    fn an_unknown_role_is_refused_rather_than_stored() {
        let refused = validate_role("editor").unwrap_err();

        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn the_refusal_names_the_roles_that_would_work() {
        let refused = validate_role("editor").unwrap_err();
        let body = format!("{refused:?}");

        assert!(body.contains("admin"), "got: {body}");
        assert!(body.contains("user"), "got: {body}");
    }

    const NUMBER: &str = "0b6f0b1e-7d0c-4f8e-9d5a-2f1c8a7b6e5d";

    async fn accounts() -> EventBus {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        EventBus::new(db, []).unwrap()
    }

    /// As the screen does it when the answer to the first one got lost.
    async fn create(
        events: &EventBus,
        username: &str,
        name: &str,
    ) -> Result<TemporaryPasswordResponse, PluginError> {
        let role = Some("admin".to_string());
        let current = CurrentUser { sub: "kim".to_string(), role, data: None };
        let (username, name) = (username.to_string(), name.to_string());
        let body = CreateUserRequest { username, name, role: "user".to_string() };
        let answer = create_user(Extension(events.clone()), Extension(current), Json(body));
        requested_as(NUMBER.to_string(), answer).await.map(|answer| answer.0)
    }

    async fn stored(events: &EventBus, username: &str) -> user::Model {
        let account = user::Entity::find().filter(user::Column::Username.eq(username));
        account.one(events.database()).await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn an_account_whose_password_nobody_saw_gets_another_one() {
        let events = accounts().await;
        let mut last = create(&events, "haneul", "이하늘").await.unwrap();
        for name in ["이하늘", "이하늘빛"] {
            let next = create(&events, "haneul", name).await.unwrap();
            assert_eq!(next.user.id, last.user.id);
            let account = stored(&events, "haneul").await;
            assert_eq!(account.name.as_deref(), Some(name));
            assert!(verify_password(&next.temporary_password, &account.password_hash).unwrap());
            assert!(!verify_password(&last.temporary_password, &account.password_hash).unwrap());
            last = next;
        }
        assert_eq!(user::Entity::find().count(events.database()).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn another_username_is_another_account() {
        let events = accounts().await;
        for username in ["haneul", "haneul2"] {
            create(&events, username, "이하늘").await.unwrap();
        }
        assert_eq!(user::Entity::find().count(events.database()).await.unwrap(), 2);
    }

    #[rstest]
    #[case::someone_signed_in(true, false)]
    #[case::someone_changed_it(false, true)]
    #[tokio::test]
    async fn an_account_in_use_keeps_its_password(#[case] signed_in: bool, #[case] changed: bool) {
        let events = accounts().await;
        create(&events, "haneul", "이하늘").await.unwrap();
        let before = stored(&events, "haneul").await;
        let later = chrono::Utc::now() + chrono::Duration::seconds(1);
        let mut account: user::ActiveModel = before.clone().into();
        if signed_in {
            account.last_sign_in_at = Set(Some(later.into()));
        }
        if changed {
            account.updated_at = Set(later.into());
        }
        account.update(events.database()).await.unwrap();
        let refused = create(&events, "haneul", "이하늘").await.err().unwrap();
        assert_eq!(refused.code(), "USERNAME_TAKEN");
        assert_eq!(stored(&events, "haneul").await.password_hash, before.password_hash);
    }
}
