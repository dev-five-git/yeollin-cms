//! What the admin learns about policies.

use std::collections::BTreeMap;

use sea_orm::DatabaseTransaction;
use serde::Serialize;
use vespera::Schema;
use yeollin_plugin::{
    names::read,
    yeollin_core::{ContentEdit, ContentLanguages, LanguageStatus},
    PluginResult,
};

use crate::{
    kind::Versions,
    models::{kinds, versions},
    policy::{kept_in, languages_of, options_edit, status_of, PolicyFields, PolicyStatus, Record, Texts},
};

/// A version without its text.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PolicyVersionSummary {
    pub id: String,
    pub number: i32,
    pub status: PolicyStatus,
    /// First day in force. Nothing while someone is writing it.
    pub effective_on: Option<String>,
    /// Last day in force.
    pub ended_on: Option<String>,
    /// The default language first, then the others of the site. Sites only get those that
    /// are complete.
    pub languages: Vec<LanguageStatus>,
    pub author: String,
}

impl PolicyVersionSummary {
    pub(crate) async fn load(
        db: &DatabaseTransaction,
        texts: &Texts,
        own: &versions::Model,
    ) -> PluginResult<Self> {
        let record = texts.of(own).get_in(db, &own.entry_id).await?;
        Ok(Self {
            id: own.entry_id.clone(),
            number: own.number,
            status: status_of(own),
            effective_on: own.effective_on.map(|day| day.to_string()),
            ended_on: own.ended_on.map(|day| day.to_string()),
            languages: languages_of(own, record.languages)?,
            author: record.author,
        })
    }
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PolicyKindResponse {
    pub id: String,
    pub slug: String,
    /// By language. Visitors get the one of the default language if theirs is missing.
    pub names: BTreeMap<String, String>,
    pub in_force: Option<PolicyVersionSummary>,
    /// The version that someone is writing, or that waits for its day.
    pub next: Option<PolicyVersionSummary>,
    /// How many versions have taken effect. Without any, the kind can be deleted and get
    /// another slug.
    pub started: u64,
}

impl PolicyKindResponse {
    pub(crate) async fn load(
        db: &DatabaseTransaction,
        texts: &Texts,
        kind: kinds::Model,
    ) -> PluginResult<Self> {
        let versions = Versions::load(db, &kind.id).await?;
        let started = versions.started().count() as u64;
        let mut found = [None, None];
        for (place, own) in [&versions.in_force, &versions.next].into_iter().enumerate() {
            if let Some(own) = own {
                found[place] = Some(PolicyVersionSummary::load(db, texts, own).await?);
            }
        }
        let [in_force, next] = found;
        Ok(Self {
            names: read(&kind.names)?,
            id: kind.id,
            slug: kind.slug,
            in_force,
            next,
            started,
        })
    }
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PolicyVersionResponse {
    pub id: String,
    pub kind_id: String,
    pub number: i32,
    pub status: PolicyStatus,
    /// First day in force. Nothing while someone is writing it.
    pub effective_on: Option<String>,
    /// Last day in force.
    pub ended_on: Option<String>,
    /// Languages that sites had it in when it ended, the default one of then first. The
    /// text may not be in the default language of now.
    pub shown_in: Vec<String>,
    /// Languages that the site shows now, the default one first. Nobody can change a
    /// finished translation into one of them while the version is in force.
    pub public_in: Vec<String>,
    /// In the default language.
    pub fields: PolicyFields,
    /// The default language first, then the others of the site. Sites only get those that
    /// are complete.
    pub languages: Vec<LanguageStatus>,
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
    pub updated_by: String,
    /// Last edit of the text in the default language.
    pub content_edit: ContentEdit,
    /// Last edit of the day.
    pub options_edit: ContentEdit,
    /// State of what translations are made from.
    pub source_revision: i32,
}

impl PolicyVersionResponse {
    pub(crate) fn new(
        own: versions::Model,
        record: Record,
        site: &ContentLanguages,
    ) -> PluginResult<Self> {
        let mut public_in = site.codes();
        public_in.retain(|code| site.shows(code));
        Ok(Self {
            public_in,
            languages: languages_of(&own, record.languages)?,
            shown_in: kept_in(&own)?,
            status: status_of(&own),
            options_edit: options_edit(&own),
            effective_on: own.effective_on.map(|day| day.to_string()),
            ended_on: own.ended_on.map(|day| day.to_string()),
            id: own.entry_id,
            kind_id: own.kind_id,
            number: own.number,
            fields: record.fields,
            author: record.author,
            created_at: record.created_at,
            updated_at: record.updated_at,
            updated_by: record.updated_by,
            content_edit: record.content_edit,
            source_revision: record.source_revision,
        })
    }
}
