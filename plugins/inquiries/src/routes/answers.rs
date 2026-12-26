//! Answers to inquiries, which go out by mail.
//!
//! Several administrators may write at once, and a mail cannot be taken back. So a request
//! says what its screen knows, and an answer that has an `outcome` other than `done` has
//! changed nothing, but tells what is there now. It is no error, as the screen needs all of
//! it, and opening the inquiry once more would be on record.

use axum::{extract::Path, Extension, Json};
use chrono::{NaiveDate, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, Set,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{random_id, EventTransaction, RichText},
    Authorize, CurrentUser, EventBus, Mail, MailState, MailText, Mailer, PluginError, PluginResult,
    Seal,
};

use super::{draft_of, find, InquiryDraft, InquiryReply};
use crate::{
    audit::{ReplySent, ReplySentAgain},
    mails,
    models::{entries, replies},
    state::{change_to, end_now, has_more, InquiryState, ReplyState},
};

const MAX_ANSWER_CHARS: usize = 10_000;
/// How requests call what they make.
const MADE: &str = "inquiries/answers";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum AnswerOutcome {
    Done,
    /// Someone else has saved a draft since. Ask before it is lost, and send the request again
    /// with the new `draftRevision`.
    DraftChanged,
    /// Someone else has sent an answer since. Show it, and send the request again with the new
    /// `lastReplyId` for another one.
    Answered,
    /// The mail with the last answer could not be sent. Correct that one, and send it again.
    LastFailed,
    /// The same request has sent an answer before, with another text. It stays as it is.
    AlreadySent,
}

/// What came of a request, and what is there now.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct AnswerResponse {
    pub outcome: AnswerOutcome,
    /// The oldest first.
    pub replies: Vec<InquiryReply>,
    pub draft: Option<InquiryDraft>,
    pub draft_revision: i32,
    pub state: InquiryState,
    /// Username. Nothing if whoever looked after it has no account anymore.
    pub assignee: Option<String>,
    /// Day on which the inquiry is erased.
    pub erase_on: Option<NaiveDate>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SaveDraftRequest {
    pub inquiry_id: String,
    /// Nothing is left of the draft if it is empty.
    pub body: RichText,
    /// Of the draft that the screen has.
    pub draft_revision: i32,
    /// The answer whose mail has failed, if the draft has its text. Left out for another answer.
    pub reply_id: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SendAnswerRequest {
    pub inquiry_id: String,
    pub body: RichText,
    /// Of the draft that the screen has. The draft is gone after this.
    pub draft_revision: i32,
    /// The last answer that the screen has. Left out if it has none.
    pub last_reply_id: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SendAgainRequest {
    /// The corrected text. When left out, the answer goes out as it is, and a draft stays.
    pub body: Option<RichText>,
    /// Of the draft that the screen has. The draft is gone after a corrected text.
    pub draft_revision: Option<i32>,
}

pub(super) async fn all_replies(
    db: &impl ConnectionTrait,
    entry_id: &str,
) -> PluginResult<Vec<replies::Model>> {
    Ok(replies::Entity::find()
        .filter(replies::Column::EntryId.eq(entry_id))
        .order_by_asc(replies::Column::CreatedAt)
        .order_by_asc(replies::Column::Id)
        .all(db)
        .await?)
}

async fn answer(
    db: &impl ConnectionTrait,
    entry_id: &str,
    outcome: AnswerOutcome,
) -> PluginResult<Json<AnswerResponse>> {
    let (own, clock) = (find(db, entry_id).await?, Clock::read(db).await?);
    let replies = all_replies(db, entry_id).await?;
    Ok(Json(AnswerResponse {
        outcome,
        replies: replies.into_iter().map(InquiryReply::from).collect(),
        draft: draft_of(&own),
        draft_revision: own.draft_revision,
        state: InquiryState::of(&own),
        assignee: own.assignee,
        erase_on: own.erase_at.map(|night| clock.day_of(night.to_utc())),
    }))
}

fn checked(body: &RichText, needed: bool) -> PluginResult<()> {
    let problem = match body.plain_text().chars().count() {
        _ if needed && body.is_empty() => "missing",
        length if length > MAX_ANSWER_CHARS => "tooLong",
        _ => return Ok(()),
    };
    Err(PluginError::invalid_fields([("body", problem)]))
}

async fn set_draft(
    db: &impl ConnectionTrait,
    entry: &entries::Model,
    draft: Option<(&RichText, &str)>,
    reply_id: Option<String>,
) -> PluginResult<()> {
    let own = entries::ActiveModel {
        draft: Set(draft.map(|(body, _)| body.as_html().to_string())),
        draft_by: Set(draft.map(|(_, by)| by.to_string())),
        draft_at: Set(draft.map(|_| Utc::now().into())),
        draft_for: Set(reply_id.filter(|_| draft.is_some())),
        draft_revision: Set(entry.draft_revision + 1),
        ..Default::default()
    };
    let one = entries::Entity::update_many().set(own).filter(entries::Column::Id.eq(&entry.id));
    one.exec(db).await?;
    Ok(())
}

/// Keep an answer without sending it. All administrators write the same draft. Someone works
/// on the inquiry from then on, also if it was done.
#[vespera::route(put, path = "/draft", tags = ["inquiries"])]
pub async fn save_inquiry_draft(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SaveDraftRequest>,
) -> Result<Json<AnswerResponse>, PluginError> {
    current.require_staff()?;
    checked(&request.body, false)?;
    let transaction = events.begin().await?;
    let db = transaction.connection();
    let entry = find(db, &request.inquiry_id).await?;
    let body = (!request.body.is_empty()).then_some(&request.body);
    // Such as a request that comes again, because only the answer got lost.
    if entry.draft.as_deref() == body.map(RichText::as_html) {
        return answer(db, &entry.id, AnswerOutcome::Done).await;
    }
    if entry.draft_revision != request.draft_revision {
        return answer(db, &entry.id, AnswerOutcome::DraftChanged).await;
    }
    set_draft(db, &entry, body.map(|body| (body, current.sub.as_str())), request.reply_id).await?;
    if body.is_some() {
        change_to(db, &entry.id, InquiryState::Working).await?;
    }
    let now = answer(db, &entry.id, AnswerOutcome::Done).await?;
    transaction.commit().await?;
    Ok(now)
}

/// Nobody can take back what was sent, so nothing waits for a server that is not there yet.
fn check_mail(state: Option<MailState>) -> PluginResult<()> {
    let refuse = |code, message: &str| Err(PluginError::conflict(message).with_code(code));
    match state {
        Some(MailState::Ready) => Ok(()),
        Some(MailState::NeedsPassword) => {
            refuse("NO_PASSWORD", "Someone has to enter the password for mails again")
        }
        _ => refuse("NO_SETTINGS", "Nobody has set up a server for mails yet"),
    }
}

/// Hand the mail in.
async fn deliver(
    transaction: &EventTransaction,
    mailer: Mailer,
    entry: &entries::Model,
    reply_id: &str,
    body: RichText,
) -> PluginResult<()> {
    let db = transaction.connection();
    let mail = Mail {
        template: mails::REPLY,
        to: entry.email.clone(),
        locale: entry.locale.clone(),
        values: vec![
            (mails::NAME, MailText::Plain(entry.name.clone())),
            (mails::TITLE, MailText::Plain(entry.title.clone())),
            (mails::ANSWER, MailText::Formatted(body)),
        ],
        until: None,
        person: Some(entry.id.clone()),
        about: Some(reply_id.to_string()),
    };
    mailer.send(db, mail).await
}

/// What has become of the answers to an inquiry, for a screen that waits for its mails. Nothing
/// here is from whoever asked, so it is not on record like opening the inquiry.
#[vespera::route(get, path = "/{id}", tags = ["inquiries"])]
pub async fn get_inquiry_answers(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<AnswerResponse>, PluginError> {
    current.require_staff()?;
    answer(events.database(), &id, AnswerOutcome::Done).await
}

/// Send an answer. With an `Idempotency-Key` the same request sends only one mail.
#[vespera::route(post, tags = ["inquiries"])]
pub async fn send_inquiry_answer(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SendAnswerRequest>,
) -> Result<Json<AnswerResponse>, PluginError> {
    current.require_staff()?;
    checked(&request.body, true)?;
    // Before the transaction, which may have the only connection there is.
    let mail_state = mailer.state(events.database(), &seal).await?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let entry = find(db, &request.inquiry_id).await?;
    let before = all_replies(db, &entry.id).await?;
    if let Some(made) = transaction.made_before(MADE, &current.sub).await? {
        if let Some(own) = before.iter().find(|own| own.id == made.record_id) {
            let outcome = match own.body == request.body.as_html() {
                true => AnswerOutcome::Done,
                false => AnswerOutcome::AlreadySent,
            };
            return answer(db, &entry.id, outcome).await;
        }
    }
    let last = before.last();
    if last.map(|own| &own.id) != request.last_reply_id.as_ref() {
        return answer(db, &entry.id, AnswerOutcome::Answered).await;
    }
    if last.is_some_and(|own| ReplyState::of(own) == ReplyState::Failed) {
        return answer(db, &entry.id, AnswerOutcome::LastFailed).await;
    }
    if entry.draft_revision != request.draft_revision {
        return answer(db, &entry.id, AnswerOutcome::DraftChanged).await;
    }
    check_mail(mail_state)?;

    let id = random_id();
    replies::ActiveModel {
        id: Set(id.clone()),
        entry_id: Set(entry.id.clone()),
        body: Set(request.body.as_html().to_string()),
        author: Set(current.sub.clone()),
        state: Set(ReplyState::Sending.name().to_string()),
        created_at: Set(Utc::now().into()),
        sent_at: Set(None),
        failure: Set(None),
    }
    .insert(db)
    .await?;
    if entry.draft.is_some() {
        set_draft(db, &entry, None, None).await?;
    }
    deliver(&transaction, mailer, &entry, &id, request.body).await?;
    end_now(db, &entry.id).await?;
    transaction.made(MADE, &current.sub, &id).await?;
    transaction.emit(&ReplySent { actor: current.sub, number: entry.number }).await?;
    let now = answer(transaction.connection(), &entry.id, AnswerOutcome::Done).await?;
    transaction.commit().await?;
    Ok(now)
}

/// Send an answer again whose mail has failed. The person sees another text from then on. As
/// it was, it keeps its place among the answers, and what someone is writing meanwhile stays,
/// as when an administrator sends it from the history of mails.
#[vespera::route(post, path = "/{id}/send", tags = ["inquiries"])]
pub async fn send_inquiry_answer_again(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<SendAgainRequest>,
) -> Result<Json<AnswerResponse>, PluginError> {
    current.require_staff()?;
    if let Some(body) = &request.body {
        checked(body, true)?;
    }
    let mail_state = mailer.state(events.database(), &seal).await?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let gone = || PluginError::not_found("Answer not found").with_code("UNKNOWN_ANSWER");
    let own = replies::Entity::find_by_id(&id).one(db).await?.ok_or_else(gone)?;
    if ReplyState::of(&own) != ReplyState::Failed {
        // It is on its way, or has arrived. Another text needs another mail.
        let outcome = match request.body.is_none_or(|body| own.body == body.as_html()) {
            true => AnswerOutcome::Done,
            false => AnswerOutcome::AlreadySent,
        };
        return answer(db, &own.entry_id, outcome).await;
    }
    let entry = find(db, &own.entry_id).await?;
    if request.body.is_some() && request.draft_revision != Some(entry.draft_revision) {
        return answer(db, &entry.id, AnswerOutcome::DraftChanged).await;
    }
    check_mail(mail_state)?;
    let mut change = replies::ActiveModel {
        state: Set(ReplyState::Sending.name().to_string()),
        failure: Set(None),
        ..Default::default()
    };
    if let Some(body) = &request.body {
        change.body = Set(body.as_html().to_string());
        change.author = Set(current.sub.clone());
        change.created_at = Set(Utc::now().into());
    }
    let one = replies::Entity::update_many().set(change).filter(replies::Column::Id.eq(&id));
    one.exec(db).await?;
    if request.body.is_some() && entry.draft.is_some() {
        set_draft(db, &entry, None, None).await?;
    }
    let body = request.body.unwrap_or_else(|| RichText::from_html(&own.body));
    deliver(&transaction, mailer, &entry, &id, body).await?;
    if !has_more(db, &entry.id).await? {
        end_now(db, &entry.id).await?;
    }
    transaction.emit(&ReplySentAgain { actor: current.sub, number: entry.number }).await?;
    let now = answer(transaction.connection(), &entry.id, AnswerOutcome::Done).await?;
    transaction.commit().await?;
    Ok(now)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::{DatabaseConnection, DatabaseTransaction};
    use yeollin_plugin::{yeollin_core::requested_as, MailCarrier, MailOutcome};

    use super::*;
    use crate::{models::notes, routes::tests::Site, state::hear};

    const NUMBER: &str = "0b6f0b1e-7d0c-4f8e";

    /// Writes each mail into the notes, where the test finds it.
    fn mailer() -> Mailer {
        fn take<'a>(
            db: &'a DatabaseTransaction,
            mail: Mail,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = PluginResult<()>> + Send + 'a>>
        {
            Box::pin(async move {
                let text = mail.values.iter().map(|(name, text)| match text {
                    MailText::Plain(text) => format!("{name}={text}"),
                    MailText::Formatted(text) => format!("{name}={}", text.as_html()),
                    _ => name.to_string(),
                });
                notes::ActiveModel {
                    entry_id: Set(mail.person.unwrap()),
                    author: Set(format!("mail to {}", mail.to)),
                    text: Set(text.collect::<Vec<_>>().join("; ")),
                    created_at: Set(Utc::now().into()),
                    ..Default::default()
                }
                .insert(db)
                .await?;
                Ok(())
            })
        }
        /// Asks the database like the real one, which waits forever inside of a transaction.
        fn tell<'a>(
            db: &'a DatabaseConnection,
            seal: &'a Seal,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = PluginResult<MailState>> + Send + 'a>>
        {
            let _ = seal;
            Box::pin(async move {
                let own = notes::Entity::find().filter(notes::Column::Author.eq("state"));
                Ok(match own.one(db).await?.map(|own| own.text).as_deref() {
                    Some("none") => MailState::NotSetUp,
                    Some("password") => MailState::NeedsPassword,
                    _ => MailState::Ready,
                })
            })
        }
        fn forget<'a>(
            _: &'a DatabaseTransaction,
            _: &'a str,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = PluginResult<()>> + Send + 'a>>
        {
            Box::pin(async { Ok(()) })
        }
        Mailer::new(Some(MailCarrier { take, forget, state: tell }))
    }

    fn who(name: &str) -> Extension<CurrentUser> {
        Extension(CurrentUser { sub: name.to_string(), role: Some("user".to_string()), data: None })
    }

    fn html(text: &str) -> String {
        format!("<p>{text}</p>")
    }

    impl Site {
        async fn save(&self, name: &str, text: &str, draft_revision: i32) -> AnswerResponse {
            self.save_for(None, name, text, draft_revision).await
        }

        async fn save_for(
            &self,
            reply_id: Option<&str>,
            name: &str,
            text: &str,
            draft_revision: i32,
        ) -> AnswerResponse {
            let request = SaveDraftRequest {
                inquiry_id: "group".to_string(),
                body: RichText::from_html(text),
                draft_revision,
                reply_id: reply_id.map(String::from),
            };
            let events = Extension(self.events.clone());
            save_inquiry_draft(events, who(name), Json(request)).await.unwrap().0
        }

        async fn send_with(
            &self,
            state: MailState,
            name: &str,
            text: &str,
            draft_revision: i32,
            last: Option<&str>,
        ) -> PluginResult<AnswerResponse> {
            let request = SendAnswerRequest {
                inquiry_id: "group".to_string(),
                body: RichText::from_html(text),
                draft_revision,
                last_reply_id: last.map(String::from),
            };
            let (events, seal) = (Extension(self.events.clone()), Extension(Seal::default()));
            let own = match state {
                MailState::Ready => "ready",
                MailState::NotSetUp => "none",
                MailState::NeedsPassword => "password",
            };
            notes::Entity::delete_many()
                .filter(notes::Column::Author.eq("state"))
                .exec(self.db())
                .await
                .unwrap();
            notes::ActiveModel {
                entry_id: Set("none".to_string()),
                author: Set("state".to_string()),
                text: Set(own.to_string()),
                created_at: Set(Utc::now().into()),
                ..Default::default()
            }
            .insert(self.db())
            .await
            .unwrap();
            let mailer = Extension(mailer());
            Ok(send_inquiry_answer(events, mailer, seal, who(name), Json(request)).await?.0)
        }

        async fn send(&self, name: &str, text: &str, revision: i32, last: Option<&str>) -> AnswerResponse {
            self.send_with(MailState::Ready, name, text, revision, last).await.unwrap()
        }

        async fn send_again(&self, id: &str, text: Option<&str>) -> AnswerResponse {
            let now = find(self.db(), "group").await.unwrap().draft_revision;
            self.send_again_with(id, text, now).await
        }

        async fn send_again_with(
            &self,
            id: &str,
            text: Option<&str>,
            draft_revision: i32,
        ) -> AnswerResponse {
            let body = text.map(RichText::from_html);
            let request = SendAgainRequest {
                draft_revision: body.is_some().then_some(draft_revision),
                body,
            };
            let (events, seal) = (Extension(self.events.clone()), Extension(Seal::default()));
            let (mailer, id) = (Extension(mailer()), Path(id.to_string()));
            let sent = send_inquiry_answer_again(events, mailer, seal, who("lee"), id, Json(request));
            sent.await.unwrap().0
        }

        async fn mail_ends(&self, id: &str, outcome: MailOutcome) {
            let transaction = self.events.begin().await.unwrap();
            hear(transaction.connection(), id, outcome).await.unwrap();
            transaction.commit().await.unwrap();
        }

        async fn mails(&self) -> Vec<String> {
            let mails = notes::Entity::find().filter(notes::Column::Author.starts_with("mail"));
            let all = mails.order_by_asc(notes::Column::Id).all(self.db()).await;
            all.unwrap().into_iter().map(|own| format!("{}: {}", own.author, own.text)).collect()
        }
    }

    #[tokio::test]
    async fn waiting_for_a_mail_is_not_on_record() {
        let site = Site::new().await;
        site.reply("group", "answer", "failed", 0).await;
        let before = site.log().await;
        let ask = |id: &str| {
            get_inquiry_answers(Extension(site.events.clone()), who("kim"), Path(id.to_string()))
        };
        let now = ask("group").await.unwrap().0;
        assert_eq!((now.outcome, now.replies.len()), (AnswerOutcome::Done, 1));
        assert_eq!(now.replies[0].state, ReplyState::Failed);
        assert!(ask("nothing").await.is_err());
        assert_eq!(site.log().await, before);
    }

    #[tokio::test]
    async fn an_answer_goes_out_without_what_the_person_wrote() {
        let site = Site::new().await;
        let draft = site.save("lee", &html("초안"), 0).await;
        assert_eq!((draft.outcome, draft.state), (AnswerOutcome::Done, InquiryState::Working));
        let own = draft.draft.unwrap();
        assert_eq!((own.body, own.saved_by), (html("초안"), "lee".to_string()));

        let sent = site.send("kim", &html("답변"), draft.draft_revision, None).await;
        assert_eq!((sent.outcome, sent.state), (AnswerOutcome::Done, InquiryState::Done));
        assert!(sent.draft.is_none());
        assert_eq!((sent.replies[0].author.as_str(), sent.replies[0].state), ("kim", ReplyState::Sending));
        let mail = "mail to group@example.com: name=김하늘; inquiry-title=단체 관람 Tour; answer=<p>답변</p>";
        assert_eq!(site.mails().await, [mail]);
        assert_eq!(site.log().await, [("inquiries.answered".to_string(), Some("2".to_string()))]);
    }

    #[rstest]
    #[case::same_text("답변", AnswerOutcome::Done)]
    #[case::corrected_since("고친 답변", AnswerOutcome::AlreadySent)]
    #[tokio::test]
    async fn the_same_request_sends_one_mail(#[case] text: &str, #[case] outcome: AnswerOutcome) {
        let site = Site::new().await;
        let first = html("답변");
        requested_as(NUMBER.to_string(), site.send("kim", &first, 0, None)).await;
        let again = html(text);
        let second = requested_as(NUMBER.to_string(), site.send("kim", &again, 0, None)).await;
        assert_eq!(second.outcome, outcome);
        assert_eq!(second.replies.len(), 1);
        assert_eq!(second.replies[0].body, first, "nobody changes what was sent");
        assert_eq!(site.mails().await.len(), 1);
    }

    #[tokio::test]
    async fn nobody_writes_over_the_draft_of_someone_else() {
        let site = Site::new().await;
        // Both have opened it before anyone saved.
        let lee = site.save("lee", &html("이"), 0).await;
        let kim = site.save("kim", &html("김"), 0).await;
        assert_eq!(kim.outcome, AnswerOutcome::DraftChanged);
        assert_eq!(kim.draft.unwrap().body, html("이"));
        let kim = site.send("kim", &html("김"), 0, None).await;
        assert_eq!(kim.outcome, AnswerOutcome::DraftChanged);
        assert!(site.mails().await.is_empty(), "a mail cannot be taken back");
        // The same text once more, as only the answer got lost.
        assert_eq!(site.save("lee", &html("이"), 0).await.outcome, AnswerOutcome::Done);
        // They send it all the same.
        let kim = site.send("kim", &html("김"), lee.draft_revision, None).await;
        assert_eq!(kim.outcome, AnswerOutcome::Done);
        // Whoever still has the draft on the screen does not bring it back.
        let lee = site.save("lee", &html("이 둘"), lee.draft_revision).await;
        assert_eq!((lee.outcome, lee.draft.is_none()), (AnswerOutcome::DraftChanged, true));
    }

    #[tokio::test]
    async fn another_answer_has_to_know_the_last_one() {
        let site = Site::new().await;
        let lee = site.send("lee", &html("먼저"), 0, None).await;
        let kim = site.send("kim", &html("나중"), 0, None).await;
        assert_eq!((kim.outcome, kim.replies.len()), (AnswerOutcome::Answered, 1));
        let last = lee.replies[0].id.as_str();
        let kim = site.send("kim", &html("나중"), 0, Some(last)).await;
        assert_eq!((kim.outcome, kim.replies.len()), (AnswerOutcome::Done, 2));
        assert_eq!(kim.replies[1].author, "kim");
    }

    #[rstest]
    #[case::as_it_was(None, "답변", "kim")]
    #[case::corrected(Some("고친 답변"), "고친 답변", "lee")]
    #[tokio::test]
    async fn an_answer_that_nobody_got_can_be_corrected(
        #[case] text: Option<&str>,
        #[case] sent: &str,
        #[case] author: &str,
    ) {
        let site = Site::new().await;
        let first = site.send("kim", &html("답변"), 0, None).await;
        let id = first.replies[0].id.as_str();
        // On its way nobody changes it.
        let early = site.send_again(id, Some(&html("다른 글"))).await;
        assert_eq!(early.outcome, AnswerOutcome::AlreadySent);

        site.mail_ends(id, MailOutcome::Failed("noAnswer")).await;
        let failed = site.open("group").await.unwrap();
        assert_eq!(failed.replies[0].failure.as_deref(), Some("noAnswer"));
        let other = site.send("kim", &html("추가"), 0, Some(id)).await;
        assert_eq!((other.outcome, other.state), (AnswerOutcome::LastFailed, InquiryState::Working));

        let text = text.map(html);
        let again = site.send_again(id, text.as_deref()).await;
        assert_eq!((again.outcome, again.state), (AnswerOutcome::Done, InquiryState::Done));
        assert_eq!(again.replies.len(), 1);
        let own = &again.replies[0];
        assert_eq!(own.failure, None);
        assert_eq!((own.body.as_str(), own.author.as_str()), (html(sent).as_str(), author));
        assert_eq!(site.mails().await.len(), 2);
        // Once more, as only the answer got lost.
        assert_eq!(site.send_again(id, text.as_deref()).await.outcome, AnswerOutcome::Done);
        site.mail_ends(id, MailOutcome::Sent).await;
        let late = site.send_again(id, Some(&html("다른 글"))).await;
        assert_eq!(late.outcome, AnswerOutcome::AlreadySent);
        assert_eq!(site.mails().await.len(), 2);
    }

    #[tokio::test]
    async fn a_draft_goes_with_the_answer_that_is_sent_again() {
        let site = Site::new().await;
        let first = site.send("kim", &html("답변"), 0, None).await;
        let id = first.replies[0].id.as_str();
        site.mail_ends(id, MailOutcome::Failed("noAnswer")).await;
        let kim = site.save("kim", &html("고친 답변"), 0).await;

        // Someone else has written on since.
        let lee = site.save("lee", &html("이가 고친 답변"), kim.draft_revision).await;
        let text = html("고친 답변");
        let early = site.send_again_with(id, Some(&text), kim.draft_revision).await;
        assert_eq!(early.outcome, AnswerOutcome::DraftChanged);
        assert_eq!(early.draft.unwrap().body, html("이가 고친 답변"));
        assert_eq!(site.mails().await.len(), 1, "a mail cannot be taken back");

        let sent = site.send_again_with(id, Some(&text), lee.draft_revision).await;
        assert_eq!((sent.outcome, sent.state), (AnswerOutcome::Done, InquiryState::Done));
        assert!(sent.draft.is_none(), "nobody sends it as another answer");
    }

    #[tokio::test]
    async fn a_draft_knows_the_failed_answer_that_it_has() {
        let site = Site::new().await;
        let first = site.send("kim", &html("답변"), 0, None).await;
        let id = first.replies[0].id.as_str();
        site.mail_ends(id, MailOutcome::Failed("noAnswer")).await;
        let reply_of = |own: AnswerResponse| own.draft.and_then(|draft| draft.reply_id);
        let other = site.save("lee", &html("추가"), 0).await;
        let revision = other.draft_revision;
        assert_eq!(reply_of(other), None);
        let own = site.save_for(Some(id), "lee", &html("답변과 추가"), revision).await;
        let revision = own.draft_revision;
        assert_eq!(reply_of(own).as_deref(), Some(id));
        let none = site.save_for(Some(id), "lee", "", revision).await;
        assert_eq!((none.draft.is_none(), find(site.db(), "group").await.unwrap().draft_for), (true, None));
    }

    #[rstest]
    #[case::with_a_draft(true, InquiryState::Working)]
    #[case::without(false, InquiryState::Done)]
    #[tokio::test]
    async fn an_older_answer_goes_out_as_it_is(#[case] has_draft: bool, #[case] state: InquiryState) {
        let site = Site::new().await;
        let first = site.send("kim", &html("먼저"), 0, None).await;
        let id = first.replies[0].id.as_str();
        site.send("kim", &html("나중"), 0, Some(id)).await;
        site.mail_ends(id, MailOutcome::Failed("noAnswer")).await;
        if has_draft {
            site.save("lee", &html("쓰다 만 글"), 0).await;
        }
        let sent = site.send_again(id, None).await;
        assert_eq!((sent.outcome, sent.state), (AnswerOutcome::Done, state));
        assert_eq!(sent.draft.is_some(), has_draft, "nobody loses what they are writing");
        let own = &sent.replies[0];
        assert_eq!((own.id.as_str(), own.state), (id, ReplyState::Sending), "it keeps its place");
        assert_eq!(site.mails().await.len(), 3);
        site.mail_ends(id, MailOutcome::Sent).await;
        assert_eq!(site.open("group").await.unwrap().state, state);
    }

    #[rstest]
    #[case::with_a_draft(true, InquiryState::Working)]
    #[case::without(false, InquiryState::Done)]
    #[tokio::test]
    async fn sending_from_the_history_leaves_what_someone_is_writing(
        #[case] has_draft: bool,
        #[case] state: InquiryState,
    ) {
        let site = Site::new().await;
        let first = site.send("kim", &html("답변"), 0, None).await;
        let id = first.replies[0].id.as_str();
        site.mail_ends(id, MailOutcome::Failed("noAnswer")).await;
        if has_draft {
            site.save("lee", &html("쓰다 만 글"), 0).await;
        }
        for outcome in [MailOutcome::Again, MailOutcome::Sent] {
            site.mail_ends(id, outcome).await;
            let own = site.open("group").await.unwrap();
            assert_eq!((own.state, own.draft.is_some()), (state, has_draft));
        }
    }

    #[rstest]
    #[case::from_the_inquiry(false)]
    #[case::from_the_history(true)]
    #[tokio::test]
    async fn an_older_answer_does_not_hide_that_the_last_one_failed(#[case] from_history: bool) {
        let site = Site::new().await;
        let first = site.send("kim", &html("먼저"), 0, None).await;
        let first = first.replies[0].id.as_str();
        let both = site.send("kim", &html("나중"), 0, Some(first)).await;
        let last = both.replies[1].id.as_str();
        for id in [first, last] {
            site.mail_ends(id, MailOutcome::Failed("noAnswer")).await;
        }
        if from_history {
            site.mail_ends(first, MailOutcome::Again).await;
        } else {
            site.send_again(first, None).await;
        }
        site.mail_ends(first, MailOutcome::Sent).await;
        let own = site.open("group").await.unwrap();
        assert_eq!((own.state, own.erase_on), (InquiryState::Working, None));
        let sent = site.send_again(last, None).await;
        assert_eq!(sent.state, InquiryState::Done, "nothing is left to do");
    }

    #[rstest]
    #[case::no_server(MailState::NotSetUp, "NO_SETTINGS")]
    #[case::no_password(MailState::NeedsPassword, "NO_PASSWORD")]
    #[tokio::test]
    async fn nothing_is_sent_without_a_server(#[case] state: MailState, #[case] code: &str) {
        let site = Site::new().await;
        let error = site.send_with(state, "kim", &html("답변"), 0, None).await.unwrap_err();
        assert!(format!("{error:?}").contains(code));
        assert!(all_replies(site.db(), "group").await.unwrap().is_empty());
        // Drafts are kept in any case.
        assert_eq!(site.save("kim", &html("답변"), 0).await.outcome, AnswerOutcome::Done);
    }

    #[tokio::test]
    async fn the_period_begins_with_the_last_answer() {
        let site = Site::new().await;
        let agreed = entries::ActiveModel { keeps_months: Set(Some(36)), ..Default::default() };
        entries::Entity::update_many().set(agreed).exec(site.db()).await.unwrap();
        let first = site.send("kim", &html("답변"), 0, None).await;
        let past = Utc::now() - chrono::Duration::days(900);
        let old = entries::ActiveModel {
            done_at: Set(Some(past.into())),
            erase_at: Set(Some((Utc::now() + chrono::Duration::days(195)).into())),
            ..Default::default()
        };
        entries::Entity::update_many().set(old).exec(site.db()).await.unwrap();
        let last = first.replies[0].id.as_str();
        let second = site.send("kim", &html("추가"), 0, Some(last)).await;
        assert_eq!(second.erase_on, first.erase_on);
    }

    #[rstest]
    #[case::nothing("", "missing")]
    #[case::only_spaces("<p> </p>", "missing")]
    #[case::too_long(&"가".repeat(MAX_ANSWER_CHARS + 1), "tooLong")]
    #[tokio::test]
    async fn an_answer_says_something(#[case] text: &str, #[case] problem: &str) {
        let site = Site::new().await;
        let error = site.send_with(MailState::Ready, "kim", text, 0, None).await.unwrap_err();
        assert!(format!("{error:?}").contains(problem));
    }
}
