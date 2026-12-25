//! How long personal data stays, and what was erased of it.
//!
//! Plugins with personal data ask [`period_of`] when something begins that ends one day, and
//! write that day down with it. A period that changes later leaves those days alone, as
//! people were told the one before.

use chrono::{DateTime, Datelike, FixedOffset, Months, NaiveDate, Utc};
use sea_orm::{
    sea_query::{Expr, ExprTrait, OnConflict},
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect, Set,
};

use serde_json::Value;

use crate::models::{disposals as history, retention_periods};

/// What [`Disposal::actor`] is once nobody may know the name of the account anymore.
pub const FORGOTTEN_ACTOR: &str = "";

/// How long something stays after it is of no use anymore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    /// Until someone erases it.
    Endless,
    /// By the calendar. Without any it goes at once.
    Months(u32),
}

impl Period {
    pub const AT_ONCE: Self = Self::Months(0);
    /// Months that administrators choose from.
    pub const CHOICES: [u32; 6] = [1, 3, 6, 12, 36, 60];

    /// The day on which something goes that has begun to wait on `start`: the one after
    /// the last day of the period, so that nothing goes before its time is over.
    ///
    /// It counts as laws do. `start` itself does not count, a month that has no such day is
    /// over with its last one, and what begins at the end of a month ends at the end of one.
    pub fn after(self, start: NaiveDate) -> Option<NaiveDate> {
        let months = match self {
            Self::Endless => return None,
            Self::AT_ONCE => return Some(start),
            Self::Months(months) => Months::new(months),
        };
        let first = start.succ_opt()?;
        let end = first.checked_add_months(months)?;
        if end.day() == first.day() {
            Some(end)
        } else {
            end.succ_opt()
        }
    }
}

impl From<Option<i32>> for Period {
    fn from(months: Option<i32>) -> Self {
        months.map_or(Self::Endless, |months| {
            Self::Months(u32::try_from(months).unwrap_or(0))
        })
    }
}

impl From<Period> for Option<i32> {
    fn from(period: Period) -> Self {
        match period {
            Period::Endless => None,
            Period::Months(months) => Some(i32::try_from(months).unwrap_or(i32::MAX)),
        }
    }
}

/// The period of a kind of data, or `begin` as long as no administrator has chosen one.
pub async fn period_of(
    db: &impl ConnectionTrait,
    kind: &str,
    begin: Period,
) -> Result<Period, DbErr> {
    let own = retention_periods::Entity::find_by_id(kind).one(db).await?;
    Ok(own.map_or(begin, |own| own.months.into()))
}

pub async fn set_period(
    db: &impl ConnectionTrait,
    kind: &str,
    period: Period,
) -> Result<(), DbErr> {
    let own = retention_periods::ActiveModel {
        kind: Set(kind.to_string()),
        months: Set(period.into()),
    };
    let again = OnConflict::column(retention_periods::Column::Kind)
        .update_column(retention_periods::Column::Months)
        .to_owned();
    retention_periods::Entity::insert(own)
        .on_conflict(again)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Why something was erased.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisposalReason {
    /// Its period was over.
    Expired,
    /// Someone has left a site that keeps nothing.
    Left,
    /// The person asked for it.
    Request,
    Unneeded,
    /// In the words of the administrator.
    Other(String),
}

impl DisposalReason {
    fn split(self) -> (&'static str, Option<String>) {
        match self {
            Self::Expired => ("expired", None),
            Self::Left => ("left", None),
            Self::Request => ("request", None),
            Self::Unneeded => ("unneeded", None),
            Self::Other(detail) => ("other", Some(detail)),
        }
    }

    fn join(name: &str, detail: Option<String>) -> Self {
        match name {
            "left" => Self::Left,
            "request" => Self::Request,
            "unneeded" => Self::Unneeded,
            "other" => Self::Other(detail.unwrap_or_default()),
            _ => Self::Expired,
        }
    }
}

/// Something that was erased. Never tell whose it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disposal {
    pub kind: String,
    /// What people call it now, by language. The history keeps it for when the plugin with
    /// the data is gone.
    pub title: Option<Value>,
    pub items: u32,
    pub reason: DisposalReason,
    /// Username of the administrator. Nobody if it happened by itself.
    pub actor: Option<String>,
}

/// An entry of the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disposed {
    pub at: DateTime<FixedOffset>,
    pub what: Disposal,
}

impl Disposal {
    /// Keep it, in the transaction in which it happens.
    pub async fn record(self, db: &impl ConnectionTrait) -> Result<(), DbErr> {
        if self.items == 0 {
            return Ok(());
        }
        let (reason, detail) = self.reason.split();
        history::ActiveModel {
            kind: Set(self.kind),
            title: Set(self.title),
            items: Set(i32::try_from(self.items).unwrap_or(i32::MAX)),
            reason: Set(reason.to_string()),
            detail: Set(detail),
            actor: Set(self.actor),
            created_at: Set(Utc::now().into()),
            ..Default::default()
        }
        .insert(db)
        .await?;
        Ok(())
    }

    /// The same, but add it to the entry like it since then, if there is one. For what
    /// happens so often that nobody would find anything else.
    pub async fn record_since(
        self,
        db: &impl ConnectionTrait,
        since: DateTime<Utc>,
    ) -> Result<(), DbErr> {
        let (reason, _) = self.reason.clone().split();
        let actor = match &self.actor {
            Some(actor) => history::Column::Actor.eq(actor),
            None => history::Column::Actor.is_null(),
        };
        let like = history::Entity::find()
            .filter(history::Column::Kind.eq(&self.kind))
            .filter(history::Column::Reason.eq(reason))
            .filter(actor)
            .filter(history::Column::CreatedAt.gte(since))
            .order_by_desc(history::Column::Id)
            .one(db)
            .await?;
        let Some(like) = like else {
            return self.record(db).await;
        };
        let more = i32::try_from(self.items).unwrap_or(i32::MAX);
        history::Entity::update_many()
            .col_expr(
                history::Column::Items,
                Expr::col(history::Column::Items).add(more),
            )
            .col_expr(history::Column::CreatedAt, Expr::value(Utc::now()))
            .filter(history::Column::Id.eq(like.id))
            .exec(db)
            .await?;
        Ok(())
    }
}

/// The history, latest first, with how many entries there are.
pub async fn disposals(
    db: &impl ConnectionTrait,
    page: u64,
    page_size: u64,
) -> Result<(Vec<Disposed>, u64), DbErr> {
    let all = history::Entity::find();
    let total = all.clone().count(db).await?;
    let rows = all
        .order_by_desc(history::Column::CreatedAt)
        .order_by_desc(history::Column::Id)
        .offset(page.saturating_sub(1).saturating_mul(page_size))
        .limit(page_size)
        .all(db)
        .await?;
    let entry = |row: history::Model| Disposed {
        at: row.created_at,
        what: Disposal {
            kind: row.kind,
            title: row.title,
            items: u32::try_from(row.items).unwrap_or(0),
            reason: DisposalReason::join(&row.reason, row.detail),
            actor: row.actor,
        },
    };
    Ok((rows.into_iter().map(entry).collect(), total))
}

/// Forget which of these accounts erased something, as others can have the usernames now.
pub async fn forget_who_erased(
    db: &impl ConnectionTrait,
    usernames: &[String],
) -> Result<(), DbErr> {
    history::Entity::update_many()
        .col_expr(history::Column::Actor, Expr::value(FORGOTTEN_ACTOR))
        .filter(history::Column::Actor.is_in(usernames))
        .exec(db)
        .await?;
    Ok(())
}
