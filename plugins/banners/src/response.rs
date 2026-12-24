//! What the admin learns about a banner.

use serde::Serialize;
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{ContentEdit, LanguageStatus},
    ContentRecord, Showing,
};

use crate::{
    banner::{options_edit, showing, BannerFields},
    models::banners,
};

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct BannerResponse {
    pub id: String,
    /// What administrators call it. Visitors never see it.
    pub name: String,
    pub position_id: String,
    /// In the default language.
    pub fields: BannerFields,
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
    /// Last edit of the name and the fields in the default language.
    pub content_edit: ContentEdit,
    /// Last edit of the position or the days.
    pub options_edit: ContentEdit,
    /// State of what translations are made from.
    pub source_revision: i32,
}

#[derive(Clone, Debug, Serialize, Schema)]
pub struct Stopped {
    pub at: String,
    /// Username.
    pub by: String,
    /// Whether that was bringing it back from the trash, also if someone had stopped it
    /// before.
    pub restored: bool,
}

impl BannerResponse {
    pub(crate) fn new(
        own: banners::Model,
        record: ContentRecord<BannerFields>,
        clock: &Clock,
    ) -> Self {
        Self {
            showing: showing(&own, clock),
            options_edit: options_edit(&own),
            position_id: own.position_id,
            starts_on: own.starts_on.to_string(),
            ends_on: own.ends_on.map(|day| day.to_string()),
            stopped: own.stopped_at.map(|time| Stopped {
                at: time.to_rfc3339(),
                by: own.stopped_by.unwrap_or_default(),
                restored: own.restored,
            }),
            id: record.id,
            name: record.title,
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
