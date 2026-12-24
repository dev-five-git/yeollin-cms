//! Changes of boards that the activity log keeps.

use serde::Serialize;
use serde_json::Value;
use yeollin_plugin::{Event, PluginResult, SettingChange};

use crate::{
    board::Board,
    names::{self, unreadable, Names},
};

/// Everything about a board that someone can choose, but its place in the menu.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Configured {
    names: Names,
    slug: String,
    old_slugs: Vec<String>,
    in_menu: bool,
    public: bool,
    categories_enabled: bool,
    categories: Vec<Names>,
    attachments_enabled: bool,
    attachment_max_mb: i32,
    pinning_enabled: bool,
    periods_enabled: bool,
    approval_enabled: bool,
}

/// What it is made of, to compare it with what it becomes.
pub(crate) fn configured(board: &Board) -> PluginResult<Value> {
    let Board {
        board,
        categories,
        old_slugs,
    } = board;
    serde_json::to_value(Configured {
        names: names::read(&board.names)?,
        slug: board.slug.clone(),
        old_slugs: old_slugs.iter().map(|old| old.slug.clone()).collect(),
        in_menu: board.in_menu,
        public: board.public,
        categories_enabled: board.categories_enabled,
        categories: categories
            .iter()
            .map(|category| names::read(&category.names))
            .collect::<PluginResult<_>>()?,
        attachments_enabled: board.attachments_enabled,
        attachment_max_mb: board.attachment_max_mb,
        pinning_enabled: board.pinning_enabled,
        periods_enabled: board.periods_enabled,
        approval_enabled: board.approval_enabled,
    })
    .map_err(unreadable)
}

macro_rules! board_event {
    ($type_name:ident = $event:literal { $($field:ident: $type:ty),* }) => {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        pub(crate) struct $type_name {
            pub(crate) actor: String,
            pub(crate) board_id: String,
            /// In the default language, as it is called now.
            pub(crate) name: String,
            $(pub(crate) $field: $type,)*
        }

        impl Event for $type_name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;

            fn actor(&self) -> Option<String> {
                Some(self.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                Some(self.name.clone())
            }
        }
    };
}

board_event!(BoardCreated = "boards.created" { slug: String });
board_event!(BoardChanged = "boards.changed" { changes: Vec<SettingChange> });
board_event!(BoardDeleted = "boards.deleted" { slug: String, posts: usize });
board_event!(BoardRestored = "boards.restored" { slug: String, posts: usize });

/// Something about a post that only the activity log tells. What visitors notice of an
/// approval goes to webhooks as a change of content.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PostStep {
    pub actor: String,
    pub id: String,
    pub number: i32,
    /// Slug of its board.
    pub board: String,
    pub title: String,
    /// Of a translation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// Why it was rejected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// When visitors see it, or will.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
}

macro_rules! post_event {
    ($type_name:ident = $event:literal) => {
        #[derive(Serialize)]
        #[serde(transparent)]
        pub(crate) struct $type_name(pub PostStep);

        impl Event for $type_name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;

            fn actor(&self) -> Option<String> {
                Some(self.0.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                Some(self.0.title.clone())
            }
        }
    };
}

post_event!(PostEdited = "boards.post_edited");
post_event!(PostEditsDropped = "boards.post_edits_dropped");
post_event!(ReviewRequested = "boards.review_requested");
post_event!(ReviewCancelled = "boards.review_cancelled");
post_event!(ReviewApproved = "boards.review_approved");
post_event!(ReviewRejected = "boards.review_rejected");
