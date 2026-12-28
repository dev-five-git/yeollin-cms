//! First-run setup, reachable only while no administrator exists.

use std::net::IpAddr;
use std::sync::Arc;

use axum::{http::HeaderMap, Extension, Json};
use sea_orm::{ActiveModelTrait, DatabaseConnection, Set};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{yeollin_auth::{cookies, hash_password}, AuthConfig, ClientIp, EventBus, PluginError};

use super::{hand_over, issue_tokens, TokenResponse};
use crate::models::user;
use crate::{audit, setup, throttle::{self, Limit}, validate_password, visits};

const MIN_USERNAME_LEN: usize = 4;
const MAX_USERNAME_LEN: usize = 32;
const MAX_NAME_CHARS: usize = 50;
const MAX_EMAIL_LEN: usize = 254;

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatusResponse {
    /// Whether the site still waits for its first administrator.
    pub required: bool,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct VerifySetupKeyRequest {
    pub setup_key: String,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct VerifySetupKeyResponse {
    pub accepted: bool,
    /// Attempts left before this address has to wait.
    pub remaining_attempts: u32,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CompleteSetupRequest {
    pub setup_key: String,
    pub username: String,
    pub name: String,
    pub email: String,
    pub password: String,
}

fn closed() -> PluginError {
    PluginError::not_found("Setup is already complete").with_code("SETUP_CLOSED")
}

/// Count a wrong key against the address, and refuse once it ran out.
fn throttle_key(source: IpAddr) -> Result<String, PluginError> {
    let bucket = throttle::key("setup-key", &source.to_string());
    if throttle::is_locked(&bucket, Limit::SETUP) {
        tracing::warn!(%source, "setup key attempts throttled");
        return Err(PluginError::too_many_requests(
            "Too many attempts. Try again later.",
        ));
    }
    Ok(bucket)
}

#[vespera::route(get, path = "/", tags = ["auth"])]
pub async fn setup_status() -> Json<SetupStatusResponse> {
    Json(SetupStatusResponse {
        required: setup::is_open(),
    })
}

/// Check the key before asking for anything else
#[vespera::route(post, path = "/verify", tags = ["auth"])]
pub async fn verify_setup_key(
    Extension(ClientIp(source)): Extension<ClientIp>,
    Json(body): Json<VerifySetupKeyRequest>,
) -> Result<Json<VerifySetupKeyResponse>, PluginError> {
    if !setup::is_open() {
        return Err(closed());
    }
    let bucket = throttle_key(source)?;

    let accepted = setup::accepts(&body.setup_key);
    if !accepted {
        throttle::record_failure(&bucket, Limit::SETUP);
    }
    Ok(Json(VerifySetupKeyResponse {
        accepted,
        remaining_attempts: throttle::remaining(&bucket, Limit::SETUP),
    }))
}

/// Create the first administrator and sign them in
#[vespera::route(post, path = "/", tags = ["auth"])]
pub async fn complete_setup(
    Extension(db): Extension<DatabaseConnection>,
    Extension(config): Extension<Arc<AuthConfig>>,
    Extension(events): Extension<EventBus>,
    Extension(ClientIp(source)): Extension<ClientIp>,
    headers: HeaderMap,
    Json(body): Json<CompleteSetupRequest>,
) -> Result<(HeaderMap, Json<TokenResponse>), PluginError> {
    if !setup::is_open() {
        return Err(closed());
    }
    let bucket = throttle_key(source)?;

    // The key comes first, so a caller without it learns nothing else.
    let Some(claim) = setup::claim(&body.setup_key) else {
        throttle::record_failure(&bucket, Limit::SETUP);
        return Err(PluginError::unauthorized("Setup key does not match")
            .with_code("INVALID_SETUP_KEY"));
    };

    validate_username(&body.username).map_err(PluginError::bad_request)?;
    validate_password(&body.password, &body.username, Some(&body.email))
        .map_err(PluginError::bad_request)?;
    let name = validate_name(&body.name).map_err(PluginError::bad_request)?;
    let email = validate_email(&body.email).map_err(PluginError::bad_request)?;

    let password_hash = hash_password(&body.password).map_err(|error| {
        tracing::error!(%error, "password hashing failed");
        PluginError::internal()
    })?;
    let now = chrono::Utc::now();
    let account = user::ActiveModel {
        username: Set(body.username.clone()),
        password_hash: Set(password_hash),
        role: Set("admin".to_string()),
        name: Set(Some(name)),
        email: Set(Some(email)),
        last_sign_in_at: Set(Some(now.into())),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
        ..Default::default()
    }
    .insert(&db)
    .await?;
    // From here on the site has an owner, whatever happens to the response.
    claim.finish();
    throttle::clear(&bucket);
    tracing::info!(username = %account.username, "Created the first administrator");

    let tokens = issue_tokens(&db, &config, &account, None).await?;
    let visit = audit::Visit {
        username: Some(account.username),
        browser: visits::browser(&headers),
    };
    visits::record(&events, &audit::SignedIn(visit)).await;
    Ok(hand_over(&headers, cookies::are_asked_for(&headers), tokens))
}

pub(super) fn validate_username(username: &str) -> Result<(), String> {
    let valid = (MIN_USERNAME_LEN..=MAX_USERNAME_LEN).contains(&username.len())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    if valid {
        Ok(())
    } else {
        Err(format!(
            "Username must be {MIN_USERNAME_LEN}-{MAX_USERNAME_LEN} lowercase letters or digits"
        ))
    }
}

pub(super) fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if (1..=MAX_NAME_CHARS).contains(&name.chars().count()) {
        Ok(name.to_string())
    } else {
        Err(format!("Name must be 1-{MAX_NAME_CHARS} characters"))
    }
}

/// Catches typing mistakes only; whether mail arrives is for mail to prove.
fn validate_email(email: &str) -> Result<String, String> {
    let email = email.trim();
    let valid = email.len() <= MAX_EMAIL_LEN
        && !email.chars().any(char::is_whitespace)
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.contains('@')
                && domain
                    .split_once('.')
                    .is_some_and(|(name, rest)| !name.is_empty() && !rest.is_empty())
        });
    if valid {
        Ok(email.to_string())
    } else {
        Err("Email address is not valid".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_short_lowercase_ascii() {
        for valid in ["admin", "abcd", "user2026"] {
            assert!(validate_username(valid).is_ok(), "{valid}");
        }
        for invalid in ["abc", "Admin", "관리자님", "with space", "dash-ed", ""] {
            assert!(validate_username(invalid).is_err(), "{invalid}");
        }
        assert!(validate_username(&"a".repeat(MAX_USERNAME_LEN + 1)).is_err());
    }

    #[test]
    fn email_mistakes_are_caught() {
        assert_eq!(validate_email(" a@b.kr ").as_deref(), Ok("a@b.kr"));
        for invalid in ["", "a", "@b.kr", "a@b", "a@.kr", "a@b.", "a b@c.kr", "a@b@c.kr"] {
            assert!(validate_email(invalid).is_err(), "{invalid}");
        }
    }
}
