//! Kinds of personal data that go once a period is over.
//!
//! A plugin with such data writes down on which day each item goes, by the period that the
//! site has when that begins to count, and erases what is over with a job of its own. It
//! declares a [`DisposalKind`] so that administrators see what comes, erase something
//! before its day, and choose the period.

use std::{future::Future, pin::Pin, sync::Arc};

use chrono::NaiveDate;
use sea_orm::DatabaseConnection;
use yeollin_core::{EventTransaction, Period, RuntimeStorage};

use crate::{Mailer, PluginError, WidgetText};

type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, PluginError>> + Send + 'a>>;

/// The next ones that go, soonest first and at most so many, with how many there are.
pub type ListUpcoming = for<'a> fn(&'a DatabaseConnection, u64) -> Answer<'a, (Vec<Upcoming>, u64)>;

/// What another period would change.
pub type Foresee = for<'a> fn(&'a DatabaseConnection, Period) -> Answer<'a, Outlook>;

/// Counts what has another period of its own than this one of the site.
pub type CountExceptions = for<'a> fn(&'a DatabaseConnection, Period) -> Answer<'a, u64>;

/// Gives a day to every item that has none. Those with one keep it, as people were told so.
pub type Schedule = for<'a> fn(&'a mut EventTransaction, Period) -> Answer<'a, ()>;

/// Erases items before their day. Answers how many are gone, which is none if someone
/// else was faster.
pub type Dispose = for<'a> fn(&'a mut EventTransaction, Disposing) -> Answer<'a, u32>;

/// A line of what comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upcoming {
    pub id: String,
    /// What it is, such as a masked name.
    pub name: WidgetText,
    /// On which day it goes, by the clocks of the site.
    pub on: NaiveDate,
    /// How many items the line stands for.
    pub items: u32,
    /// What the plugin needs to erase only what the line stood for, and nothing that has
    /// come since.
    pub until: Option<i64>,
}

/// What another period would change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outlook {
    /// Items that have their day already. It stays.
    pub planned: u64,
    /// Items without one, whose period would be over by now. They would go the next night.
    pub overdue: u64,
}

/// What an administrator erases now.
pub struct Disposing {
    /// ID of the line.
    pub id: String,
    /// As it was in the line that the administrator has seen.
    pub until: Option<i64>,
    pub mailer: Mailer,
    pub storage: Option<RuntimeStorage>,
}

#[derive(Clone, Debug)]
pub struct DisposalKind {
    name: &'static str,
    title: WidgetText,
    begin: Period,
    list: ListUpcoming,
    foresee: Foresee,
    schedule: Schedule,
    dispose: Dispose,
    exceptions: Option<CountExceptions>,
}

impl DisposalKind {
    /// `name` is what the plugin asks [`period_of`](yeollin_core::period_of) with, and
    /// `begin` the period until an administrator chooses one.
    pub fn new(
        name: &'static str,
        title: WidgetText,
        begin: Period,
        (list, foresee): (ListUpcoming, Foresee),
        (schedule, dispose): (Schedule, Dispose),
    ) -> Self {
        Self {
            name,
            title,
            begin,
            list,
            foresee,
            schedule,
            dispose,
            exceptions: None,
        }
    }

    /// For a kind whose items can have a period of their own. `list` has them all, but
    /// `foresee` and `schedule` leave them alone.
    #[must_use]
    pub fn with_exceptions(self, exceptions: CountExceptions) -> Self {
        Self {
            exceptions: Some(exceptions),
            ..self
        }
    }

    pub fn exceptions(&self) -> Option<CountExceptions> {
        self.exceptions
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn title(&self) -> &WidgetText {
        &self.title
    }

    pub fn begin(&self) -> Period {
        self.begin
    }

    /// Whether items can go at once. The others can stay until someone erases them.
    pub fn goes_at_once(&self) -> bool {
        self.begin == Period::AT_ONCE
    }

    pub fn list(&self) -> ListUpcoming {
        self.list
    }

    pub fn foresee(&self) -> Foresee {
        self.foresee
    }

    pub fn schedule(&self) -> Schedule {
        self.schedule
    }

    pub fn dispose(&self) -> Dispose {
        self.dispose
    }
}

/// Every kind of the installed plugins, in the order they were registered.
#[derive(Clone, Default)]
pub struct DisposalKinds(Arc<Vec<DisposalKind>>);

impl DisposalKinds {
    /// # Panics
    ///
    /// When two plugins declare the same name.
    pub fn new(kinds: Vec<DisposalKind>) -> Self {
        for (index, kind) in kinds.iter().enumerate() {
            assert!(
                kinds[..index].iter().all(|other| other.name != kind.name),
                "the kind `{}` of personal data is declared twice",
                kind.name
            );
        }
        Self(Arc::new(kinds))
    }

    pub fn iter(&self) -> impl Iterator<Item = &DisposalKind> {
        self.0.iter()
    }

    pub fn get(&self, name: &str) -> Option<&DisposalKind> {
        self.iter().find(|kind| kind.name == name)
    }
}
