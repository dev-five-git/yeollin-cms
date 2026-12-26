//! The error type plugin routes return.
//!
//! Defined once here rather than per plugin. Two plugins that each declared
//! their own `ErrorResponse` used to produce two OpenAPI components with the
//! same name, which vespera now rejects at build time — and before it rejected
//! them, one silently overwrote the other.

use std::collections::BTreeMap;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use vespera::Schema;

/// An edit of one part of what is being saved, which the caller had not seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct EditConflict {
    /// `content`, `slug`, or `media` of content. Other plugins name their own.
    pub part: String,
    pub edit: yeollin_core::ContentEdit,
}

impl From<yeollin_core::ContentConflict> for EditConflict {
    fn from(conflict: yeollin_core::ContentConflict) -> Self {
        let part = match conflict.part {
            yeollin_core::ContentPart::Content => "content",
            yeollin_core::ContentPart::Slug => "slug",
            yeollin_core::ContentPart::Media => "media",
        };
        Self {
            part: part.to_string(),
            edit: conflict.edit,
        }
    }
}

/// Body of a failed plugin request.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ErrorBody {
    pub error: String,
    pub code: String,
    /// Attempts left before the caller has to wait, when attempts are limited.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_attempts: Option<u32>,
    /// Failures before a lock, once the caller is locked out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_attempts: Option<u32>,
    /// How long a lock lasts, once the caller is locked out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock_minutes: Option<u32>,
    /// Address that the server sees the caller at, with the code
    /// `ADDRESS_NOT_ALLOWED`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// What to send back with the first code from the app, with the code
    /// `OTP_SETUP_REQUIRED`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enrollment: Option<String>,
    /// Base32 secret to put in the app, with the code `OTP_SETUP_REQUIRED`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    /// Slug that the content has now, with the code `MOVED`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<String>,
    /// What has it already: the title of the content that a slug still leads to, with
    /// the code `OLD_SLUG`, or the old address of a redirect, with `SOURCE_TAKEN`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_by: Option<String>,
    /// JSON names of the texts that are still empty, with the code `INCOMPLETE`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<Vec<String>>,
    /// Fields with the reason why they cannot stay as they are, such as `tooShort`, with
    /// the code `INVALID_FIELDS`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problems: Option<BTreeMap<String, String>>,
    /// Edits that the caller had not seen, with the code `EDIT_CONFLICT`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflicts: Option<Vec<EditConflict>>,
    /// With the code `DELETED`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_by: Option<String>,
    /// With the code `DELETED`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
    /// With the code `DELETED`, if it can come back from the trash.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restorable: Option<bool>,
    /// What the same request has made before, with the code `ALREADY_MADE`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_id: Option<String>,
}

/// A failure from a plugin route handler.
#[derive(Debug)]
pub struct PluginError {
    status: StatusCode,
    code: &'static str,
    message: String,
    /// Boxed, because every handler returns room for it.
    details: Box<ErrorDetails>,
}

/// What a caller can act on beyond the code.
#[derive(Debug, Default)]
struct ErrorDetails {
    remaining_attempts: Option<u32>,
    max_attempts: Option<u32>,
    lock_minutes: Option<u32>,
    address: Option<String>,
    enrollment: Option<String>,
    secret: Option<String>,
    moved_to: Option<String>,
    used_by: Option<String>,
    missing: Option<Vec<String>>,
    problems: Option<BTreeMap<String, String>>,
    conflicts: Option<Vec<EditConflict>>,
    deleted_by: Option<String>,
    deleted_at: Option<String>,
    restorable: Option<bool>,
    made_id: Option<String>,
}

impl PluginError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            details: Box::default(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "BAD_REQUEST", message)
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "UNAUTHORIZED", message)
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "FORBIDDEN", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "NOT_FOUND", message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, "CONFLICT", message)
    }

    /// The content is still there, but under another slug.
    pub fn moved(slug: impl Into<String>) -> Self {
        let mut error = Self::new(StatusCode::GONE, "MOVED", "This content has a new slug");
        error.details.moved_to = Some(slug.into());
        error
    }

    /// Someone else changed the same parts since the caller read them.
    pub fn edit_conflict(conflicts: Vec<EditConflict>) -> Self {
        let mut error = Self::conflict("Someone else changed this content in the meantime")
            .with_code("EDIT_CONFLICT");
        error.details.conflicts = Some(conflicts);
        error
    }

    /// Someone deleted it, at this time.
    pub fn deleted(by: String, at: String) -> Self {
        let mut error = Self::new(StatusCode::GONE, "DELETED", "This content was deleted");
        error.details.deleted_by = Some(by);
        error.details.deleted_at = Some(at);
        error
    }

    /// Everything that is wrong with what someone entered, by field.
    pub fn invalid_fields<'a>(problems: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let own = |(field, problem): (&str, &str)| (field.to_string(), problem.to_string());
        let mut error = Self::bad_request("Some fields cannot stay as they are")
            .with_code("INVALID_FIELDS");
        error.details.problems = Some(problems.into_iter().map(own).collect());
        error
    }

    pub fn payload_too_large(message: impl Into<String>) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE", message)
    }

    pub fn unsupported_media_type(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "UNSUPPORTED_MEDIA_TYPE",
            message,
        )
    }

    pub fn too_many_requests(message: impl Into<String>) -> Self {
        Self::new(StatusCode::TOO_MANY_REQUESTS, "TOO_MANY_ATTEMPTS", message)
    }

    /// Something is on its way that others have to wait for.
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "UNAVAILABLE", message)
    }

    /// A failure the caller can do nothing about.
    ///
    /// Takes no message on purpose: internal failures are logged server-side and
    /// reported generically, so that database and filesystem detail cannot reach
    /// a client.
    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "Internal server error",
        )
    }

    /// Override the machine-readable code while keeping the status.
    ///
    /// Lets a plugin distinguish causes that share a status, such as an
    /// unauthorized response caused by bad credentials versus a spent token.
    #[must_use]
    pub fn with_code(mut self, code: &'static str) -> Self {
        self.code = code;
        self
    }

    /// Tell the caller how many attempts are left.
    #[must_use]
    pub fn with_remaining_attempts(mut self, remaining: u32) -> Self {
        self.details.remaining_attempts = Some(remaining);
        self
    }

    /// Tell a caller who is locked out after how many failures, and for how long.
    #[must_use]
    pub fn with_lock(mut self, failures: u32, minutes: u32) -> Self {
        self.details.max_attempts = Some(failures);
        self.details.lock_minutes = Some(minutes);
        self
    }

    /// Give a caller who has to connect an authenticator app what they need for it.
    #[must_use]
    pub fn with_enrollment(mut self, enrollment: String, secret: String) -> Self {
        self.details.enrollment = Some(enrollment);
        self.details.secret = Some(secret);
        self
    }

    /// Tell a caller which address was refused.
    #[must_use]
    pub fn with_address(mut self, address: std::net::IpAddr) -> Self {
        self.details.address = Some(address.to_string());
        self
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// Tells what has the name or address that the caller wanted.
    #[must_use]
    pub fn with_used_by(mut self, name: impl Into<String>) -> Self {
        self.details.used_by = Some(name.into());
        self
    }

    pub fn code(&self) -> &str {
        self.code
    }
}

impl IntoResponse for PluginError {
    fn into_response(self) -> Response {
        (
            self.status,
            axum::Json(ErrorBody {
                error: self.message,
                code: self.code.to_string(),
                remaining_attempts: self.details.remaining_attempts,
                max_attempts: self.details.max_attempts,
                lock_minutes: self.details.lock_minutes,
                address: self.details.address,
                enrollment: self.details.enrollment,
                secret: self.details.secret,
                moved_to: self.details.moved_to,
                used_by: self.details.used_by,
                missing: self.details.missing,
                problems: self.details.problems,
                conflicts: self.details.conflicts,
                deleted_by: self.details.deleted_by,
                deleted_at: self.details.deleted_at,
                restorable: self.details.restorable,
                made_id: self.details.made_id,
            }),
        )
            .into_response()
    }
}

/// Database failures are logged with their cause and reported generically.
///
/// The previous per-plugin handlers put `DbErr::to_string()` straight into the
/// response body, which leaked schema and query detail to callers.
impl From<sea_orm::DbErr> for PluginError {
    fn from(error: sea_orm::DbErr) -> Self {
        tracing::error!(%error, "plugin database error");
        Self::internal()
    }
}

impl From<yeollin_core::SettingsError> for PluginError {
    fn from(error: yeollin_core::SettingsError) -> Self {
        match error {
            yeollin_core::SettingsError::UnknownPlugin(plugin) => {
                Self::not_found(format!("No settings are registered for `{plugin}`"))
            }
            yeollin_core::SettingsError::TypeMismatch(plugin) => {
                tracing::error!(%plugin, "settings type mismatch");
                Self::internal()
            }
            yeollin_core::SettingsError::Invalid(message) => Self::bad_request(message),
            yeollin_core::SettingsError::Serialize(error) => {
                tracing::error!(%error, "could not serialize plugin settings");
                Self::internal()
            }
            yeollin_core::SettingsError::Database(error) => Self::from(error),
        }
    }
}

impl From<yeollin_core::EventError> for PluginError {
    fn from(error: yeollin_core::EventError) -> Self {
        match error {
            yeollin_core::EventError::Database(error) => Self::from(error),
            yeollin_core::EventError::AlreadyMade(id) => {
                let mut error = Self::conflict("This request has already made it")
                    .with_code("ALREADY_MADE");
                error.details.made_id = Some(id);
                error
            }
            error => {
                tracing::error!(%error, "plugin event transaction failed");
                Self::internal()
            }
        }
    }
}

impl From<yeollin_core::ContentError> for PluginError {
    fn from(error: yeollin_core::ContentError) -> Self {
        match error {
            yeollin_core::ContentError::Invalid(message) => Self::bad_request(message),
            yeollin_core::ContentError::NotFound => Self::not_found("Content entry not found"),
            yeollin_core::ContentError::Deleted { by, at, restorable } => {
                let mut error = Self::deleted(by, at);
                error.details.restorable = restorable.then_some(true);
                error
            }
            yeollin_core::ContentError::Conflict(conflicts) => {
                Self::edit_conflict(conflicts.into_iter().map(EditConflict::from).collect())
            }
            yeollin_core::ContentError::DuplicateSlug(slug) => {
                Self::conflict(format!("Slug `{slug}` is already in use"))
                    .with_code("DUPLICATE_SLUG")
            }
            yeollin_core::ContentError::OldSlug { slug, title } => {
                let mut error =
                    Self::conflict(format!("Slug `{slug}` still leads to `{title}`"))
                        .with_code("OLD_SLUG");
                error.details.used_by = Some(title);
                error
            }
            yeollin_core::ContentError::Moved(slug) => Self::moved(slug),
            yeollin_core::ContentError::Incomplete(missing) => {
                let mut error = Self::bad_request(format!("Still empty: {}", missing.join(", ")))
                    .with_code("INCOMPLETE");
                error.details.missing = Some(missing);
                error
            }
            error @ yeollin_core::ContentError::DefaultLanguageIncomplete { .. } => {
                Self::conflict(error.to_string()).with_code("DEFAULT_LANGUAGE_INCOMPLETE")
            }
            yeollin_core::ContentError::UnknownLanguage(locale) => {
                Self::not_found(format!("This site has no other language `{locale}`"))
                    .with_code("UNKNOWN_LANGUAGE")
            }
            yeollin_core::ContentError::InvalidStoredStatus(status) => {
                tracing::error!(%status, "content entry has invalid stored status");
                Self::internal()
            }
            yeollin_core::ContentError::Serialize(error) => {
                tracing::error!(%error, "could not serialize typed content fields");
                Self::internal()
            }
            yeollin_core::ContentError::Database(error) => Self::from(error),
            yeollin_core::ContentError::Event(error) => Self::from(error),
        }
    }
}

impl From<yeollin_core::SealError> for PluginError {
    fn from(error: yeollin_core::SealError) -> Self {
        tracing::error!(%error, "plugin secret error");
        Self::internal()
    }
}

impl From<yeollin_core::StorageError> for PluginError {
    fn from(error: yeollin_core::StorageError) -> Self {
        tracing::error!(%error, "plugin runtime storage error");
        Self::internal()
    }
}

/// Shorthand for helper functions that fail with a [`PluginError`].
///
/// **Do not use this in a `#[vespera::route]` handler signature.** Vespera reads
/// the return type syntactically and cannot see through a type alias, so a
/// handler declared as `PluginResult<Json<T>>` loses its `$ref` to `T` and is
/// documented as a bare `{"type":"object"}` — silently, with the build still
/// green. Handlers must spell out `Result<Json<T>, PluginError>`.
pub type PluginResult<T> = Result<T, PluginError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_carry_their_status_and_code() {
        assert_eq!(PluginError::not_found("x").status(), StatusCode::NOT_FOUND);
        assert_eq!(PluginError::not_found("x").code(), "NOT_FOUND");
        assert_eq!(PluginError::conflict("x").status(), StatusCode::CONFLICT);
        assert_eq!(
            PluginError::payload_too_large("x").status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(
            PluginError::unsupported_media_type("x").status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        assert_eq!(
            PluginError::too_many_requests("x").code(),
            "TOO_MANY_ATTEMPTS"
        );
    }

    #[test]
    fn database_errors_do_not_reach_the_client() {
        let leaky = sea_orm::DbErr::Custom("table auth_users column password_hash".to_string());

        let converted = PluginError::from(leaky);

        assert_eq!(converted.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(
            !converted.message.contains("password_hash"),
            "database detail must not survive into the response body"
        );
    }
}
