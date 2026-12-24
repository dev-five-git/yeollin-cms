//! Kinds of things that plugins delete into the trash.
//!
//! The entries of every content collection go there by themselves. A plugin with
//! tables of its own stores a [`Discarded`] when it deletes something and declares
//! a [`TrashKind`] that writes it back.

use std::{future::Future, pin::Pin, sync::Arc};

use yeollin_core::{content_trash_kind, Discarded, EventTransaction};

use crate::{PluginError, WidgetText};

/// Writes an item back that has just left the trash.
pub type Restore = for<'a> fn(
    &'a mut EventTransaction,
    Restoring,
) -> Pin<Box<dyn Future<Output = Result<Restored, PluginError>> + Send + 'a>>;

/// What an administrator wants back.
pub struct Restoring {
    pub item: Discarded,
    /// Username of the administrator.
    pub actor: String,
    /// Another slug for it, after its own one was [`Restored::SlugTaken`].
    pub slug: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restored {
    Done,
    /// Something else has its slug by now, so the item stays in the trash.
    SlugTaken {
        slug: String,
        /// One that is free, such as `about-2`.
        suggestion: String,
    },
    /// Where it belongs is gone, so the item stays in the trash.
    Blocked(Blocked),
}

/// Why an item cannot come back now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocked {
    /// What to do, in a few words.
    pub title: WidgetText,
    pub note: WidgetText,
    /// ID of the item that has to come back before, and what to call doing so. Nothing
    /// if this one can never come back.
    pub first: Option<(String, WidgetText)>,
}

#[derive(Clone, Debug)]
pub struct TrashKind {
    name: String,
    title: WidgetText,
    restore: Option<Restore>,
    restored_note: Option<WidgetText>,
    slug_note: Option<WidgetText>,
}

impl TrashKind {
    /// `name` is what the plugin stores as [`Discarded::kind`].
    pub fn new(name: impl Into<String>, title: WidgetText, restore: Restore) -> Self {
        Self {
            name: name.into(),
            title,
            restore: Some(restore),
            restored_note: None,
            slug_note: None,
        }
    }

    /// Entries of a content collection, which the framework writes back.
    pub fn content(collection: &str, title: WidgetText) -> Self {
        Self {
            name: content_trash_kind(collection),
            title,
            restore: None,
            restored_note: None,
            slug_note: None,
        }
    }

    /// What to tell when one is back, with `{name}` for its name.
    pub fn with_restored_note(mut self, note: WidgetText) -> Self {
        self.restored_note = Some(note);
        self
    }

    /// What to tell when something else has the slug of one, with `{slug}` for it.
    pub fn with_slug_note(mut self, note: WidgetText) -> Self {
        self.slug_note = Some(note);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn restored_note(&self) -> Option<&WidgetText> {
        self.restored_note.as_ref()
    }

    pub fn slug_note(&self) -> Option<&WidgetText> {
        self.slug_note.as_ref()
    }

    pub fn title(&self) -> &WidgetText {
        &self.title
    }

    /// Nothing for content.
    pub fn restore(&self) -> Option<Restore> {
        self.restore
    }
}

/// Every kind of the installed plugins, in the order they were registered.
#[derive(Clone, Default)]
pub struct TrashKinds(Arc<Vec<TrashKind>>);

impl TrashKinds {
    /// # Panics
    ///
    /// When two plugins declare the same name.
    pub fn new(kinds: Vec<TrashKind>) -> Self {
        for (index, kind) in kinds.iter().enumerate() {
            assert!(
                kinds[..index].iter().all(|other| other.name != kind.name),
                "the kind `{}` of the trash is declared twice",
                kind.name
            );
        }
        Self(Arc::new(kinds))
    }

    pub fn iter(&self) -> impl Iterator<Item = &TrashKind> {
        self.0.iter()
    }

    pub fn get(&self, name: &str) -> Option<&TrashKind> {
        self.iter().find(|kind| kind.name == name)
    }
}
