//! auth plugin routes, mounted under the plugin API namespace.

pub mod otp;
pub mod setup;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    extract::{ConnectInfo, Path},
    Extension, Json,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter, Set,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_auth::{generate_access_token, hash_password, verify_password},
    Authorize, AuthConfig, CurrentUser, Event, EventBus, PluginError,
};

use crate::models::{session, user};
use crate::{normalize_username, validate_password, throttle, token};

/// Roles this plugin will store.
///
/// Role matching is exact, so `Editor` would grant nothing while looking
/// deliberate. An unrecognised role is refused at the boundary rather than
/// written and discovered later.
const KNOWN_ROLES: [&str; 2] = ["admin", "user"];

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
    /// Password to use from now on, for accounts that hold a temporary one.
    pub new_password: Option<String>,
}

// Snake_case on the wire, unlike the rest of the API: these two types keep the
// token contract the sign-in page was already written against.
#[derive(Deserialize, Schema)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Serialize, Schema)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: i64,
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
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileRequest {
    pub locale: String,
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
    pub role: String,
    pub otp_enabled: bool,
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
    pub password: String,
    pub role: String,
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

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordRequest {
    pub new_password: String,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteUserResponse {
    pub success: bool,
}

/// Identical for an unknown user and a wrong password, so the endpoint cannot be
/// used to enumerate valid usernames.
fn invalid_credentials() -> PluginError {
    PluginError::unauthorized("Invalid credentials").with_code("INVALID_CREDENTIALS")
}

fn invalid_token() -> PluginError {
    PluginError::unauthorized("Invalid token").with_code("INVALID_TOKEN")
}

async fn issue_tokens(
    db: &DatabaseConnection,
    config: &AuthConfig,
    account: &user::Model,
) -> Result<Json<TokenResponse>, PluginError> {
    let access_token = generate_access_token(config, &account.username, Some(&account.role), None)
        .map_err(|error| {
            tracing::error!(%error, "failed to sign access token");
            PluginError::internal().with_code("TOKEN_ERROR")
        })?;

    let refresh_token = token::generate_refresh_token();
    let expires_at = chrono::Utc::now()
        + chrono::Duration::from_std(config.refresh_token_expiry)
            .unwrap_or_else(|_| chrono::Duration::days(7));

    session::ActiveModel {
        user_id: Set(account.id),
        refresh_token_hash: Set(token::hash_refresh_token(&refresh_token)),
        expires_at: Set(expires_at.into()),
        revoked_at: Set(None),
        created_at: Set(chrono::Utc::now().into()),
        ..Default::default()
    }
    .insert(db)
    .await?;

    Ok(Json(TokenResponse {
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: config.access_token_expiry.as_secs() as i64,
    }))
}

/// Exchange a username and password for a token pair.
///
/// An account with two-step verification answers `OTP_REQUIRED` until the same
/// request also carries a code. One with a temporary password answers
/// `PASSWORD_CHANGE_REQUIRED` until it carries a new password.
#[vespera::route(post, path = "/login", tags = ["auth"])]
pub async fn login(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    ConnectInfo(source): ConnectInfo<SocketAddr>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<TokenResponse>, PluginError> {
    let bucket = throttle::key(&body.username, &source.ip().to_string());

    if throttle::is_locked(&bucket) {
        tracing::warn!(source = %source.ip(), "sign-in throttled");
        return Err(PluginError::too_many_requests(
            "Too many attempts. Try again later.",
        ));
    }

    // A missing account still counts as a failure, so absent usernames cannot be
    // probed at a higher rate than real ones.
    let Some(account) = user::Entity::find()
        .filter(user::Column::Username.eq(normalize_username(&body.username)))
        .one(&db)
        .await?
    else {
        throttle::record_failure(&bucket);
        return Err(invalid_credentials());
    };

    let matches = verify_password(&body.password, &account.password_hash).map_err(|error| {
        tracing::error!(%error, "password verification failed");
        PluginError::internal()
    })?;

    if !matches {
        throttle::record_failure(&bucket);
        return Err(invalid_credentials());
    }

    throttle::clear(&bucket);
    let new_password = replacement_password(&account, &body)?;
    if let Some(nonce) = &account.otp_nonce {
        otp::verify_second_step(
            &db,
            &config,
            &account,
            nonce,
            body.otp_code.as_deref(),
            body.recovery_code.as_deref(),
        )
        .await?;
    }
    // Only after the second step, so a temporary password alone changes nothing.
    if let Some(new_password) = new_password {
        apply_new_password(&db, account.clone(), new_password).await?;
    }
    issue_tokens(&db, &config, &account).await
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
    validate_password(new_password).map_err(PluginError::bad_request)?;
    if new_password == body.password {
        return Err(PluginError::bad_request(
            "The new password must differ from the temporary one",
        ));
    }
    Ok(Some(new_password))
}

/// Exchange a refresh token for a new pair, invalidating the presented one
#[vespera::route(post, path = "/refresh", tags = ["auth"])]
pub async fn refresh(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Json(body): Json<RefreshRequest>,
) -> Result<Json<TokenResponse>, PluginError> {
    let presented = token::hash_refresh_token(&body.refresh_token);

    let stored = session::Entity::find()
        .filter(session::Column::RefreshTokenHash.eq(presented))
        .one(&db)
        .await?
        .ok_or_else(invalid_token)?;

    let now = chrono::Utc::now();
    if stored.revoked_at.is_some() || stored.expires_at < now {
        return Err(invalid_token());
    }

    // Revoked before the replacement is minted, so replaying the presented token
    // can never yield a second valid pair.
    let user_id = stored.user_id;
    let mut spent: session::ActiveModel = stored.into();
    spent.revoked_at = Set(Some(now.into()));
    spent.update(&db).await?;

    let account = user::Entity::find_by_id(user_id)
        .one(&db)
        .await?
        .ok_or_else(invalid_token)?;

    issue_tokens(&db, &config, &account).await
}

/// Revoke the presented refresh token
#[vespera::route(post, path = "/logout", tags = ["auth"])]
pub async fn logout(
    Extension(db): Extension<DatabaseConnection>,
    Json(body): Json<RefreshRequest>,
) -> Result<Json<LogoutResponse>, PluginError> {
    let presented = token::hash_refresh_token(&body.refresh_token);

    if let Some(stored) = session::Entity::find()
        .filter(session::Column::RefreshTokenHash.eq(presented))
        .one(&db)
        .await?
    {
        if stored.revoked_at.is_none() {
            let mut spent: session::ActiveModel = stored.into();
            spent.revoked_at = Set(Some(chrono::Utc::now().into()));
            spent.update(&db).await?;
        }
    }

    // Always reports success: whether the token existed is not the caller's business.
    Ok(Json(LogoutResponse { success: true }))
}

/// Describe the caller identified by the access token
#[vespera::route(get, path = "/me", tags = ["auth"])]
pub async fn me(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<UserResponse>, PluginError> {
    // Read rather than echoed from the token, which outlives a role change.
    Ok(Json(profile(current_account(&db, &current).await?)))
}

/// Save the caller's own preferences
#[vespera::route(patch, path = "/me", tags = ["auth"])]
pub async fn update_me(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Json(body): Json<UpdateProfileRequest>,
) -> Result<Json<UserResponse>, PluginError> {
    if !INTERFACE_LOCALES.contains(&body.locale.as_str()) {
        return Err(PluginError::bad_request(format!(
            "Locale must be one of: {}",
            INTERFACE_LOCALES.join(", ")
        )));
    }

    let mut changed: user::ActiveModel = current_account(&db, &current).await?.into();
    changed.locale = Set(Some(body.locale));
    changed.updated_at = Set(chrono::Utc::now().into());
    Ok(Json(profile(changed.update(&db).await?)))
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

fn profile(account: user::Model) -> UserResponse {
    UserResponse {
        username: account.username,
        role: account.role,
        name: account.name,
        locale: account.locale,
        otp_enabled_at: account.otp_enabled_at.map(|at| at.to_rfc3339()),
    }
}

/// List every account. Administrators only.
#[vespera::route(get, path = "/users", tags = ["auth"])]
pub async fn list_users(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListUsersResponse>, PluginError> {
    // Authentication alone would let any signed-in account read the roster.
    current.require_role("admin")?;

    let accounts = user::Entity::find().all(&db).await?;

    Ok(Json(ListUsersResponse {
        total: accounts.len() as u64,
        users: accounts.into_iter().map(summarize).collect(),
    }))
}

fn summarize(account: user::Model) -> UserSummary {
    UserSummary {
        id: account.id,
        username: account.username,
        role: account.role,
        otp_enabled: account.otp_nonce.is_some(),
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
    db: &DatabaseConnection,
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
        ));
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

/// Create an account. Administrators only.
#[vespera::route(post, path = "/users", tags = ["auth"])]
pub async fn create_user(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Json(body): Json<CreateUserRequest>,
) -> Result<Json<UserSummary>, PluginError> {
    current.require_role("admin")?;

    let username = normalize_username(&body.username);
    if username.is_empty() {
        return Err(PluginError::bad_request("Username must not be empty"));
    }
    validate_password(&body.password).map_err(PluginError::bad_request)?;
    let role = validate_role(&body.role)?;

    let password_hash = hash_password(&body.password).map_err(|error| {
        tracing::error!(%error, "could not hash password");
        PluginError::internal()
    })?;

    let now = chrono::Utc::now();
    let created = user::ActiveModel {
        username: Set(username),
        password_hash: Set(password_hash),
        role: Set(role),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
        ..Default::default()
    }
    .insert(&db)
    .await;

    // The unique index decides, not a prior lookup: two concurrent creates would
    // both pass a check-then-insert and one would surface as a 500.
    match created {
        Ok(account) => Ok(Json(summarize(account))),
        Err(error) => Err(match error.sql_err() {
            Some(sea_orm::SqlErr::UniqueConstraintViolation(_)) => {
                PluginError::conflict("That username is taken")
            }
            _ => PluginError::from(error),
        }),
    }
}

/// Change an account's role. Administrators only.
#[vespera::route(patch, path = "/users/{id}", tags = ["auth"])]
pub async fn update_user_role(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i32>,
    Json(body): Json<UpdateRoleRequest>,
) -> Result<Json<UserSummary>, PluginError> {
    current.require_role("admin")?;

    let role = validate_role(&body.role)?;
    let account = find_account(&db, id).await?;

    if role != "admin" {
        guard_last_administrator(&db, &account).await?;
    }

    let mut changed: user::ActiveModel = account.into();
    changed.role = Set(role);
    changed.updated_at = Set(chrono::Utc::now().into());

    Ok(Json(summarize(changed.update(&db).await?)))
}

/// Delete an account and every session it holds. Administrators only.
#[vespera::route(delete, path = "/users/{id}", tags = ["auth"])]
pub async fn delete_user(
    Extension(db): Extension<DatabaseConnection>,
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
    guard_last_administrator(&db, &account).await?;

    revoke_sessions(&db, account.id).await?;
    otp::delete_recovery_codes(&db, account.id).await?;
    user::Entity::delete_by_id(account.id).exec(&db).await?;

    Ok(Json(DeleteUserResponse { success: true }))
}

/// Check the caller's own password again before a sensitive change.
fn confirm_password(account: &user::Model, password: &str) -> Result<(), PluginError> {
    // Without a limit, a stolen access token could be used to guess the password.
    let bucket = throttle::key(&account.username, "password-check");
    if throttle::is_locked(&bucket) {
        return Err(PluginError::too_many_requests(
            "Too many attempts. Try again later.",
        ));
    }

    let matches = verify_password(password, &account.password_hash).map_err(|error| {
        tracing::error!(%error, "password verification failed");
        PluginError::internal()
    })?;
    if !matches {
        throttle::record_failure(&bucket);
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
    Json(body): Json<ChangePasswordRequest>,
) -> Result<Json<TokenResponse>, PluginError> {
    validate_password(&body.new_password).map_err(PluginError::bad_request)?;

    let account = current_account(&db, &current).await?;

    // Proving the current password is what stops a stolen access token from
    // becoming a permanent takeover.
    confirm_password(&account, &body.current_password)?;

    apply_new_password(&db, account.clone(), &body.new_password).await?;
    // Every session is gone now, so give this device a new one.
    issue_tokens(&db, &config, &account).await
}

/// Reset another account's password. Administrators only.
#[vespera::route(post, path = "/users/{id}/password", tags = ["auth"])]
pub async fn reset_password(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i32>,
    Json(body): Json<ResetPasswordRequest>,
) -> Result<Json<DeleteUserResponse>, PluginError> {
    current.require_role("admin")?;
    validate_password(&body.new_password).map_err(PluginError::bad_request)?;

    let account = find_account(&db, id).await?;
    apply_new_password(&db, account, &body.new_password).await?;

    Ok(Json(DeleteUserResponse { success: true }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OtpReset {
    username: String,
    by: String,
}

impl Event for OtpReset {
    const NAME: &'static str = "auth.otp.reset";
    const AUDIT: bool = true;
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
        .emit(&OtpReset {
            username: account.username.clone(),
            by: current.sub,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(summarize(account)))
}

async fn apply_new_password(
    db: &DatabaseConnection,
    account: user::Model,
    new_password: &str,
) -> Result<(), PluginError> {
    let password_hash = hash_password(new_password).map_err(|error| {
        tracing::error!(%error, "could not hash password");
        PluginError::internal()
    })?;

    let user_id = account.id;
    let mut changed: user::ActiveModel = account.into();
    changed.password_hash = Set(password_hash);
    changed.password_expires_at = Set(None);
    changed.updated_at = Set(chrono::Utc::now().into());
    changed.update(db).await?;

    revoke_sessions(db, user_id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;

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
}
