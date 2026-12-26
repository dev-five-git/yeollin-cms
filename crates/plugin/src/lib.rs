//! Yeollin CMS Plugin Interface
//!
//! This crate provides the plugin interface for extending Yeollin CMS.
//!
//! # Example
//!
//! ```rust,ignore
//! mod routes;
//!
//! yeollin_plugin::yeollin_plugin! {
//!     name: "my-plugin",
//!     author: "Your Name",
//!     description: "My awesome plugin",
//! }
//!
//! // Auto-generates: vespera::export_app!(MyPlugin);
//! // Plugin name "my-plugin" → export identifier `MyPlugin`
//! ```

mod admin_pages;
mod authorize;
mod client_ip;
/// Calendar days of the site, for periods in lists and charts.
pub mod days;
/// Answers with stored files.
pub mod download;
mod error;
mod disposal;
mod export_reason;
/// Formats of uploaded files.
pub mod format;
mod frontend;
mod job;
mod mail;
mod masked;
mod metadata;
mod name_tables;
/// Names that people write in each language of the site, such as those of categories.
pub mod names;
mod order;
mod period;
mod restarting;
mod restoring;
mod settings_change;
mod shortcut;
mod trash;
/// Files that visitors send together with what they write.
pub mod uploads;
mod visitors;
mod widget;

pub use admin_pages::*;
pub use authorize::*;
pub use client_ip::*;
pub use error::*;
pub use disposal::*;
pub use export_reason::*;
pub use frontend::*;
pub use job::*;
pub use mail::*;
pub use masked::*;
pub use metadata::*;
pub use name_tables::*;
pub use order::*;
pub use period::*;
pub use restarting::*;
pub use restoring::*;
pub use settings_change::*;
pub use shortcut::*;
pub use trash::*;
pub use visitors::*;
pub use widget::*;

// Re-export plugin declaration macros.
pub use yeollin_plugin_macros::{yeollin_content_collection, yeollin_plugin};

// Re-export for convenience
pub use include_dir;
pub use sea_orm;
pub use serde;
pub use serde_json;
pub use vespera;
pub use yeollin_auth;
pub use yeollin_core;
pub use yeollin_core::{
    AccountPlace, AccountPlaces,
    change_settings, count_content,
    ContentBase, ContentCollectionRegistration, ContentConflict, ContentEdit, ContentError, ContentFields, ContentPage, ContentPart, ContentPatch, FieldsToSave,
    ContentRecord, ContentRepository, ContentStatus, Discarded, AuditFilter, AuditKind, AuditRecord, Event, EventBus, EventEnvelope, EventError,
    EventTransaction, InlineSubscriberFuture, NewContent, OwnContent, RuntimeStorage, Seal, SealError, SettingsError,
    SetUpStep, SettingChange, SettingsChanged, SettingsRegistration, SettingsStore, StorageError, SubscriberMode, SubscriberRegistration, Trash,
    DEFAULT_CONTENT_PAGE_SIZE,
};

// Re-export commonly used auth types
pub use yeollin_auth::{
    auth_middleware, generate_token, verify_token, AuthConfig, AuthError, AuthState, Claims,
    CurrentUser, TokenType,
};

// Re-export database types for plugin on_init callbacks
pub use sea_orm::DatabaseConnection;
