//! Two-step verification with an authenticator app.

use std::sync::Arc;

use axum::{Extension, Json};
use sea_orm::{
    sea_query::Expr, ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, PaginatorTrait, QueryFilter, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_auth::{hash_password, verify_password},
    AuthConfig, CurrentUser, EventBus, PluginError,
};

use super::{confirm_password, current_account, profile, UserResponse};
use crate::models::{recovery_code, user};
use crate::{audit, otp, security::SecuritySettings, throttle};

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct StartOtpRequest {
    /// Required to replace an app that is already connected.
    pub current_password: Option<String>,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct StartOtpResponse {
    /// Send this back with the first code to finish.
    pub enrollment: String,
    /// Base32 secret to put in the app.
    pub secret: String,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct EnableOtpRequest {
    pub enrollment: String,
    pub code: String,
    /// Required to replace an app that is already connected.
    pub current_password: Option<String>,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct EnableOtpResponse {
    /// Shown once. Each one signs in a single time without the app.
    pub recovery_codes: Vec<String>,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DisableOtpRequest {
    pub current_password: String,
}

/// Whether the app shows codes that this server cannot check, as it has another signing key
/// than when the app was connected. Nobody can tell for apps from before that was written down.
pub(super) fn is_cut_off(config: &AuthConfig, account: &user::Model) -> bool {
    match (&account.otp_nonce, &account.otp_key) {
        (Some(nonce), Some(key)) => *key != otp::key_mark(&config.jwt_secret, account.id, nonce),
        _ => false,
    }
}

/// Ask for a recovery code, as every code of the app would be wrong. Trying one does not count.
fn cut_off() -> PluginError {
    PluginError::unauthorized("The app is disconnected. Enter a recovery code")
        .with_code("OTP_DISCONNECTED")
}

/// Let in someone whose app no longer works, with a recovery code.
///
/// If everyone needs an app, the same request has to connect one again. The code is only used
/// up then: a phone may load the page anew while its owner is in the app, and each time would
/// cost another code.
pub(super) async fn verify_recovery(
    db: &DatabaseConnection,
    account: &user::Model,
    limit: throttle::Limit,
    recovery_code: Option<&str>,
    has_to_connect: bool,
) -> Result<Option<i32>, PluginError> {
    let code = recovery_code.ok_or_else(cut_off)?;
    let bucket = throttle::key(&account.username, "otp");
    let locked = || super::locked(limit).with_code("OTP_LOCKED");
    let remaining = throttle::take(&bucket, limit).ok_or_else(locked)?;
    let found = find_recovery_code(db, account.id, code).await?;
    let accepted = match found {
        Some(id) if !has_to_connect => delete_recovery_code(db, id).await?,
        found => found.is_some(),
    };
    if accepted {
        throttle::clear(&bucket);
        return Ok(found);
    }
    refuse(account, limit, remaining)
}

fn refuse<T>(
    account: &user::Model,
    limit: throttle::Limit,
    remaining: u32,
) -> Result<T, PluginError> {
    tracing::warn!(username = %account.username, "second step refused");
    if remaining == 0 {
        return Err(super::locked(limit).with_code("OTP_LOCKED"));
    }
    Err(PluginError::unauthorized("The code is wrong or has expired")
        .with_code("OTP_INVALID")
        .with_remaining_attempts(remaining))
}

/// Ask for the second factor of an account whose password was right.
pub(super) async fn verify_second_step(
    db: &DatabaseConnection,
    config: &AuthConfig,
    account: &user::Model,
    nonce: &str,
    limit: throttle::Limit,
    otp_code: Option<&str>,
    recovery_code: Option<&str>,
) -> Result<(), PluginError> {
    let locked = || super::locked(limit).with_code("OTP_LOCKED");
    // Per account and not per address: whoever gets here knows the password, and
    // changing addresses must not buy more guesses at six digits.
    let bucket = throttle::key(&account.username, "otp");

    if otp_code.is_none() && recovery_code.is_none() {
        if throttle::is_locked(&bucket, limit) {
            return Err(locked());
        }
        return Err(PluginError::unauthorized("Enter the code from your app")
            .with_code("OTP_REQUIRED"));
    }

    let remaining = throttle::take(&bucket, limit).ok_or_else(locked)?;
    let accepted = match (otp_code, recovery_code) {
        (Some(code), _) => spend_code(db, config, account, nonce, code).await?,
        (None, Some(code)) => spend_recovery_code(db, account.id, code).await?,
        (None, None) => false,
    };
    if accepted {
        throttle::clear(&bucket);
        return Ok(());
    }

    refuse(account, limit, remaining)
}

async fn spend_code(
    db: &DatabaseConnection,
    config: &AuthConfig,
    account: &user::Model,
    nonce: &str,
    code: &str,
) -> Result<bool, PluginError> {
    let secret = otp::secret(&config.jwt_secret, account.id, nonce);
    let Some(step) = otp::matching_step(&secret, code, chrono::Utc::now().timestamp()) else {
        return Ok(false);
    };

    // Checked and recorded in one statement, so two requests cannot both use it.
    let spent = user::Entity::update_many()
        .col_expr(user::Column::OtpLastStep, Expr::value(step))
        // Apps from before this was written down get it as soon as they work once.
        .col_expr(
            user::Column::OtpKey,
            Expr::value(otp::key_mark(&config.jwt_secret, account.id, nonce)),
        )
        .filter(user::Column::Id.eq(account.id))
        .filter(user::Column::OtpNonce.eq(nonce))
        .filter(user::Column::OtpLastStep.lt(step))
        .exec(db)
        .await?;
    Ok(spent.rows_affected == 1)
}

async fn spend_recovery_code(
    db: &DatabaseConnection,
    user_id: i32,
    code: &str,
) -> Result<bool, PluginError> {
    match find_recovery_code(db, user_id, code).await? {
        Some(id) => delete_recovery_code(db, id).await,
        None => Ok(false),
    }
}

async fn find_recovery_code(
    db: &DatabaseConnection,
    user_id: i32,
    code: &str,
) -> Result<Option<i32>, PluginError> {
    let Some(code) = otp::normalize_recovery_code(code) else {
        return Ok(None);
    };
    let stored = recovery_code::Entity::find()
        .filter(recovery_code::Column::UserId.eq(user_id))
        .all(db)
        .await?;

    blocking(move || {
        for row in stored {
            if verify_password(&code, &row.code_hash)? {
                return Ok(Some(row.id));
            }
        }
        Ok(None)
    })
    .await
}

/// The delete decides, so two requests cannot both use the code.
async fn delete_recovery_code(db: &impl ConnectionTrait, id: i32) -> Result<bool, PluginError> {
    let spent = recovery_code::Entity::delete_by_id(id).exec(db).await?;
    Ok(spent.rows_affected == 1)
}

pub(super) async fn count_recovery_codes(
    db: &DatabaseConnection,
    user_id: i32,
) -> Result<u64, PluginError> {
    let own = recovery_code::Column::UserId.eq(user_id);
    Ok(recovery_code::Entity::find().filter(own).count(db).await?)
}

/// Run a batch of password hashes off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, yeollin_plugin::yeollin_auth::AuthError> + Send + 'static,
) -> Result<T, PluginError> {
    let failed = |error: &dyn std::fmt::Display| {
        tracing::error!(%error, "recovery code hashing failed");
        PluginError::internal()
    };
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| failed(&error))?
        .map_err(|error| failed(&error))
}

/// Replacing a connected app needs the password, so a stolen access token cannot
/// move the second factor to someone else's phone.
async fn confirm_replacement(
    db: &DatabaseConnection,
    account: &user::Model,
    current_password: Option<&str>,
) -> Result<(), PluginError> {
    if account.otp_nonce.is_none() {
        return Ok(());
    }
    let password = current_password.ok_or_else(|| {
        PluginError::conflict("Two-step verification is already on").with_code("OTP_ENABLED")
    })?;
    confirm_password(db, account, password).await
}

fn secret_for(
    config: &AuthConfig,
    account: &user::Model,
    enrollment: String,
) -> StartOtpResponse {
    let secret = otp::secret(&config.jwt_secret, account.id, &enrollment);
    StartOtpResponse {
        secret: otp::encode_secret(&secret),
        enrollment,
    }
}

/// Create a secret for an authenticator app. Nothing changes until it is confirmed.
#[vespera::route(post, path = "/start", tags = ["auth"])]
pub async fn start_otp(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(current): Extension<CurrentUser>,
    Json(body): Json<StartOtpRequest>,
) -> Result<Json<StartOtpResponse>, PluginError> {
    let account = current_account(&db, &current).await?;
    confirm_replacement(&db, &account, body.current_password.as_deref()).await?;
    Ok(Json(secret_for(&config, &account, otp::new_nonce())))
}

/// Connect the app of someone who may not sign in without one: the first, or one instead of
/// an app that no longer works. `recovery` is the code that lets them do the latter.
///
/// Until it is confirmed there is no session, so the server refuses everything
/// else on its own.
///
/// An `enrollment` without a code asks for the same secret again. A phone may load
/// the page anew while its owner puts the secret in the app. Only the browser that
/// got the enrollment has it, so someone else who knows the password gets another
/// secret instead of a copy of this one.
pub(super) async fn connect_app(
    db: &DatabaseConnection,
    config: &AuthConfig,
    account: &user::Model,
    enrollment: Option<&str>,
    code: Option<&str>,
    recovery: Option<i32>,
) -> Result<Vec<String>, PluginError> {
    let (Some(enrollment), Some(code)) = (enrollment, code) else {
        let enrollment = enrollment
            .filter(|enrollment| otp::is_nonce(enrollment))
            .map_or_else(otp::new_nonce, str::to_string);
        let StartOtpResponse { enrollment, secret } = secret_for(config, account, enrollment);
        return Err(PluginError::unauthorized("Set up two-step verification")
            .with_code("OTP_SETUP_REQUIRED")
            .with_enrollment(enrollment, secret));
    };
    connect(db, config, account.clone(), enrollment, code, recovery)
        .await?
        .ok_or_else(|| {
            PluginError::unauthorized("The code is wrong or has expired").with_code("OTP_INVALID")
        })
}

/// Turn two-step verification on with the first code from the app
#[vespera::route(post, path = "/", tags = ["auth"])]
pub async fn enable_otp(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(current): Extension<CurrentUser>,
    Json(body): Json<EnableOtpRequest>,
) -> Result<Json<EnableOtpResponse>, PluginError> {
    let account = current_account(&db, &current).await?;
    confirm_replacement(&db, &account, body.current_password.as_deref()).await?;

    let recovery_codes = connect(&db, &config, account, &body.enrollment, &body.code, None)
        .await?
        .ok_or_else(|| {
            PluginError::bad_request("The code is wrong or has expired").with_code("OTP_INVALID")
        })?;
    Ok(Json(EnableOtpResponse { recovery_codes }))
}

/// Connect the app that shows this code. Returns new recovery codes, or `None` if
/// the code is wrong. Uses up the recovery code that has led here, if one has.
async fn connect(
    db: &DatabaseConnection,
    config: &AuthConfig,
    account: user::Model,
    enrollment: &str,
    code: &str,
    recovery: Option<i32>,
) -> Result<Option<Vec<String>>, PluginError> {
    let now = chrono::Utc::now();
    let secret = otp::secret(&config.jwt_secret, account.id, enrollment);
    let Some(step) = otp::matching_step(&secret, code, now.timestamp()) else {
        return Ok(None);
    };

    let codes = otp::new_recovery_codes();
    let shown = codes
        .iter()
        .map(|code| otp::display_recovery_code(code))
        .collect();
    let hashes = blocking(move || {
        codes
            .iter()
            .map(|code| hash_password(code))
            .collect::<Result<Vec<_>, _>>()
    })
    .await?;

    let user_id = account.id;
    let username = account.username.clone();
    let key = otp::key_mark(&config.jwt_secret, user_id, enrollment);
    let transaction = db.begin().await?;
    if let Some(id) = recovery {
        if !delete_recovery_code(&transaction, id).await? {
            return Err(cut_off());
        }
    }
    let mut changed: user::ActiveModel = account.into();
    changed.otp_nonce = Set(Some(enrollment.to_string()));
    changed.otp_key = Set(Some(key));
    changed.otp_enabled_at = Set(Some(now.into()));
    // The code that confirmed the app must not sign anyone in as well.
    changed.otp_last_step = Set(Some(step));
    changed.updated_at = Set(now.into());
    changed.update(&transaction).await?;
    delete_recovery_codes(&transaction, user_id).await?;
    recovery_code::Entity::insert_many(hashes.into_iter().map(|code_hash| {
        recovery_code::ActiveModel {
            user_id: Set(user_id),
            code_hash: Set(code_hash),
            ..Default::default()
        }
    }))
    .exec(&transaction)
    .await?;
    transaction.commit().await?;

    tracing::info!(%username, "two-step verification turned on");
    Ok(Some(shown))
}

/// Turn two-step verification off, unless everyone needs it
#[vespera::route(post, path = "/disable", tags = ["auth"])]
pub async fn disable_otp(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(body): Json<DisableOtpRequest>,
) -> Result<Json<UserResponse>, PluginError> {
    let settings = SecuritySettings::load(&db).await?;
    if settings.require_otp {
        return Err(PluginError::conflict("Everyone needs two-step verification")
            .with_code("OTP_MANDATORY"));
    }
    let account = current_account(&db, &current).await?;
    confirm_password(&db, &account, &body.current_password).await?;

    let mut transaction = events.begin().await?;
    let account = remove(transaction.connection(), account).await?;
    transaction
        .emit(&audit::OtpDisabled {
            username: account.username.clone(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(profile(&db, &config, account, &settings).await?))
}

/// Disconnect the app of an account and drop its recovery codes. Call it inside a
/// transaction, so both happen or neither does.
pub(super) async fn remove(
    db: &impl ConnectionTrait,
    account: user::Model,
) -> Result<user::Model, PluginError> {
    delete_recovery_codes(db, account.id).await?;
    let mut changed: user::ActiveModel = account.into();
    disconnect(&mut changed);
    changed.updated_at = Set(chrono::Utc::now().into());
    Ok(changed.update(db).await?)
}

pub(crate) fn disconnect(account: &mut user::ActiveModel) {
    account.otp_nonce = Set(None);
    account.otp_key = Set(None);
    account.otp_enabled_at = Set(None);
    account.otp_last_step = Set(None);
}

pub(crate) async fn delete_recovery_codes(
    db: &impl ConnectionTrait,
    user_id: i32,
) -> Result<(), sea_orm::DbErr> {
    recovery_code::Entity::delete_many()
        .filter(recovery_code::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(())
}
