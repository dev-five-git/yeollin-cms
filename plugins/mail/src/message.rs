//! Mails that wait, were sent, or could not be.

use std::{future::Future, pin::Pin};

use chrono::{DateTime, Duration, Utc};
use sea_orm::{
    sea_query::Expr, ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait,
    DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    names::unreadable,
    yeollin_core::{random_id, Erasure},
    JobContext, Mail, MailOutcome, MailTemplates, PluginError, PluginResult,
};

use crate::{
    models::messages,
    smtp::{Failure, Reason},
};

/// How long after an attempt the next one follows. After the last one it is over.
const PAUSES: [Duration; 3] = [Duration::minutes(1), Duration::minutes(10), Duration::hours(1)];
/// How long someone can send a mail again that has failed.
const KEPT_TO_SEND: Duration = Duration::days(7);
/// How long the history goes back.
const KEPT: Duration = Duration::days(90);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum MailStatus {
    /// Also while it waits for another attempt.
    Sending,
    /// The server has taken it. Whether it arrived is not known.
    Sent,
    Failed,
    /// It had failed, and its plugin has sent another one instead.
    Replaced,
}

impl MailStatus {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Sending => "sending",
            Self::Sent => "sent",
            Self::Failed => "failed",
            Self::Replaced => "replaced",
        }
    }

    pub(crate) fn of(message: &messages::Model) -> Self {
        match message.status.as_str() {
            "sent" => Self::Sent,
            "failed" => Self::Failed,
            "replaced" => Self::Replaced,
            _ => Self::Sending,
        }
    }
}

/// Takes a mail of any plugin, to be sent once the transaction is done.
///
/// It replaces failed ones about the same. They stay in the history, but nobody can send
/// them as well, and they do not count as failed anymore.
pub(crate) fn take<'a>(
    db: &'a DatabaseTransaction,
    mail: Mail,
) -> Pin<Box<dyn Future<Output = Result<(), PluginError>> + Send + 'a>> {
    Box::pin(async move {
        let now = Utc::now();
        if let Some(about) = &mail.about {
            messages::Entity::update_many()
                .col_expr(messages::Column::Status, Expr::value(MailStatus::Replaced.name()))
                .col_expr(messages::Column::Values, Expr::value(None::<serde_json::Value>))
                .filter(messages::Column::Template.eq(mail.template))
                .filter(messages::Column::About.eq(about))
                .filter(messages::Column::Status.eq(MailStatus::Failed.name()))
                .exec(db)
                .await?;
        }
        messages::ActiveModel {
            id: Set(random_id()),
            template: Set(mail.template.to_string()),
            recipient: Set(mail.to.trim().to_string()),
            person: Set(mail.person),
            about: Set(mail.about),
            locale: Set(mail.locale),
            values: Set(Some(serde_json::to_value(&mail.values).map_err(unreadable)?)),
            status: Set(MailStatus::Sending.name().to_string()),
            attempts: Set(0),
            reason: Set(None),
            next_attempt_at: Set(Some(now.into())),
            useful_until: Set(mail.until.map(Into::into)),
            created_at: Set(now.into()),
            finished_at: Set(None),
        }
        .insert(db)
        .await?;
        Ok(())
    })
}

/// Deletes the mails to someone who is erased, whatever became of them.
pub(crate) fn forget<'a>(
    db: &'a DatabaseTransaction,
    person: &'a str,
) -> Pin<Box<dyn Future<Output = Result<(), PluginError>> + Send + 'a>> {
    Box::pin(async move {
        messages::Entity::delete_many()
            .filter(messages::Column::Person.eq(person))
            .exec(db)
            .await?;
        Ok(())
    })
}

/// Those whose time has come, the oldest first. Mails that are only of use for a while go
/// before all others: a link for half an hour cannot wait behind a thousand notifications.
pub(crate) async fn due(
    db: &impl ConnectionTrait,
    now: DateTime<Utc>,
    most: u64,
) -> Result<Vec<messages::Model>, DbErr> {
    messages::Entity::find()
        .filter(messages::Column::Status.eq(MailStatus::Sending.name()))
        .filter(messages::Column::NextAttemptAt.lte(now))
        .order_by_asc(messages::Column::UsefulUntil.is_null())
        .order_by_asc(messages::Column::NextAttemptAt)
        .order_by_asc(messages::Column::CreatedAt)
        .limit(most)
        .all(db)
        .await
}

/// Whether it is still there and waits. Someone may have deleted what it tells, or ended it,
/// while those before it went out.
pub(crate) async fn still_waits(db: &impl ConnectionTrait, id: &str) -> Result<bool, DbErr> {
    let own = messages::Entity::find_by_id(id)
        .filter(messages::Column::Status.eq(MailStatus::Sending.name()));
    Ok(own.one(db).await?.is_some())
}

/// Whether it is of no use anymore.
pub(crate) fn is_over(message: &messages::Model, now: DateTime<Utc>) -> bool {
    message.useful_until.is_some_and(|until| until <= now)
}

/// When to try again after this many attempts, if at all.
fn next_attempt(
    attempts: i32,
    lasting: bool,
    useful_until: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    if lasting {
        return None;
    }
    let pause = PAUSES.get(usize::try_from(attempts).ok()?.checked_sub(1)?)?;
    Some(now + *pause).filter(|next| useful_until.is_none_or(|until| *next < until))
}

/// Write down how an attempt went, and tell the plugin once it is over. Does nothing if
/// something else has ended the mail.
pub(crate) async fn note(
    db: &DatabaseConnection,
    templates: &MailTemplates,
    message: &messages::Model,
    result: Result<(), &Failure>,
    now: DateTime<Utc>,
) -> PluginResult<()> {
    let attempts = message.attempts + 1;
    let mut change = messages::ActiveModel { attempts: Set(attempts), ..Default::default() };
    let mut outcome = None;
    match result {
        Ok(()) => {
            outcome = Some(MailOutcome::Sent);
            change.status = Set(MailStatus::Sent.name().to_string());
            change.reason = Set(None);
            change.values = Set(None);
            change.next_attempt_at = Set(None);
            change.finished_at = Set(Some(now.into()));
        }
        Err(failure) => {
            let until = message.useful_until.map(|until| until.to_utc());
            let next = next_attempt(attempts, failure.lasting, until, now);
            change.reason = Set(Some(failure.reason.name().to_string()));
            change.next_attempt_at = Set(next.map(Into::into));
            if next.is_none() {
                outcome = Some(MailOutcome::Failed(failure.reason.name()));
                change.status = Set(MailStatus::Failed.name().to_string());
                change.finished_at = Set(Some(now.into()));
                if until.is_some() {
                    // Nobody can send it again, so nothing is left of a link that opens
                    // someone's account.
                    change.values = Set(None);
                }
            }
        }
    }
    let transaction = db.begin().await?;
    let written = messages::Entity::update_many()
        .set(change)
        .filter(messages::Column::Id.eq(&message.id))
        .filter(messages::Column::Status.eq(MailStatus::Sending.name()))
        .exec(&transaction)
        .await?;
    if let Some(outcome) = outcome.filter(|_| written.rows_affected > 0) {
        templates.tell(&transaction, &message.template, message.about.as_deref(), outcome).await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// End every mail that waits, without sending it.
///
/// After a backup is restored, it has mails that wait although they were sent since then.
/// Administrators can still send one again themselves. Plugins hear of theirs, or they would
/// wait for a mail that nobody sends.
pub async fn stop_waiting(db: &DatabaseConnection, templates: &MailTemplates) -> PluginResult<u64> {
    let transaction = db.begin().await?;
    let waiting = messages::Entity::find()
        .filter(messages::Column::Status.eq(MailStatus::Sending.name()))
        .filter(messages::Column::About.is_not_null())
        .all(&transaction)
        .await?;
    let now = Utc::now().fixed_offset();
    let ended = messages::Entity::update_many()
        .col_expr(messages::Column::Status, Expr::value(MailStatus::Failed.name()))
        .col_expr(messages::Column::Reason, Expr::value(Reason::Restored.name()))
        .col_expr(messages::Column::NextAttemptAt, Expr::value(None::<DateTime<Utc>>))
        .col_expr(messages::Column::FinishedAt, Expr::value(now))
        .filter(messages::Column::Status.eq(MailStatus::Sending.name()))
        .exec(&transaction)
        .await?
        .rows_affected;
    forget_values(&transaction, messages::Column::UsefulUntil.is_not_null().into()).await?;
    let outcome = MailOutcome::Failed(Reason::Restored.name());
    for own in waiting {
        templates.tell(&transaction, &own.template, own.about.as_deref(), outcome).await?;
    }
    transaction.commit().await?;
    Ok(ended)
}

pub(crate) async fn after_restore(
    context: JobContext,
    _erased: Vec<Erasure>,
) -> anyhow::Result<()> {
    let ended = stop_waiting(&context.db, &context.mail_templates)
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    if ended > 0 {
        tracing::warn!(ended, "Ended mails that the backup still wanted to send");
    }
    Ok(())
}

/// Of failed mails.
async fn forget_values(db: &impl ConnectionTrait, which: Condition) -> Result<(), DbErr> {
    messages::Entity::update_many()
        .col_expr(messages::Column::Values, Expr::value(None::<serde_json::Value>))
        .filter(messages::Column::Status.eq(MailStatus::Failed.name()))
        .filter(messages::Column::Values.is_not_null())
        .filter(which)
        .exec(db)
        .await?;
    Ok(())
}

/// Forget what nobody may send anymore, and what is too old for the history.
pub(crate) async fn clean(db: &impl ConnectionTrait, now: DateTime<Utc>) -> Result<(), DbErr> {
    let failed_long_ago = messages::Column::FinishedAt.lte(now - KEPT_TO_SEND);
    forget_values(db, Condition::all().add(failed_long_ago)).await?;
    messages::Entity::delete_many()
        .filter(messages::Column::CreatedAt.lt(now - KEPT))
        .filter(messages::Column::Status.ne(MailStatus::Sending.name()))
        .exec(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::{Database, IntoActiveModel, PaginatorTrait};
    use yeollin_plugin::{FirstWords, MailTemplate, MailText, WidgetText};

    use super::*;

    async fn database() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        db
    }

    /// A mail that waits, with something that works for half an hour if it has a link.
    async fn waiting(db: &DatabaseConnection, id: &str, with_a_link: bool) {
        let now = Utc::now();
        let values = [("link", MailText::Link("https://example.com".to_string()))];
        messages::ActiveModel {
            id: Set(id.to_string()),
            template: Set("test".to_string()),
            recipient: Set("skylark@example.com".to_string()),
            person: Set(Some(format!("of-{id}"))),
            about: Set(Some(id.to_string())),
            locale: Set(None),
            values: Set(Some(serde_json::to_value(values).unwrap())),
            status: Set(MailStatus::Sending.name().to_string()),
            attempts: Set(0),
            reason: Set(None),
            next_attempt_at: Set(Some(now.into())),
            useful_until: Set(with_a_link.then(|| (now + Duration::minutes(30)).into())),
            created_at: Set(now.into()),
            finished_at: Set(None),
        }
        .insert(db)
        .await
        .unwrap();
    }

    async fn found(db: &DatabaseConnection, id: &str) -> messages::Model {
        messages::Entity::find_by_id(id).one(db).await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn what_cannot_wait_goes_first() {
        let db = database().await;
        for id in ["alert-1", "alert-2", "reset"] {
            waiting(&db, id, id == "reset").await;
        }
        let first = due(&db, Utc::now(), 2).await.unwrap();
        let ids: Vec<_> = first.iter().map(|message| message.id.as_str()).collect();
        assert_eq!(ids, ["reset", "alert-1"]);
    }

    #[tokio::test]
    async fn nothing_is_left_of_mails_to_someone_who_is_erased() {
        let db = database().await;
        for id in ["waits", "sent", "other"] {
            waiting(&db, id, false).await;
        }
        note(&db, &MailTemplates::default(), &found(&db, "sent").await, Ok(()), Utc::now()).await.unwrap();
        let transaction = db.begin().await.unwrap();
        for person in ["of-waits", "of-sent"] {
            forget(&transaction, person).await.unwrap();
        }
        transaction.commit().await.unwrap();
        let left = messages::Entity::find().all(&db).await.unwrap();
        assert_eq!(left.iter().map(|own| own.id.as_str()).collect::<Vec<_>>(), ["other"]);
        // Nor does it go out if it was about to.
        assert!(!still_waits(&db, "waits").await.unwrap());
        assert!(still_waits(&db, "other").await.unwrap());
    }

    /// Writes what it hears into another mail, and then fails if that is what it is about.
    fn hear<'a>(
        db: &'a DatabaseTransaction,
        about: &'a str,
        outcome: MailOutcome,
    ) -> Pin<Box<dyn Future<Output = PluginResult<()>> + Send + 'a>> {
        Box::pin(async move {
            messages::Entity::update_many()
                .col_expr(messages::Column::Recipient, Expr::value(format!("{about}: {outcome:?}")))
                .filter(messages::Column::Id.eq("heard"))
                .exec(db)
                .await?;
            if about == "fails" { Err(PluginError::internal()) } else { Ok(()) }
        })
    }

    #[rstest]
    #[case::sent("mail", None, "sent", "mail: Sent")]
    #[case::tried_again_later("mail", Some(false), "sending", "nothing")]
    #[case::failed("mail", Some(true), "failed", "mail: Failed(\"failed\")")]
    #[case::plugin_that_fails("fails", None, "sent", "nothing")]
    #[tokio::test]
    async fn plugins_hear_what_became_of_their_mails(
        #[case] id: &str,
        #[case] lasting: Option<bool>,
        #[case] status: &str,
        #[case] heard: &str,
    ) {
        let db = database().await;
        for id in [id, "heard"] {
            waiting(&db, id, false).await;
        }
        let mut silent = found(&db, "heard").await.into_active_model();
        silent.recipient = Set("nothing".to_string());
        silent.update(&db).await.unwrap();
        let (text, words) = (WidgetText::new("Test", "시험"), FirstWords { subject: "", body: "" });
        let template = MailTemplate::new("test", text.clone(), text, words, words).heard_by(hear);
        let templates = MailTemplates::new(vec![template]);
        let failure =
            lasting.map(|lasting| Failure { reason: Reason::Failed, lasting, reply: None });
        let result = failure.as_ref().map_or(Ok(()), Err);
        let before = found(&db, id).await;
        note(&db, &templates, &before, result, Utc::now()).await.unwrap();
        // Also if the plugin fails, or the mail would go out again.
        assert_eq!(found(&db, id).await.status, status);
        assert_eq!(found(&db, "heard").await.recipient, heard);
        // Only once, whatever comes after the end.
        if status != "sending" {
            let failure = Failure { reason: Reason::Failed, lasting: true, reply: None };
            note(&db, &templates, &before, Err(&failure), Utc::now()).await.unwrap();
            assert_eq!(found(&db, "heard").await.recipient, heard);
        }
    }

    #[tokio::test]
    async fn plugins_hear_that_a_restored_backup_stopped_their_mails() {
        let db = database().await;
        waiting(&db, "mail", false).await;
        waiting(&db, "heard", false).await;
        let own = messages::ActiveModel { about: Set(None), ..Default::default() };
        let heard = messages::Entity::update_many().set(own);
        heard.filter(messages::Column::Id.eq("heard")).exec(&db).await.unwrap();
        let (text, words) = (WidgetText::new("Test", "시험"), FirstWords { subject: "", body: "" });
        let template = MailTemplate::new("test", text.clone(), text, words, words).heard_by(hear);
        let templates = MailTemplates::new(vec![template]);
        assert_eq!(stop_waiting(&db, &templates).await.unwrap(), 2);
        assert_eq!(found(&db, "heard").await.recipient, "mail: Failed(\"restored\")");
        // Not again if someone calls it twice.
        assert_eq!(stop_waiting(&db, &templates).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn another_mail_about_the_same_replaces_the_one_that_failed() {
        let db = database().await;
        let failure = Failure { reason: Reason::UnknownAddress, lasting: true, reply: None };
        for id in ["reply", "other"] {
            waiting(&db, id, false).await;
            let message = found(&db, id).await;
            note(&db, &MailTemplates::default(), &message, Err(&failure), Utc::now()).await.unwrap();
        }
        let transaction = db.begin().await.unwrap();
        let another = Mail {
            template: "test",
            to: "skylark@example.com".to_string(),
            locale: None,
            values: vec![],
            until: None,
            person: None,
            about: Some("reply".to_string()),
        };
        take(&transaction, another).await.unwrap();
        transaction.commit().await.unwrap();
        for (id, status) in [("reply", MailStatus::Replaced), ("other", MailStatus::Failed)] {
            let message = found(&db, id).await;
            assert_eq!(MailStatus::of(&message), status);
            assert_eq!(message.values.is_none(), status == MailStatus::Replaced, "{id}");
        }
        assert_eq!(due(&db, Utc::now(), 10).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn nothing_goes_out_twice_after_a_backup_is_restored() {
        let db = database().await;
        waiting(&db, "alert", false).await;
        waiting(&db, "reset", true).await;
        assert_eq!(due(&db, Utc::now(), 10).await.unwrap().len(), 2);
        assert_eq!(stop_waiting(&db, &MailTemplates::default()).await.unwrap(), 2);
        assert!(due(&db, Utc::now() + Duration::days(1), 10).await.unwrap().is_empty());
        for (id, is_kept) in [("alert", true), ("reset", false)] {
            let message = found(&db, id).await;
            assert_eq!(MailStatus::of(&message), MailStatus::Failed);
            assert_eq!(message.reason.as_deref(), Some("restored"));
            // Administrators can send it themselves, but no link that opens an account.
            assert_eq!(message.values.is_some(), is_kept, "{id}");
        }
        // Whatever was under way when it ended does not change that.
        let message = messages::Model { status: "sending".to_string(), ..found(&db, "alert").await };
        note(&db, &MailTemplates::default(), &message, Ok(()), Utc::now()).await.unwrap();
        assert_eq!(MailStatus::of(&found(&db, "alert").await), MailStatus::Failed);
    }

    #[tokio::test]
    async fn what_mails_say_is_forgotten_as_soon_as_it_can_be() {
        let db = database().await;
        for (id, with_a_link) in [("sent", false), ("failed", false), ("link", true)] {
            waiting(&db, id, with_a_link).await;
        }
        let now = Utc::now();
        let failure = Failure { reason: Reason::UnknownAddress, lasting: true, reply: None };
        note(&db, &MailTemplates::default(), &found(&db, "sent").await, Ok(()), now).await.unwrap();
        for id in ["failed", "link"] {
            note(&db, &MailTemplates::default(), &found(&db, id).await, Err(&failure), now).await.unwrap();
        }
        let kept = async |id: &str| found(&db, id).await.values.is_some();
        assert_eq!((kept("sent").await, kept("failed").await, kept("link").await), (false, true, false));
        clean(&db, now + Duration::days(6)).await.unwrap();
        assert!(kept("failed").await);
        clean(&db, now + Duration::days(7)).await.unwrap();
        assert!(!kept("failed").await);
        clean(&db, now + Duration::days(91)).await.unwrap();
        assert_eq!(messages::Entity::find().count(&db).await.unwrap(), 0);
    }

    #[rstest]
    #[case::first(1, false, None, Some(1))]
    #[case::second(2, false, None, Some(10))]
    #[case::third(3, false, None, Some(60))]
    #[case::fourth(4, false, None, None)]
    #[case::of_no_use(1, true, None, None)]
    #[case::link_that_still_works(2, false, Some(29), Some(10))]
    #[case::link_that_ends_before(3, false, Some(19), None)]
    fn mails_are_tried_four_times(
        #[case] attempts: i32,
        #[case] lasting: bool,
        #[case] useful_minutes: Option<i64>,
        #[case] pause: Option<i64>,
    ) {
        let now = Utc::now();
        let after = |minutes: Option<i64>| minutes.map(|minutes| now + Duration::minutes(minutes));
        assert_eq!(next_attempt(attempts, lasting, after(useful_minutes), now), after(pause));
    }
}
