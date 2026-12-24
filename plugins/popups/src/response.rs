//! What the admin learns about a popup.

use serde::Serialize;
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{ContentEdit, LanguageStatus},
    ContentRecord, Showing, Stopped,
};

use crate::{
    models::popups,
    popup::{options_edit, showing, PopupFields},
};

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PopupResponse {
    pub id: String,
    /// In the default language, like the fields.
    pub title: String,
    pub fields: PopupFields,
    /// First day on the site, such as `2026-10-20`.
    pub starts_on: String,
    /// Last day on the site. Nothing if it stays.
    pub ends_on: Option<String>,
    pub showing: Showing,
    /// Set while it does not show whatever its days are, because someone has stopped it
    /// or brought it back from the trash.
    pub stopped: Option<Stopped>,
    /// The default language first, then the others of the site.
    pub languages: Vec<LanguageStatus>,
    pub created_at: String,
    pub updated_at: String,
    pub updated_by: String,
    /// Last edit of the title and the fields in the default language.
    pub content_edit: ContentEdit,
    /// Last edit of the days.
    pub options_edit: ContentEdit,
    /// State of what translations are made from.
    pub source_revision: i32,
}

impl PopupResponse {
    pub(crate) fn new(
        own: popups::Model,
        record: ContentRecord<PopupFields>,
        clock: &Clock,
    ) -> Self {
        Self {
            showing: showing(&own, clock),
            options_edit: options_edit(&own),
            starts_on: own.starts_on.to_string(),
            ends_on: own.ends_on.map(|day| day.to_string()),
            stopped: own.stopped_at.map(|time| Stopped {
                at: time.to_rfc3339(),
                by: own.stopped_by.unwrap_or_default(),
                restored: own.restored,
            }),
            id: record.id,
            title: record.title,
            fields: record.fields,
            languages: record.languages,
            created_at: record.created_at,
            updated_at: record.updated_at,
            updated_by: record.updated_by,
            content_edit: record.content_edit,
            source_revision: record.source_revision,
        }
    }
}
