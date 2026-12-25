//! What the admin learns about a question.

use serde::Serialize;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{ContentEdit, LanguageStatus},
    ContentRecord,
};

use crate::{
    models::questions,
    question::{is_public, options_edit, QuestionFields},
};

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct QuestionResponse {
    pub id: String,
    /// The question in the default language.
    pub title: String,
    /// In the default language.
    pub fields: QuestionFields,
    /// Nothing without a category.
    pub category_id: Option<String>,
    /// Counted from 1 in its category.
    pub place: u64,
    /// Whether it is on the site.
    pub public: bool,
    /// The default language first, then the others of the site.
    pub languages: Vec<LanguageStatus>,
    pub created_at: String,
    pub updated_at: String,
    pub updated_by: String,
    /// Last edit of the question or the answer in the default language.
    pub content_edit: ContentEdit,
    /// Last edit of the category.
    pub options_edit: ContentEdit,
    /// State of what translations are made from.
    pub source_revision: i32,
}

impl QuestionResponse {
    pub(crate) fn new(
        own: questions::Model,
        record: ContentRecord<QuestionFields>,
        place: u64,
    ) -> Self {
        Self {
            public: is_public(&record),
            options_edit: options_edit(&own),
            category_id: own.category_id,
            place,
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
