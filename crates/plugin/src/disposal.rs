//! Kinds of personal data that go once a period is over.
//!
//! A plugin with such data writes down on which day each item goes, by the period that the
//! site has when that begins to count, and erases what is over with a job of its own. It
//! declares a [`DisposalKind`] so that administrators see what comes, erase something
//! before its day, and choose the period.

use std::{future::Future, pin::Pin, sync::Arc};

use chrono::NaiveDate;
use sea_orm::DatabaseConnection;
use serde::Serialize;
use vespera::Schema;
use yeollin_core::{Disposal, DisposalReason, EventTransaction, Period, RuntimeStorage};

use crate::{Mailer, PluginError, WidgetText};

type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, PluginError>> + Send + 'a>>;

/// The next ones that go, at most so many.
pub type ListUpcoming = for<'a> fn(&'a DatabaseConnection, u64) -> Answer<'a, UpcomingLines>;

/// What another period would change.
pub type Foresee = for<'a> fn(&'a DatabaseConnection, Period) -> Answer<'a, Outlook>;

/// Counts what has another period of its own than this one of the site.
pub type CountExceptions = for<'a> fn(&'a DatabaseConnection, Period) -> Answer<'a, u64>;

/// Gives a day to every item that has none. Those with one keep it, as people were told so.
pub type Schedule = for<'a> fn(&'a mut EventTransaction, Period) -> Answer<'a, ()>;

/// Erases items before their day. Answers how many are gone, which is none if someone
/// else was faster.
pub type Dispose = for<'a> fn(&'a mut EventTransaction, Disposing) -> Answer<'a, u32>;

/// What goes one day.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpcomingLines {
    /// Soonest first.
    pub next: Vec<Upcoming>,
    /// How many there are.
    pub lines: u64,
    /// How many items all of them stand for.
    pub items: u64,
}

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
    /// What someone should know who is about to erase it before that day: what goes, and
    /// what the history will not say about it.
    pub warning: WidgetText,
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

/// What the screens say about a kind.
#[derive(Clone, Debug)]
pub struct DisposalWords {
    /// What the items are called, such as "Form responses" and "폼 응답".
    pub title: WidgetText,
    /// From when on a period counts, such as "From the day of the response".
    pub from: WidgetText,
    /// The same right beside a period, such as "after the response" and "제출 후".
    pub after: WidgetText,
    pub without: WithoutPeriod,
}

/// What it means if there is no period.
#[derive(Clone, Debug)]
pub enum WithoutPeriod {
    /// Items go at once. What to call that, such as "탈퇴하면 바로 파기".
    AtOnce(WidgetText),
    /// Items stay until someone erases them. What to say to someone who turns the period
    /// off, about those that have their day already.
    Endless(WidgetText),
}

/// Items with a period of their own, such as responses of some forms.
#[derive(Clone, Debug)]
pub struct Exceptions {
    count: CountExceptions,
    note: WidgetText,
    counted: WidgetText,
}

impl Exceptions {
    pub fn count(&self) -> CountExceptions {
        self.count
    }

    pub fn note(&self) -> &WidgetText {
        &self.note
    }

    pub fn counted(&self) -> &WidgetText {
        &self.counted
    }
}

/// What to say of items that keep the period of the day on which they came in, as people
/// agreed to that one. {count} stands for a number.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct IntakeWords {
    /// To someone who chooses another period: that those which are there keep theirs.
    pub changed: WidgetText,
    /// And for which ones the new period is.
    pub changed_note: WidgetText,
    /// To someone who turns the period off, with how many still go.
    pub off: WidgetText,
    /// To someone who turns it on: that it is also for those that came in without one.
    pub first: WidgetText,
    /// How many of them are over already.
    pub first_overdue: WidgetText,
    /// That they keep it from then on.
    pub first_note: WidgetText,
}

#[derive(Clone, Debug)]
pub struct DisposalKind {
    name: &'static str,
    words: DisposalWords,
    begin: Period,
    list: ListUpcoming,
    foresee: Foresee,
    schedule: Schedule,
    dispose: Dispose,
    exceptions: Option<Exceptions>,
    intake: Option<IntakeWords>,
}

impl DisposalKind {
    /// `name` is what the plugin asks [`period_of`](yeollin_core::period_of) with, and
    /// `begin` the period until an administrator chooses one.
    pub fn new(
        name: &'static str,
        words: DisposalWords,
        begin: Period,
        (list, foresee): (ListUpcoming, Foresee),
        (schedule, dispose): (Schedule, Dispose),
    ) -> Self {
        Self {
            name,
            words,
            begin,
            list,
            foresee,
            schedule,
            dispose,
            exceptions: None,
            intake: None,
        }
    }

    /// For a kind whose items keep the period of the day on which they came in, and not of
    /// the day from which it counts. `planned` of its outlook has all that keep one.
    #[must_use]
    pub fn from_intake(self, words: IntakeWords) -> Self {
        Self { intake: Some(words), ..self }
    }

    pub fn intake(&self) -> Option<&IntakeWords> {
        self.intake.as_ref()
    }

    /// For a kind whose items can have a period of their own. `list` has them all, but
    /// `foresee` and `schedule` leave them alone. `note` says that this is possible, and
    /// `counted` how many there are, with {count} for the number.
    #[must_use]
    pub fn with_exceptions(
        self,
        count: CountExceptions,
        note: WidgetText,
        counted: WidgetText,
    ) -> Self {
        let exceptions = Exceptions {
            count,
            note,
            counted,
        };
        Self {
            exceptions: Some(exceptions),
            ..self
        }
    }

    pub fn exceptions(&self) -> Option<&Exceptions> {
        self.exceptions.as_ref()
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Something of it that is gone, for the history.
    pub fn disposed(&self, items: u32, reason: DisposalReason, actor: Option<String>) -> Disposal {
        Disposal {
            kind: self.name.to_string(),
            title: serde_json::to_value(&self.words.title).ok(),
            items,
            reason,
            actor,
        }
    }

    pub fn words(&self) -> &DisposalWords {
        &self.words
    }

    pub fn begin(&self) -> Period {
        self.begin
    }

    /// Whether items can go at once. The others can stay until someone erases them.
    pub fn goes_at_once(&self) -> bool {
        matches!(self.words.without, WithoutPeriod::AtOnce(_))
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
