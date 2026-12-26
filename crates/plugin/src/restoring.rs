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

/// What stops working if a backup comes to a server with another signing key, as nobody can
/// read the secrets in it, and what to do about that.
#[derive(Clone, Debug)]
pub struct KeyNote {
    order: i32,
    text: WidgetText,
}

impl KeyNote {
    /// What visitors notice comes first, with a small `order`.
    pub fn new(order: i32, en: &str, ko: &str) -> Self {
        Self { order, text: WidgetText::new(en, ko) }
    }
}

/// What people should know before they go back to a backup. Of every plugin.
#[derive(Clone, Debug, Default)]
pub struct RestoreNotes(Arc<(Vec<WidgetText>, Vec<WidgetText>)>);

impl RestoreNotes {
    pub fn new(stays_erased: Vec<WidgetText>, mut keys: Vec<KeyNote>) -> Self {
        keys.sort_by_key(|note| note.order);
        Self(Arc::new((stays_erased, keys.into_iter().map(|note| note.text).collect())))
    }

    /// What does not come back, such as "deleted form responses".
    pub fn stays_erased(&self) -> &[WidgetText] {
        &self.0 .0
    }

    /// What needs its secrets again on a server with another key.
    pub fn without_key(&self) -> &[WidgetText] {
        &self.0 .1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_visitors_notice_comes_first() {
        let keys = vec![KeyNote::new(20, "Administrators", ""), KeyNote::new(10, "Members", "")];
        let notes = RestoreNotes::new(vec![], keys);
        let words: Vec<_> = notes.without_key().iter().map(|text| text.en.as_str()).collect();
        assert_eq!(words, ["Members", "Administrators"]);
    }
}
