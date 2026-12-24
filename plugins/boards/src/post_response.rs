//! What the admin learns about a post.

use serde::Serialize;
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{ContentEdit, LanguageStatus},
    ContentRecord, PluginResult,
};

use crate::{
    attachments::Attachment,
    models::{attachments, posts},
    post::{options_edit, Post, PostFields},
    review::{PostApproval, PostReview},
    visibility::{PostClock, PostStatus},
};

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PostResponse {
    pub id: String,
    /// How the public API finds it. No other post gets it, not even after this one is
    /// deleted.
    pub number: i32,
    pub board_id: String,
    /// Nothing if it has none. Stays while the board does not use categories.
    pub category_id: Option<String>,
    /// Stays while the board does not pin posts.
    pub pinned: bool,
    /// When to publish it. Nothing to do so at once.
    pub publish_at: Option<String>,
    /// Last day on which visitors can see it, such as `2026-11-09`. Nothing if it stays.
    pub ends_on: Option<String>,
    /// Files that every language shares. They stay while the board does not take any.
    pub attachments: Vec<Attachment>,
    pub title: String,
    pub status: PostStatus,
    pub author: String,
    pub fields: PostFields,
    pub created_at: String,
    pub updated_at: String,
    pub updated_by: String,
    /// Still to come while it is scheduled.
    pub published_at: Option<String>,
    /// Stays when the post is taken down.
    pub first_published_at: Option<String>,
    /// The default language first, then the others of the site.
    pub languages: Vec<LanguageStatus>,
    /// Last edit of the title and the fields in the default language.
    pub content_edit: ContentEdit,
    /// Last edit of the image.
    pub media_edit: ContentEdit,
    /// Last edit of the category, the pin, the files, or when it is on the site.
    pub options_edit: ContentEdit,
    /// State of the texts and the image that translations are made from.
    pub source_revision: i32,
    /// Set while there are changes that visitors do not see yet. Lists have the post as
    /// visitors do. Everything else has it with the changes.
    pub edit: Option<PostEdit>,
    /// A request to approve the post, or its changes.
    pub review: Option<PostReview>,
    /// Who approved it last, until somebody asks again.
    pub approval: Option<PostApproval>,
}

/// The last change that visitors do not see yet.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PostEdit {
    pub edited_at: String,
    /// Username.
    pub edited_by: String,
}

impl PostResponse {
    /// As visitors see it, or will.
    pub(crate) fn new(
        own: posts::Model,
        files: Vec<attachments::Model>,
        record: ContentRecord<PostFields>,
        clock: &Clock,
    ) -> Self {
        Self {
            status: clock.status_of(&own, &record),
            edit: None,
            review: PostReview::of(&own),
            approval: PostApproval::of(&own),
            number: own.number,
            options_edit: options_edit(&own),
            board_id: own.board_id,
            category_id: own.category_id,
            pinned: own.pinned,
            publish_at: own.publish_at.map(|time| time.to_rfc3339()),
            ends_on: own.ends_on.map(|day| day.to_string()),
            attachments: files.into_iter().map(Attachment::from).collect(),
            id: record.id,
            title: record.title,
            author: record.author,
            fields: record.fields,
            created_at: record.created_at,
            updated_at: record.updated_at,
            updated_by: record.updated_by,
            published_at: record.published_at,
            first_published_at: record.first_published_at,
            languages: record.languages,
            content_edit: record.content_edit,
            media_edit: record.media_edit,
            source_revision: record.source_revision,
        }
    }

    /// With its changes, whose texts are `changed`.
    pub(crate) fn of(
        post: Post,
        record: ContentRecord<PostFields>,
        changed: Option<ContentRecord<PostFields>>,
        clock: &Clock,
    ) -> PluginResult<Self> {
        let Post { own, files, edit, .. } = post;
        let (Some(edit), Some(changed)) = (edit, changed) else {
            return Ok(Self::new(own, files, record, clock));
        };
        let options = edit.options();
        Ok(Self {
            category_id: options.category_id,
            pinned: options.pinned,
            publish_at: options.publish_at.map(|time| time.to_rfc3339()),
            ends_on: options.ends_on.map(|day| day.to_string()),
            attachments: edit.files(&files)?.into_iter().map(Attachment::from).collect(),
            options_edit: edit.options_edit(),
            edit: Some(PostEdit {
                edited_at: changed.updated_at.clone(),
                edited_by: changed.updated_by.clone(),
            }),
            title: changed.title,
            fields: changed.fields,
            updated_at: changed.updated_at,
            updated_by: changed.updated_by,
            languages: changed.languages,
            content_edit: changed.content_edit,
            media_edit: changed.media_edit,
            source_revision: changed.source_revision,
            ..Self::new(own, vec![], record, clock)
        })
    }
}
