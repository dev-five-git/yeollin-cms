//! What plugins do after someone went back to a backup, and what people should know before.

use std::{future::Future, pin::Pin, sync::Arc};

use yeollin_core::Erasure;

use crate::{JobContext, WidgetText};

type RestoreFn = Box<
    dyn Fn(JobContext, Vec<Erasure>) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>
        + Send
        + Sync,
>;

/// Puts the data of a plugin right after a restore, before the site opens.
///
/// It gets what the plugin has erased since the backup was made, and has to erase it again.
/// Whatever waited to be sent then has been sent since, so that has to stop as well. It may
/// run twice if the server stops in between. If it fails, the site goes back to what it had.
pub struct AfterRestore(RestoreFn);

impl AfterRestore {
    pub fn new<F, Fut>(run: F) -> Self
    where
        F: Fn(JobContext, Vec<Erasure>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self(Box::new(move |context, erasures| Box::pin(run(context, erasures))))
    }

    pub async fn run(&self, context: JobContext, erasures: Vec<Erasure>) -> anyhow::Result<()> {
        (self.0)(context, erasures).await
    }
}

/// Something that people should know before they go back to a backup.
#[derive(Clone, Debug)]
pub struct RestoreNote {
    order: i32,
    text: WidgetText,
}

impl RestoreNote {
    /// What is about visitors comes first, with a small `order`.
    pub fn new(order: i32, en: &str, ko: &str) -> Self {
        Self { order, text: WidgetText::new(en, ko) }
    }
}

/// What every plugin has to say about it.
#[derive(Clone, Debug, Default)]
pub struct RestoreNotes(Arc<Notes>);

#[derive(Debug, Default)]
struct Notes {
    stays_erased: Vec<WidgetText>,
    goes_back: Vec<WidgetText>,
    without_key: Vec<WidgetText>,
}

impl RestoreNotes {
    pub fn new(
        stays_erased: Vec<RestoreNote>,
        goes_back: Vec<RestoreNote>,
        without_key: Vec<RestoreNote>,
    ) -> Self {
        let in_order = |mut notes: Vec<RestoreNote>| {
            notes.sort_by_key(|note| note.order);
            notes.into_iter().map(|note| note.text).collect()
        };
        Self(Arc::new(Notes {
            stays_erased: in_order(stays_erased),
            goes_back: in_order(goes_back),
            without_key: in_order(without_key),
        }))
    }

    /// What does not come back, such as "deleted form responses". It may if another server has
    /// made the backup.
    pub fn stays_erased(&self) -> &[WidgetText] {
        &self.0.stays_erased
    }

    /// What is as it was, and what to do about it.
    pub fn goes_back(&self) -> &[WidgetText] {
        &self.0.goes_back
    }

    /// What needs its secrets again on a server with another key.
    pub fn without_key(&self) -> &[WidgetText] {
        &self.0.without_key
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_about_visitors_comes_first() {
        let note = |order, text| RestoreNote::new(order, text, "");
        let keys = vec![note(20, "Administrators"), note(10, "Members")];
        let notes = RestoreNotes::new(vec![], vec![], keys);
        let words: Vec<_> = notes.without_key().iter().map(|text| text.en.as_str()).collect();
        assert_eq!(words, ["Members", "Administrators"]);
    }
}
