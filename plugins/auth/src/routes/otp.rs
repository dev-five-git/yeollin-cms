//! Two-step verification with an authenticator app.

use std::sync::Arc;

use axum::{Extension, Json};
use sea_orm::{
    sea_query::Expr, ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, QueryFilter, Set, TransactionTrait,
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

    tracing::warn!(username = %account.username, "second step refused");
    if remaining == 0 {
        return Err(locked());
    }
    Err(PluginError::unauthorized("The code is wrong or has expired")
        .with_code("OTP_INVALID")
        .with_remaining_attempts(remaining))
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
    let Some(code) = otp::normalize_recovery_code(code) else {
        return Ok(false);
    };
    let stored = recovery_code::Entity::find()
        .filter(recovery_code::Column::UserId.eq(user_id))
        .all(db)
        .await?;

    let matched = blocking(move || {
        for row in stored {
            if verify_password(&code, &row.code_hash)? {
                return Ok(Some(row.id));
            }
        }
        Ok(None)
    })
    .await?;
    let Some(id) = matched else {
        return Ok(false);
    };

    // The delete decides, so two requests cannot both use the code.
    let spent = recovery_code::Entity::delete_by_id(id).exec(db).await?;
    Ok(spent.rows_affected == 1)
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

/// Connect the first app of someone who may not sign in without one.
///
/// Until it is confirmed there is no session, so the server refuses everything
/// else on its own.
///
/// An `enrollment` without a code asks for the same secret again. A phone may load
/// the page anew while its owner puts the secret in the app. Only the browser that
/// got the enrollment has it, so someone else who knows the password gets another
/// secret instead of a copy of this one.
pub(super) async fn connect_first_app(
    db: &DatabaseConnection,
    config: &AuthConfig,
    account: &user::Model,
    enrollment: Option<&str>,
    code: Option<&str>,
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
    connect(db, config, account.clone(), enrollment, code)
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

    let recovery_codes = connect(&db, &config, account, &body.enrollment, &body.code)
        .await?
        .ok_or_else(|| {
            PluginError::bad_request("The code is wrong or has expired").with_code("OTP_INVALID")
        })?;
    Ok(Json(EnableOtpResponse { recovery_codes }))
}

/// Connect the app that shows this code. Returns new recovery codes, or `None` if
/// the code is wrong.
async fn connect(
    db: &DatabaseConnection,
    config: &AuthConfig,
    account: user::Model,
    enrollment: &str,
    code: &str,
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
    let transaction = db.begin().await?;
    let mut changed: user::ActiveModel = account.into();
    changed.otp_nonce = Set(Some(enrollment.to_string()));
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
    Ok(Json(profile(account, &settings)))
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
