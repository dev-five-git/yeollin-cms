//! The history of mails, mounted at `/api/mail/messages`.

use axum::{extract::Path, Extension, Json};
use chrono::Days;
use sea_orm::{
    sea_query::{Expr, Func},
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, EntityTrait, IntoActiveModel,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    masked_email, Authorize, CurrentUser, EventBus, MailOutcome, MailTemplate, MailTemplates,
    PluginError, Seal, WidgetText,
};

use crate::{
    audit::SentAgain,
    message::MailStatus,
    models::messages,
    server::{needs_password, saved},
    smtp::Reason,
};

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;
const DEFAULT_DAYS: u64 = 30;
/// As far as the history goes back.
const MAX_DAYS: u64 = 90;

#[derive(Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchMailsRequest {
    /// The whole address of who got them, in capital or small letters. A part of it finds
    /// nothing.
    pub recipient: Option<String>,
    pub status: Option<MailStatus>,
    /// How many days up to today, in the time zone of the site. 30 when left out, at most 90.
    /// With a `recipient` it is the whole history when left out.
    pub days: Option<u64>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

impl SearchMailsRequest {
    /// Whoever looks for the mails of someone wants to know whether there are any at all.
    fn days(&self) -> u64 {
        let someone = self.recipient.as_deref().is_some_and(|address| !address.trim().is_empty());
        let usual = if someone { MAX_DAYS } else { DEFAULT_DAYS };
        self.days.unwrap_or(usual).clamp(1, MAX_DAYS)
    }
}

/// Why nobody can send a mail again that has failed.
#[derive(Clone, Copy, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum NotAgain {
    /// It was of use for some time only, such as with a link.
    Expired,
    /// Nobody did within 7 days, and its text is gone since then.
    TooLate,
}

#[derive(Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct Elsewhere {
    pub text: WidgetText,
    /// Page of the admin.
    pub page: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MailResponse {
    pub id: String,
    /// Only in part, such as `sk***@example.com`.
    pub recipient: String,
    /// Name of the template. Nothing if its plugin is not in the application anymore.
    pub template: Option<WidgetText>,
    pub status: MailStatus,
    pub attempts: i32,
    /// Why the last attempt failed.
    pub reason: Option<Reason>,
    /// Why it stays as it is, for those that failed.
    pub not_again: Option<NotAgain>,
    /// Where to send it again if not here, or where someone has done so. Goes before
    /// `notAgain`.
    pub elsewhere: Option<Elsewhere>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchMailsResponse {
    /// The latest first.
    pub mails: Vec<MailResponse>,
    /// Whether there is any mail at all, whatever the request asks for.
    pub any: bool,
    /// Whether there is a server. Mails cannot be sent again without one.
    pub is_set_up: bool,
    /// Whether someone has to enter the password of the server again, as nobody can read it
    /// anymore. Mails cannot be sent again until then.
    pub needs_password: bool,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

fn shown(message: messages::Model, all: &MailTemplates) -> MailResponse {
    let status = MailStatus::of(&message);
    let gone = status == MailStatus::Failed && message.values.is_none();
    let elsewhere = all
        .get(&message.template)
        .and_then(MailTemplate::again_at)
        .zip(message.person.as_deref())
        .and_then(|(place, person)| {
            let text = match status {
                MailStatus::Replaced => &place.replaced,
                MailStatus::Failed if gone => &place.possible,
                _ => return None,
            };
            Some(Elsewhere { text: text.clone(), page: format!("{}{person}", place.page) })
        });
    MailResponse {
        recipient: masked_email(&message.recipient),
        template: all.get(&message.template).map(|template| template.title().clone()),
        status,
        attempts: message.attempts,
        reason: message.reason.as_deref().map(Reason::named),
        not_again: gone.then_some(match message.useful_until {
            Some(_) => NotAgain::Expired,
            None => NotAgain::TooLate,
        }),
        elsewhere,
        created_at: message.created_at.to_rfc3339(),
        id: message.id,
    }
}

/// Mails from this many days up to today.
pub(crate) fn within(clock: &Clock, days: u64) -> Condition {
    let first = clock.today() - Days::new(days.saturating_sub(1));
    Condition::all().add(messages::Column::CreatedAt.gte(clock.start_of(first)))
}

/// What else a mail in the list has to be.
pub(crate) struct Found {
    pub status: Option<MailStatus>,
    /// Address.
    pub recipient: Option<String>,
}

impl Found {
    pub(crate) fn condition(self) -> Condition {
        use sea_orm::sea_query::ExprTrait;

        let address = self.recipient.map(|address| address.trim().to_lowercase());
        Condition::all()
            .add_option(self.status.map(|status| messages::Column::Status.eq(status.name())))
            .add_option(address.filter(|address| !address.is_empty()).map(|address| {
                Expr::expr(Func::lower(Expr::col(messages::Column::Recipient))).eq(address)
            }))
    }
}

/// Look through the mails of the last days.
///
/// The conditions are in the body, as an address in the address of a request would end up in
/// histories and logs.
#[vespera::route(post, path = "/search", tags = ["mail"])]
pub async fn search_mails(
    Extension(db): Extension<DatabaseConnection>,
    Extension(all): Extension<MailTemplates>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SearchMailsRequest>,
) -> Result<Json<SearchMailsResponse>, PluginError> {
    current.require_role("admin")?;
    let page = request.page.unwrap_or(1).max(1);
    let page_size = request.page_size.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let days = request.days();
    let clock = Clock::read(&db).await?;
    let found = Found { status: request.status, recipient: request.recipient };
    let pages = messages::Entity::find()
        .filter(within(&clock, days))
        .filter(found.condition())
        .order_by_desc(messages::Column::CreatedAt)
        .order_by_asc(messages::Column::Id)
        .paginate(&db, page_size);
    let total = pages.num_items().await?;
    let mails = pages.fetch_page(page - 1).await?;
    let server = saved(&db, &seal).await?;
    Ok(Json(SearchMailsResponse {
        any: total > 0 || messages::Entity::find().one(&db).await?.is_some(),
        is_set_up: server.is_some(),
        needs_password: server.as_ref().is_some_and(needs_password),
        mails: mails.into_iter().map(|message| shown(message, &all)).collect(),
        total,
        page,
        page_size,
    }))
}

/// Send a mail again that has failed, with what its template says now.
#[vespera::route(post, path = "/{id}/send", tags = ["mail"])]
pub async fn send_mail_again(
    Extension(events): Extension<EventBus>,
    Extension(all): Extension<MailTemplates>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<MailResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let message = messages::Entity::find_by_id(&id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Mail not found"))?;
    let refuse = |code: &'static str, message: &str| Err(PluginError::conflict(message).with_code(code));
    if MailStatus::of(&message) != MailStatus::Failed {
        return refuse("NOT_FAILED", "The mail is on its way or was sent");
    }
    if message.values.is_none() {
        return refuse("GONE", "What the mail said is not kept anymore");
    }
    match saved(db, &seal).await? {
        None => return refuse("NO_SETTINGS", "Nobody has set up a server for mails yet"),
        Some(server) if needs_password(&server) => {
            return refuse("NO_PASSWORD", "Someone has to enter the password for mails again");
        }
        Some(_) => {}
    }
    let mut again = message.into_active_model();
    again.status = Set(MailStatus::Sending.name().to_string());
    again.attempts = Set(0);
    again.reason = Set(None);
    again.next_attempt_at = Set(Some(chrono::Utc::now().into()));
    again.finished_at = Set(None);
    let message = again.update(db).await?;
    all.tell(db, &message.template, message.about.as_deref(), MailOutcome::Again).await?;
    let event = SentAgain {
        actor: current.sub,
        recipient: masked_email(&message.recipient),
        template: message.template.clone(),
        title: all.get(&message.template).map(|template| template.title().clone()),
    };
    transaction.emit(&event).await?;
    transaction.commit().await?;
    Ok(Json(shown(message, &all)))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use yeollin_plugin::{AgainAt, FirstWords};

    use super::*;

    #[rstest]
    #[case::can_be_sent_here("failed", true, "reply", None)]
    #[case::text_is_gone_here("failed", false, "reply", Some("possible"))]
    #[case::someone_has_done_so("replaced", false, "reply", Some("replaced"))]
    #[case::sent("sent", false, "reply", None)]
    #[case::only_from_here("failed", false, "alert", None)]
    fn the_history_leads_to_where_a_mail_is_sent_again(
        #[case] status: &str,
        #[case] has_text: bool,
        #[case] template: &str,
        #[case] expected: Option<&str>,
    ) {
        let text = |own: &str| WidgetText::new(own, own);
        let words = FirstWords { subject: "", body: "" };
        let new = |name| MailTemplate::new(name, text(name), text(name), words, words);
        let place = AgainAt {
            page: "/letters?id=",
            replaced: text("replaced"),
            possible: text("possible"),
        };
        let all = MailTemplates::new(vec![new("reply").sent_again_at(place), new("alert")]);
        let message = messages::Model {
            id: "mail".to_string(),
            template: template.to_string(),
            recipient: "skylark@example.com".to_string(),
            person: Some("letter".to_string()),
            about: Some("answer".to_string()),
            locale: None,
            values: has_text.then(|| serde_json::json!([])),
            status: status.to_string(),
            attempts: 1,
            reason: None,
            next_attempt_at: None,
            useful_until: None,
            created_at: chrono::Utc::now().into(),
            finished_at: None,
        };
        let page = "/letters?id=letter".to_string();
        let expected = expected.map(|own| Elsewhere { text: text(own), page });
        assert_eq!(shown(message, &all).elsewhere, expected);
    }

    #[rstest]
    #[case::left_out(None, None, 30)]
    #[case::chosen(None, Some(7), 7)]
    #[case::too_many(None, Some(365), 90)]
    #[case::of_someone(Some("someone@example.com"), None, 90)]
    #[case::of_someone_lately(Some("someone@example.com"), Some(7), 7)]
    #[case::of_nobody(Some(" "), None, 30)]
    fn mails_of_someone_are_looked_for_in_the_whole_history_at_first(
        #[case] recipient: Option<&str>,
        #[case] days: Option<u64>,
        #[case] expected: u64,
    ) {
        let recipient = recipient.map(str::to_string);
        let request = SearchMailsRequest { recipient, days, ..Default::default() };
        assert_eq!(request.days(), expected);
    }
}
