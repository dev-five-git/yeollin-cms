//! What plugins do after someone went back to a backup, and what people should know before.

use std::{future::Future, pin::Pin, sync::Arc};

use yeollin_core::{Erasure, Previous};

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

type CarryFn = Box<
    dyn Fn(JobContext, Previous) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>
        + Send
        + Sync,
>;

/// Brings records of a plugin over that are newer than the backup, from the database that was
/// there before a restore. Only for what must not be taken back, such as who did what.
///
/// It may run twice if the server stops in between, so it must not add anything twice. If it
/// fails, the restore goes on, and the page of the backups says what is missing.
pub struct CarryOver {
    order: i32,
    is_last: bool,
    texts: CarryTexts,
    run: CarryFn,
}

/// What people read about records that could not be brought over.
#[derive(Clone, Debug)]
pub struct CarryTexts {
    /// Part of a sentence, such as "the activity log".
    pub what: WidgetText,
    /// What not to do before someone has looked into the backup from before the restore.
    pub until_checked: Option<WidgetText>,
    /// What to do as nobody can look there.
    pub if_gone: Option<WidgetText>,
    /// What to do if someone deletes that backup without having looked.
    pub unless_checked: Option<WidgetText>,
    /// What to do if another server has made the backup, as its newer records stay there.
    pub of_another: Option<WidgetText>,
}

impl CarryOver {
    /// What comes first in the sentence has a small `order`.
    pub fn new<F, Fut>(order: i32, en: &str, ko: &str, run: F) -> Self
    where
        F: Fn(JobContext, Previous) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self {
            order,
            is_last: false,
            texts: CarryTexts {
                what: WidgetText::new(en, ko),
                until_checked: None,
                if_gone: None,
                unless_checked: None,
                of_another: None,
            },
            run: Box::new(move |context, previous| Box::pin(run(context, previous))),
        }
    }

    /// Once every plugin has done its [`AfterRestore`], and not before that.
    #[must_use]
    pub fn after_erasing(self) -> Self {
        Self { is_last: true, ..self }
    }

    #[must_use]
    pub fn until_checked(mut self, en: &str, ko: &str) -> Self {
        self.texts.until_checked = Some(WidgetText::new(en, ko));
        self
    }

    #[must_use]
    pub fn if_gone(mut self, en: &str, ko: &str) -> Self {
        self.texts.if_gone = Some(WidgetText::new(en, ko));
        self
    }

    #[must_use]
    pub fn unless_checked(mut self, en: &str, ko: &str) -> Self {
        self.texts.unless_checked = Some(WidgetText::new(en, ko));
        self
    }

    #[must_use]
    pub fn of_another(mut self, en: &str, ko: &str) -> Self {
        self.texts.of_another = Some(WidgetText::new(en, ko));
        self
    }

    pub fn is_last(&self) -> bool {
        self.is_last
    }

    pub async fn run(&self, context: JobContext, previous: Previous) -> anyhow::Result<()> {
        (self.run)(context, previous).await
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
    /// By the name of the plugin.
    carried: Vec<(String, CarryTexts)>,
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
            carried: vec![],
        }))
    }

    /// With what plugins bring over.
    #[must_use]
    pub fn with_carried<'a>(self, all: impl Iterator<Item = (&'a str, &'a CarryOver)>) -> Self {
        let mut all: Vec<_> = all.collect();
        all.sort_by_key(|(_, own)| own.order);
        let carried = all.into_iter().map(|(name, own)| (name.to_string(), own.texts.clone()));
        Self(Arc::new(Notes {
            stays_erased: self.0.stays_erased.clone(),
            goes_back: self.0.goes_back.clone(),
            without_key: self.0.without_key.clone(),
            carried: carried.collect(),
        }))
    }

    /// What these plugins bring over. One that is not there anymore has nothing to say.
    pub fn carried(&self, plugins: &[String]) -> Vec<&CarryTexts> {
        let own = self.0.carried.iter().filter(|(name, _)| plugins.contains(name));
        own.map(|(_, texts)| texts).collect()
    }

    /// What to do about newer records of another server.
    pub fn of_another(&self) -> Vec<WidgetText> {
        self.0.carried.iter().filter_map(|(_, texts)| texts.of_another.clone()).collect()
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
