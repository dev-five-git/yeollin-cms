//! How far an inquiry is, and what changes that.
//!
//! The night on which one is erased counts from the day on which it was done, with the period
//! that the person agreed to. So whatever ends or opens one again comes through [`change_to`].

use std::{future::Future, pin::Pin};

use chrono::{DateTime, NaiveDate, Utc};
use sea_orm::{
    sea_query::Expr,
    ColumnTrait, ConnectionTrait, DatabaseTransaction, DbErr, EntityTrait, QueryFilter, QueryOrder,
    Set,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{period_of, EventEnvelope, Period},
    MailOutcome, PluginResult,
};

use crate::{
    models::{entries, notes, replies},
    PLUGIN_NAME,
};

/// As long as Korean law wants shops to keep complaints of their customers.
pub(crate) const BEGIN: Period = Period::Months(36);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum InquiryState {
    /// Nobody has done anything yet.
    Received,
    Working,
    Done,
}

impl InquiryState {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Received => "received",
            Self::Working => "working",
            Self::Done => "done",
        }
    }

    pub(crate) fn of(entry: &entries::Model) -> Self {
        match entry.state.as_str() {
            "working" => Self::Working,
            "done" => Self::Done,
            _ => Self::Received,
        }
    }
}

/// What became of the mail with an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum ReplyState {
    Sending,
    Sent,
    /// Administrators can correct it and send it again.
    Failed,
}

impl ReplyState {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Sending => "sending",
            Self::Sent => "sent",
            Self::Failed => "failed",
        }
    }

    pub(crate) fn of(reply: &replies::Model) -> Self {
        match reply.state.as_str() {
            "sent" => Self::Sent,
            "failed" => Self::Failed,
            _ => Self::Sending,
        }
    }
}

/// Of the site, for inquiries that come in now.
pub(crate) async fn period(db: &impl ConnectionTrait) -> PluginResult<Period> {
    Ok(period_of(db, PLUGIN_NAME, BEGIN).await?)
}

pub(crate) fn to_store(period: Period) -> Option<i32> {
    match period {
        Period::Endless => None,
        Period::Months(months) => i32::try_from(months).ok(),
    }
}

/// When one goes that was done on that day. What is over already waits for the next night, as
/// with the responses of forms.
pub(crate) fn night_of(clock: &Clock, day: NaiveDate, period: Period) -> Option<DateTime<Utc>> {
    let night = clock.night_of(period.after(day)?);
    Some(night.max(clock.next_night()))
}

/// Does nothing if it is so already: the period counts from the first time that it was done.
pub(crate) async fn change_to(
    db: &impl ConnectionTrait,
    id: &str,
    state: InquiryState,
) -> PluginResult<()> {
    match entries::Entity::find_by_id(id).one(db).await? {
        Some(own) if InquiryState::of(&own) != state => set(db, own, state).await,
        _ => Ok(()),
    }
}

/// Also if it was done before, such as with another answer. The period begins again.
pub(crate) async fn end_now(db: &impl ConnectionTrait, id: &str) -> PluginResult<()> {
    match entries::Entity::find_by_id(id).one(db).await? {
        Some(own) => set(db, own, InquiryState::Done).await,
        None => Ok(()),
    }
}

async fn set(
    db: &impl ConnectionTrait,
    own: entries::Model,
    state: InquiryState,
) -> PluginResult<()> {
    let is_done = state == InquiryState::Done;
    let erase_at = if is_done {
        let clock = Clock::read(db).await?;
        night_of(&clock, clock.today(), own.keeps_months.into())
    } else {
        None
    };
    let assignee = match own.assignee {
        // Someone has to look after it again, and nobody finds it with an account that is gone.
        Some(username) if !is_done => {
            let all = auth::administrators(db).await?;
            all.into_iter().map(|person| person.username).find(|known| *known == username)
        }
        other => other,
    };
    entries::Entity::update_many()
        .set(entries::ActiveModel {
            state: Set(state.name().to_string()),
            assignee: Set(assignee),
            done_at: Set(is_done.then(|| Utc::now().into())),
            erase_at: Set(erase_at.map(Into::into)),
            ..Default::default()
        })
        .filter(entries::Column::Id.eq(own.id))
        .exec(db)
        .await?;
    Ok(())
}

/// Hears of the mail with an answer.
pub(crate) fn hear<'a>(
    db: &'a DatabaseTransaction,
    reply: &'a str,
    outcome: MailOutcome,
) -> Pin<Box<dyn Future<Output = PluginResult<()>> + Send + 'a>> {
    Box::pin(async move {
        let Some(reply) = replies::Entity::find_by_id(reply).one(db).await? else {
            return Ok(());
        };
        let (state, sent_at, failure) = match outcome {
            MailOutcome::Sent => (ReplyState::Sent, Some(Utc::now().into()), None),
            MailOutcome::Failed(reason) => (ReplyState::Failed, None, Some(reason.to_string())),
            MailOutcome::Again => (ReplyState::Sending, None, None),
        };
        replies::Entity::update_many()
            .set(replies::ActiveModel {
                state: Set(state.name().to_string()),
                sent_at: Set(sent_at),
                failure: Set(failure),
                ..Default::default()
            })
            .filter(replies::Column::Id.eq(&reply.id))
            .exec(db)
            .await?;
        // An answer that went out before does not end what someone has opened again, but one
        // that nobody got is no answer.
        match outcome {
            MailOutcome::Sent => Ok(()),
            MailOutcome::Failed(_) if is_last(db, &reply).await? => {
                change_to(db, &reply.entry_id, InquiryState::Working).await
            }
            MailOutcome::Failed(_) => Ok(()),
            // From the history of mails, which only knows this one.
            MailOutcome::Again if has_more(db, &reply.entry_id).await? => Ok(()),
            MailOutcome::Again => change_to(db, &reply.entry_id, InquiryState::Done).await,
        }
    })
}

async fn last_of(db: &impl ConnectionTrait, id: &str) -> PluginResult<Option<replies::Model>> {
    Ok(replies::Entity::find()
        .filter(replies::Column::EntryId.eq(id))
        .order_by_desc(replies::Column::CreatedAt)
        .order_by_desc(replies::Column::Id)
        .one(db)
        .await?)
}

/// Whether nobody has sent another answer since.
async fn is_last(db: &impl ConnectionTrait, reply: &replies::Model) -> PluginResult<bool> {
    let last = last_of(db, &reply.entry_id).await?;
    Ok(last.is_some_and(|last| last.id == reply.id))
}

/// Whether an answer that goes out again leaves something to do: someone is writing another
/// one, or nobody got the last one.
pub(crate) async fn has_more(db: &impl ConnectionTrait, id: &str) -> PluginResult<bool> {
    let entry = entries::Entity::find_by_id(id).one(db).await?;
    let last = last_of(db, id).await?;
    Ok(entry.is_some_and(|entry| entry.draft.is_some())
        || last.is_some_and(|last| ReplyState::of(&last) == ReplyState::Failed))
}

/// What someone asked stays for its own period, but nobody can tell anymore which member it
/// was.
pub(crate) async fn forget_member(
    event: EventEnvelope,
    db: &DatabaseTransaction,
) -> anyhow::Result<()> {
    let id = event.payload.get("memberId").and_then(|id| id.as_str());
    let id = id.ok_or_else(|| anyhow::anyhow!("the event has no member"))?;
    entries::Entity::update_many()
        .set(entries::ActiveModel { member_id: Set(None), ..Default::default() })
        .filter(entries::Column::MemberId.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

fn username_in(event: &EventEnvelope) -> anyhow::Result<&str> {
    let username = event.payload.get("username").and_then(|name| name.as_str());
    username.ok_or_else(|| anyhow::anyhow!("the event has no username"))
}

/// Nobody looks after the inquiries of a deleted account anymore. Those that are done keep it,
/// as it tells who has done them. The activity log has the account only, and not every inquiry.
pub(crate) async fn leave_open(
    event: EventEnvelope,
    db: &DatabaseTransaction,
) -> anyhow::Result<()> {
    entries::Entity::update_many()
        .set(entries::ActiveModel { assignee: Set(None), ..Default::default() })
        .filter(entries::Column::Assignee.eq(username_in(&event)?))
        .filter(entries::Column::State.ne(InquiryState::Done.name()))
        .exec(db)
        .await?;
    Ok(())
}

/// Stands for an account that is long gone, wherever an inquiry has a username.
pub(crate) const FORGOTTEN: &str = "";

/// Someone has got a username that is free again. What another person did with it before is
/// not theirs.
pub(crate) async fn begin_anew(
    event: EventEnvelope,
    db: &DatabaseTransaction,
) -> anyhow::Result<()> {
    use sea_orm::ExprTrait;

    let username = username_in(&event)?;
    forget_names(db, |column| column.eq(username)).await?;
    Ok(())
}

/// Forget the usernames that no account has, and that the activity log has forgotten as well.
pub(crate) async fn forget_long_gone(db: &impl ConnectionTrait) -> PluginResult<()> {
    use sea_orm::ExprTrait;

    let known: Vec<String> =
        auth::people(db).await?.into_iter().map(|person| person.username).collect();
    let known = known.iter().map(String::as_str).chain([FORGOTTEN]).collect::<Vec<_>>();
    Ok(forget_names(db, |column| column.is_not_in(known.iter().copied())).await?)
}

async fn forget_names(
    db: &impl ConnectionTrait,
    which: impl Fn(Expr) -> Expr,
) -> Result<(), DbErr> {
    macro_rules! forget {
        ($($table:ident.$column:ident),*) => {
            $($table::Entity::update_many()
                .col_expr($table::Column::$column, Expr::value(FORGOTTEN))
                .filter(which(Expr::col($table::Column::$column)))
                .exec(db)
                .await?;)*
        };
    }
    forget!(entries.Assignee, entries.DraftBy, replies.Author, notes.Author);
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::{Database, DatabaseConnection, TransactionTrait};
    use serde_json::json;
    use yeollin_plugin::{
        yeollin_core::{migrate_core, set_period},
        Event, EventBus, SubscriberRegistration,
    };

    use super::*;

    async fn site() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        db
    }

    async fn ask(db: &DatabaseConnection, id: &str, number: i32, member: Option<&str>) {
        entries::Entity::insert(entries::ActiveModel {
            keeps_months: Set(to_store(period(db).await.unwrap())),
            id: Set(id.to_string()),
            number: Set(number),
            name: Set("Sky Lark".to_string()),
            email: Set("skylark@example.com".to_string()),
            title: Set("Opening hours".to_string()),
            body: Set("Are you open on Sunday?".to_string()),
            member_id: Set(member.map(String::from)),
            consent: Set("I agree".to_string()),
            consent_details: Set("To answer you".to_string()),
            state: Set(InquiryState::Received.name().to_string()),
            created_at: Set(Utc::now().into()),
            ..Default::default()
        })
        .exec_without_returning(db)
        .await
        .unwrap();
    }

    /// An answer whose mail is on its way, this many minutes after the first.
    async fn answer(db: &DatabaseConnection, id: &str, minutes: i64) {
        replies::Entity::insert(replies::ActiveModel {
            id: Set(id.to_string()),
            entry_id: Set("one".to_string()),
            body: Set("<p>Yes</p>".to_string()),
            author: Set("admin".to_string()),
            state: Set(ReplyState::Sending.name().to_string()),
            created_at: Set((Utc::now() + chrono::Duration::minutes(minutes)).into()),
            sent_at: Set(None),
            failure: Set(None),
        })
        .exec_without_returning(db)
        .await
        .unwrap();
    }

    async fn found(db: &DatabaseConnection, id: &str) -> entries::Model {
        entries::Entity::find_by_id(id).one(db).await.unwrap().unwrap()
    }

    async fn tell(db: &DatabaseConnection, reply: &str, outcome: MailOutcome) {
        let transaction = db.begin().await.unwrap();
        hear(&transaction, reply, outcome).await.unwrap();
        transaction.commit().await.unwrap();
    }

    #[rstest]
    #[case::done(InquiryState::Done, Some(36), true)]
    #[case::done_and_never_erased(InquiryState::Done, None, false)]
    #[case::still_open(InquiryState::Working, Some(36), false)]
    #[tokio::test]
    async fn only_what_is_done_has_a_night(
        #[case] state: InquiryState,
        #[case] months: Option<i32>,
        #[case] has_night: bool,
    ) {
        let db = site().await;
        set_period(&db, PLUGIN_NAME, Period::from(months)).await.unwrap();
        ask(&db, "one", 1, None).await;
        change_to(&db, "one", state).await.unwrap();
        let one = found(&db, "one").await;
        assert_eq!(one.state, state.name());
        assert_eq!(one.done_at.is_some(), state == InquiryState::Done);
        assert_eq!(one.erase_at.is_some(), has_night);
    }

    #[tokio::test]
    async fn the_period_begins_again_only_after_it_was_open() {
        let db = site().await;
        ask(&db, "one", 1, None).await;
        change_to(&db, "one", InquiryState::Done).await.unwrap();
        let first = found(&db, "one").await;
        change_to(&db, "one", InquiryState::Done).await.unwrap();
        assert_eq!(found(&db, "one").await, first);
        change_to(&db, "one", InquiryState::Working).await.unwrap();
        let open = found(&db, "one").await;
        assert_eq!((open.done_at, open.erase_at), (None, None));
        change_to(&db, "one", InquiryState::Done).await.unwrap();
        assert!(found(&db, "one").await.done_at > first.done_at);
    }

    #[rstest]
    #[case::sent(&[("a", MailOutcome::Sent)], "sent", "done")]
    #[case::failed(&[("a", MailOutcome::Failed("noAnswer"))], "failed", "working")]
    #[case::sent_again(&[("a", MailOutcome::Failed("noAnswer")), ("a", MailOutcome::Again)], "sending", "done")]
    #[case::failed_after_another(&[("before", MailOutcome::Failed("noAnswer"))], "sending", "done")]
    #[case::of_something_deleted(&[("gone", MailOutcome::Failed("noAnswer"))], "sending", "done")]
    #[tokio::test]
    async fn an_answer_that_nobody_got_opens_it_again(
        #[case] told: &[(&str, MailOutcome)],
        #[case] reply: &str,
        #[case] state: &str,
    ) {
        let db = site().await;
        ask(&db, "one", 1, None).await;
        answer(&db, "before", 0).await;
        answer(&db, "a", 1).await;
        change_to(&db, "one", InquiryState::Done).await.unwrap();
        for (reply, outcome) in told {
            tell(&db, reply, *outcome).await;
        }
        let own = replies::Entity::find_by_id("a").one(&db).await.unwrap().unwrap();
        assert_eq!((own.state.as_str(), own.sent_at.is_some()), (reply, reply == "sent"));
        assert_eq!(found(&db, "one").await.state, state);
    }

    #[tokio::test]
    async fn a_mail_that_arrives_late_does_not_end_what_someone_opened() {
        let db = site().await;
        ask(&db, "one", 1, None).await;
        answer(&db, "a", 0).await;
        change_to(&db, "one", InquiryState::Working).await.unwrap();
        tell(&db, "a", MailOutcome::Sent).await;
        assert_eq!(found(&db, "one").await.state, "working");
    }

    #[derive(Serialize)]
    struct Erased(serde_json::Value);

    impl Event for Erased {
        const NAME: &'static str = "members.erased";
    }

    #[tokio::test]
    async fn inquiries_stay_without_the_member() {
        let db = site().await;
        for (id, number, member) in [("one", 1, Some("sky")), ("other", 2, Some("sea"))] {
            ask(&db, id, number, member).await;
        }
        let forgets = SubscriberRegistration::inline("forget", ["members.erased"], |event, db| {
            Box::pin(forget_member(event, db))
        });
        let events = EventBus::new(db.clone(), [forgets.for_plugin(PLUGIN_NAME)]).unwrap();
        let mut transaction = events.begin().await.unwrap();
        transaction.emit(&Erased(json!({ "memberId": "sky" }))).await.unwrap();
        transaction.commit().await.unwrap();
        let one = found(&db, "one").await;
        assert_eq!((one.member_id, one.name.as_str()), (None, "Sky Lark"));
        assert_eq!(found(&db, "other").await.member_id.as_deref(), Some("sea"));
    }
}
