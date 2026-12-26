//! What administrators do with inquiries.

pub mod answers;
pub mod consents;
pub mod export;
pub mod files;
pub mod notes;
pub mod public;

use std::collections::BTreeMap;

use axum::{extract::Path, Extension, Json};
use chrono::NaiveDate;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    Authorize, CurrentUser, EventBus, Mailer, PluginError, PluginResult, RuntimeStorage, Visitors,
};

use crate::{
    audit::{AssigneeChanged, InquiryDeleted, InquiryViewed, StateChanged},
    erasing::erase,
    finding::{names_of, rows, InquiryConditions, InquiryRow},
    models::{entries, files as stored_files, notes as stored_notes, replies},
    settings::Consent,
    state::{change_to, InquiryState, ReplyState},
};
use answers::all_replies;
use notes::InquiryNote;

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;

fn unknown() -> PluginError {
    PluginError::not_found("Inquiry not found").with_code("UNKNOWN_INQUIRY")
}

pub(crate) async fn find(db: &impl ConnectionTrait, id: &str) -> PluginResult<entries::Model> {
    entries::Entity::find_by_id(id).one(db).await?.ok_or_else(unknown)
}

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchInquiriesRequest {
    pub conditions: Option<InquiryConditions>,
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchInquiriesResponse {
    /// The latest first.
    pub inquiries: Vec<InquiryRow>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    /// Whether there is any inquiry at all, whatever the request asks for.
    pub any: bool,
    /// The member that the request asks for. Nothing if that one is gone.
    pub member: Option<InquiryMember>,
    /// Names of administrators, by their usernames.
    pub people: BTreeMap<String, String>,
    /// Usernames of those who can look after an inquiry.
    pub assignees: Vec<String>,
}

async fn assignees(db: &DatabaseConnection) -> PluginResult<Vec<String>> {
    let mut all: Vec<_> =
        auth::administrators(db).await?.into_iter().map(|person| person.username).collect();
    all.sort_unstable();
    Ok(all)
}

/// Look for inquiries.
///
/// The conditions are in the body, as a name or an email in the address of a request would end
/// up in histories and logs.
#[vespera::route(post, path = "/search", tags = ["inquiries"])]
pub async fn search_inquiries(
    Extension(db): Extension<DatabaseConnection>,
    Extension(visitors): Extension<Visitors>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SearchInquiriesRequest>,
) -> Result<Json<SearchInquiriesResponse>, PluginError> {
    current.require_staff()?;
    let page = request.page.unwrap_or(1).max(1);
    let page_size = request.page_size.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let clock = Clock::read(&db).await?;
    let conditions = request.conditions.unwrap_or_default();
    let pages = conditions.find(&clock)?.paginate(&db, page_size);
    let total = pages.num_items().await?;
    Ok(Json(SearchInquiriesResponse {
        inquiries: rows(&db, pages.fetch_page(page - 1).await?).await?,
        total,
        page,
        page_size,
        any: total > 0 || entries::Entity::find().one(&db).await?.is_some(),
        member: member_of(&db, visitors, conditions.member_id.as_deref()).await?,
        people: names_of(&db).await?,
        assignees: assignees(&db).await?,
    }))
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryFile {
    pub id: String,
    pub name: String,
    pub size_bytes: i64,
}

/// An answer that was sent.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryReply {
    pub id: String,
    /// HTML.
    pub body: String,
    /// Username.
    pub author: String,
    pub state: ReplyState,
    /// Why the mail could not be sent, as the history of mails has it, such as `noAnswer`.
    pub failure: Option<String>,
    pub created_at: String,
}

impl From<replies::Model> for InquiryReply {
    fn from(own: replies::Model) -> Self {
        Self {
            state: ReplyState::of(&own),
            failure: own.failure,
            created_at: own.created_at.to_rfc3339(),
            id: own.id,
            body: own.body,
            author: own.author,
        }
    }
}

/// An answer that nobody has sent yet. All administrators write the same one.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryDraft {
    /// HTML.
    pub body: String,
    /// Username of whoever saved it last.
    pub saved_by: String,
    pub saved_at: String,
    /// The answer whose mail has failed, if the draft has its text. Nothing for another answer.
    pub reply_id: Option<String>,
}

/// The member who asked, while signed in.
#[derive(Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryMember {
    /// The username, or else the name without its middle. Nothing if there is neither.
    pub name: Option<String>,
    /// Address of the person in the admin.
    pub page: String,
}

async fn member_of(
    db: &DatabaseConnection,
    visitors: Visitors,
    id: Option<&str>,
) -> PluginResult<Option<InquiryMember>> {
    let Some(id) = id else { return Ok(None) };
    let found = visitors.show(db, id).await?;
    Ok(found.map(|own| InquiryMember { name: own.name, page: own.page }))
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryDetail {
    pub id: String,
    pub number: i32,
    pub name: String,
    pub email: String,
    pub title: String,
    /// As the person wrote it, in as many lines.
    pub body: String,
    /// Language in which the answer goes out. The default one of the site without any.
    pub locale: Option<String>,
    /// Nothing for people who are no members, or not anymore.
    pub member: Option<InquiryMember>,
    /// Whether people can be members of the site at all.
    pub has_members: bool,
    /// What the person agreed to.
    pub consent: Consent,
    pub files: Vec<InquiryFile>,
    pub state: InquiryState,
    /// Username. Usernames are empty for accounts that are long gone.
    pub assignee: Option<String>,
    /// The oldest first.
    pub replies: Vec<InquiryReply>,
    pub draft: Option<InquiryDraft>,
    /// Send it back with a draft or an answer, so that nobody writes over someone else.
    pub draft_revision: i32,
    /// The oldest first.
    pub notes: Vec<InquiryNote>,
    /// Day on which it is erased.
    pub erase_on: Option<NaiveDate>,
    pub created_at: String,
    /// Names of administrators, by their usernames.
    pub people: BTreeMap<String, String>,
    /// Usernames of those who can look after an inquiry.
    pub assignees: Vec<String>,
}

pub(crate) fn draft_of(entry: &entries::Model) -> Option<InquiryDraft> {
    Some(InquiryDraft {
        body: entry.draft.clone()?,
        saved_by: entry.draft_by.clone()?,
        saved_at: entry.draft_at?.to_rfc3339(),
        reply_id: entry.draft_for.clone(),
    })
}

/// Open everything about an inquiry, by its ID or its number. The activity log only has the
/// number, and keeps who opened it.
#[vespera::route(get, path = "/{id}", tags = ["inquiries"])]
pub async fn get_inquiry(
    Extension(events): Extension<EventBus>,
    Extension(visitors): Extension<Visitors>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<InquiryDetail>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let own = match id.parse::<i32>() {
        Ok(number) => {
            let one = entries::Entity::find().filter(entries::Column::Number.eq(number));
            one.one(transaction.connection()).await?.ok_or_else(unknown)?
        }
        // IDs are far too long for a number.
        Err(_) => find(transaction.connection(), &id).await?,
    };
    let id = own.id.clone();
    transaction.emit(&InquiryViewed { actor: current.sub, number: own.number }).await?;
    transaction.commit().await?;

    let db = events.database();
    let clock = Clock::read(db).await?;
    let files = stored_files::Entity::find()
        .filter(stored_files::Column::EntryId.eq(&id))
        .order_by_asc(stored_files::Column::Name)
        .all(db)
        .await?;
    let replies = all_replies(db, &id).await?;
    let member = member_of(db, visitors, own.member_id.as_deref()).await?;
    let notes = stored_notes::Entity::find()
        .filter(stored_notes::Column::EntryId.eq(&id))
        .order_by_asc(stored_notes::Column::Id)
        .all(db)
        .await?;
    Ok(Json(InquiryDetail {
        state: InquiryState::of(&own),
        draft: draft_of(&own),
        draft_revision: own.draft_revision,
        erase_on: own.erase_at.map(|night| clock.day_of(night.to_utc())),
        created_at: own.created_at.to_rfc3339(),
        id: own.id,
        number: own.number,
        name: own.name,
        email: own.email,
        title: own.title,
        body: own.body,
        locale: own.locale,
        member,
        has_members: visitors.can_sign_in(),
        consent: Consent { label: own.consent, details: own.consent_details },
        assignee: own.assignee,
        files: files
            .into_iter()
            .map(|file| InquiryFile { id: file.id, name: file.name, size_bytes: file.size_bytes })
            .collect(),
        replies: replies.into_iter().map(InquiryReply::from).collect(),
        notes: notes.into_iter().map(InquiryNote::from).collect(),
        people: names_of(db).await?,
        assignees: assignees(db).await?,
    }))
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeInquiryStateRequest {
    pub state: InquiryState,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeInquiryAssigneeRequest {
    /// Username. Nobody looks after it when left out.
    pub assignee: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryStateResponse {
    pub state: InquiryState,
    pub assignee: Option<String>,
    /// Day on which it is erased. Only of one that is done, and nothing if they all stay.
    pub erase_on: Option<NaiveDate>,
}

async fn state_now(db: &impl ConnectionTrait, id: &str) -> PluginResult<InquiryStateResponse> {
    let (own, clock) = (find(db, id).await?, Clock::read(db).await?);
    Ok(InquiryStateResponse {
        state: InquiryState::of(&own),
        assignee: own.assignee,
        erase_on: own.erase_at.map(|night| clock.day_of(night.to_utc())),
    })
}

/// Say how far an inquiry is. The period after which it is erased begins when it is done, and
/// ends if someone opens it again.
#[vespera::route(put, path = "/{id}/state", tags = ["inquiries"])]
pub async fn change_inquiry_state(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<ChangeInquiryStateRequest>,
) -> Result<Json<InquiryStateResponse>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let before = find(transaction.connection(), &id).await?;
    let (from, to) = (InquiryState::of(&before), request.state);
    if from != to {
        change_to(transaction.connection(), &id, to).await?;
        let change = StateChanged { actor: current.sub, number: before.number, from, to };
        transaction.emit(&change).await?;
    }
    let now = state_now(transaction.connection(), &id).await?;
    transaction.commit().await?;
    Ok(Json(now))
}

/// Say who looks after an inquiry. With the first one, someone works on it.
#[vespera::route(put, path = "/{id}/assignee", tags = ["inquiries"])]
pub async fn change_inquiry_assignee(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<ChangeInquiryAssigneeRequest>,
) -> Result<Json<InquiryStateResponse>, PluginError> {
    current.require_staff()?;
    let known = assignees(events.database()).await?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let before = find(db, &id).await?;
    if before.assignee != request.assignee {
        if request.assignee.as_ref().is_some_and(|own| !known.contains(own)) {
            let gone = PluginError::bad_request("There is no such administrator");
            return Err(gone.with_code("UNKNOWN_ASSIGNEE"));
        }
        let change = entries::ActiveModel {
            assignee: Set(request.assignee.clone()),
            ..Default::default()
        };
        let own = entries::Entity::update_many().set(change);
        own.filter(entries::Column::Id.eq(&id)).exec(db).await?;
        if request.assignee.is_some() && InquiryState::of(&before) == InquiryState::Received {
            change_to(db, &id, InquiryState::Working).await?;
        }
        let change = AssigneeChanged {
            actor: current.sub,
            number: before.number,
            from: before.assignee,
            to: request.assignee,
        };
        transaction.emit(&change).await?;
    }
    let now = state_now(transaction.connection(), &id).await?;
    transaction.commit().await?;
    Ok(Json(now))
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteInquiryResponse {
    pub deleted_id: String,
}

/// Delete an inquiry for good, with its files, answers, notes, and mails. Answers that have not
/// gone out yet are not sent.
#[vespera::route(delete, path = "/{id}", tags = ["inquiries"])]
pub async fn delete_inquiry(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeleteInquiryResponse>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let number = find(transaction.connection(), &id).await?.number;
    erase(transaction.connection(), mailer, &storage, &id).await?;
    transaction.emit(&InquiryDeleted { actor: current.sub, number }).await?;
    transaction.commit().await?;
    Ok(Json(DeleteInquiryResponse { deleted_id: id }))
}

#[cfg(test)]
pub(crate) mod tests {
    use rstest::rstest;
    use sea_orm::{ActiveModelTrait, Database, DbBackend, Schema as Tables};
    use vespera::tempfile::{tempdir, TempDir};
    use yeollin_plugin::{
        yeollin_core::{migrate_core, AuditFilter},
        AccountPlaces, ShownVisitor, SubscriberRegistration, VisitorBook,
    };

    use super::*;
    use crate::{audit::AssigneeChanged, state::leave_open};

    pub(crate) struct Site {
        pub events: EventBus,
        pub storage: RuntimeStorage,
        pub folder: TempDir,
    }

    /// Whoever sends their own ID as the token, and everyone but `gone` is still there.
    pub(crate) fn visitors() -> Extension<Visitors> {
        Extension(Visitors::new(Some(VisitorBook {
            find: |_, headers| {
                Box::pin(async move {
                    Ok(headers.get("authorization").map(|own| own.to_str().unwrap().to_string()))
                })
            },
            show: |_, id| {
                Box::pin(async move {
                    Ok((id != "gone").then(|| ShownVisitor {
                        name: (id != "nameless").then(|| format!("{id}1004")),
                        page: format!("/members?id={id}"),
                    }))
                })
            },
        })))
    }

    pub(crate) fn kim() -> Extension<CurrentUser> {
        Extension(CurrentUser { sub: "kim".to_string(), role: Some("user".to_string()), data: None })
    }

    impl Site {
        /// With two administrators, and three inquiries.
        pub(crate) async fn new() -> Self {
            let db = Database::connect("sqlite::memory:").await.unwrap();
            migrate_core(&db).await.unwrap();
            vespertide::vespertide_migration!(&db).await.unwrap();
            let tables = Tables::new(DbBackend::Sqlite);
            db.execute(&tables.create_table_from_entity(auth::models::user::Entity)).await.unwrap();
            let retired = auth::models::retired_username::Entity;
            db.execute(&tables.create_table_from_entity(retired)).await.unwrap();
            for (username, name) in [("kim", Some("김하늘")), ("lee", None)] {
                auth::models::user::ActiveModel {
                    username: Set(username.to_string()),
                    password_hash: Set(String::new()),
                    role: Set("user".to_string()),
                    name: Set(name.map(String::from)),
                    created_at: Set(chrono::Utc::now().into()),
                    updated_at: Set(chrono::Utc::now().into()),
                    ..Default::default()
                }
                .insert(&db)
                .await
                .unwrap();
            }
            for (number, id, name, title, days) in [
                (1, "parking", "박민준", "주차장 이용", 40),
                (2, "group", "김하늘", "단체 관람 Tour", 1),
                (3, "refund", "이서윤", "환불 요청", 0),
            ] {
                entries::ActiveModel {
                    id: Set(id.to_string()),
                    number: Set(number),
                    name: Set(name.to_string()),
                    email: Set(format!("{id}@example.com")),
                    title: Set(title.to_string()),
                    body: Set("내용\n둘째 줄".to_string()),
                    consent: Set("동의".to_string()),
                    consent_details: Set("자세히".to_string()),
                    state: Set("received".to_string()),
                    draft_revision: Set(0),
                    created_at: Set((chrono::Utc::now() - chrono::Duration::days(days)).into()),
                    ..Default::default()
                }
                .insert(&db)
                .await
                .unwrap();
            }
            let folder = tempdir().unwrap();
            let storage = RuntimeStorage::new(folder.path());
            Self { events: EventBus::new(db, []).unwrap(), storage, folder }
        }

        pub(crate) fn db(&self) -> &DatabaseConnection {
            self.events.database()
        }

        pub(crate) async fn reply(&self, entry: &str, id: &str, state: &str, minutes: i64) {
            replies::ActiveModel {
                id: Set(id.to_string()),
                entry_id: Set(entry.to_string()),
                body: Set("<p>답변</p>".to_string()),
                author: Set("lee".to_string()),
                state: Set(state.to_string()),
                created_at: Set((chrono::Utc::now() + chrono::Duration::minutes(minutes)).into()),
                sent_at: Set(None),
                failure: Set(None),
            }
            .insert(self.db())
            .await
            .unwrap();
        }

        pub(crate) async fn search(&self, conditions: InquiryConditions) -> SearchInquiriesResponse {
            let request = SearchInquiriesRequest { conditions: Some(conditions), ..Default::default() };
            let db = Extension(self.db().clone());
            search_inquiries(db, visitors(), kim(), Json(request)).await.unwrap().0
        }

        pub(crate) async fn open(&self, id: &str) -> PluginResult<InquiryDetail> {
            let events = Extension(self.events.clone());
            Ok(get_inquiry(events, visitors(), kim(), Path(id.to_string())).await?.0)
        }

        /// What the activity log has, the latest first.
        pub(crate) async fn log(&self) -> Vec<(String, Option<String>)> {
            let (all, _) = self.events.audited_events(0, 50, &AuditFilter::default()).await.unwrap();
            all.into_iter().map(|own| (own.name, own.subject)).collect()
        }

        async fn assign(&self, id: &str, assignee: Option<&str>) -> PluginResult<InquiryStateResponse> {
            let request = ChangeInquiryAssigneeRequest { assignee: assignee.map(String::from) };
            let events = Extension(self.events.clone());
            let answer = change_inquiry_assignee(events, kim(), Path(id.to_string()), Json(request));
            Ok(answer.await?.0)
        }

        async fn put(&self, id: &str, state: InquiryState) -> InquiryStateResponse {
            let request = Json(ChangeInquiryStateRequest { state });
            let events = Extension(self.events.clone());
            change_inquiry_state(events, kim(), Path(id.to_string()), request).await.unwrap().0
        }
    }

    #[rstest]
    #[case::member(Some("sky"), Some((Some("sky1004"), "/members?id=sky")))]
    #[case::without_a_name(Some("nameless"), Some((None, "/members?id=nameless")))]
    #[case::someone_who_is_gone(Some("gone"), None)]
    #[case::visitor(None, None)]
    #[tokio::test]
    async fn members_who_ask_have_a_page(
        #[case] member: Option<&str>,
        #[case] expected: Option<(Option<&str>, &str)>,
    ) {
        let site = Site::new().await;
        let own = entries::ActiveModel {
            member_id: Set(member.map(String::from)),
            ..Default::default()
        };
        let one = entries::Entity::update_many().set(own).filter(entries::Column::Id.eq("group"));
        one.exec(site.db()).await.unwrap();
        let detail = site.open("group").await.unwrap();
        let shown = detail.member.as_ref().map(|own| (own.name.as_deref(), own.page.as_str()));
        assert_eq!((shown, detail.has_members), (expected, true));
    }

    #[rstest]
    #[case::member("sky", &["group"], true)]
    #[case::someone_who_is_gone("gone", &[], false)]
    #[tokio::test]
    async fn the_inquiries_of_a_member(#[case] id: &str, #[case] expected: &[&str], #[case] known: bool) {
        let site = Site::new().await;
        let own = entries::ActiveModel { member_id: Set(Some("sky".to_string())), ..Default::default() };
        let one = entries::Entity::update_many().set(own).filter(entries::Column::Id.eq("group"));
        one.exec(site.db()).await.unwrap();
        let of = InquiryConditions { member_id: Some(id.to_string()), ..Default::default() };
        let found = site.search(of).await;
        let ids: Vec<_> = found.inquiries.iter().map(|own| own.id.as_str()).collect();
        assert_eq!((ids.as_slice(), found.member.is_some(), found.any), (expected, known, true));
    }

    fn looking_for(text: &str) -> InquiryConditions {
        InquiryConditions { search: Some(text.to_string()), ..Default::default() }
    }

    #[rstest]
    #[case::everything(InquiryConditions::default(), &["refund", "group", "parking"])]
    #[case::title(looking_for("tour"), &["group"])]
    #[case::name(looking_for(" 서윤 "), &["refund"])]
    #[case::email(looking_for("PARKING@"), &["parking"])]
    #[case::no_pattern(looking_for("%"), &[])]
    #[case::state(InquiryConditions { state: Some(InquiryState::Working), ..Default::default() }, &["group"])]
    #[case::assignee(InquiryConditions { assignee: Some("lee".to_string()), ..Default::default() }, &["group"])]
    #[case::nobody(InquiryConditions { unassigned: Some(true), ..Default::default() }, &["refund", "parking"])]
    #[case::lately(InquiryConditions { from: Some(chrono::Utc::now().date_naive() - chrono::Duration::days(29)), ..Default::default() }, &["refund", "group"])]
    #[case::long_ago(InquiryConditions { to: Some(chrono::Utc::now().date_naive() - chrono::Duration::days(29)), ..Default::default() }, &["parking"])]
    #[tokio::test]
    async fn inquiries_are_found(#[case] conditions: InquiryConditions, #[case] expected: &[&str]) {
        let site = Site::new().await;
        site.assign("group", Some("lee")).await.unwrap();
        let found = site.search(conditions).await;
        let ids: Vec<_> = found.inquiries.iter().map(|own| own.id.as_str()).collect();
        assert_eq!(ids, expected);
        assert!(found.any);
    }

    #[tokio::test]
    async fn lists_hide_names_and_have_no_addresses() {
        let site = Site::new().await;
        let found = site.search(InquiryConditions::default()).await;
        assert_eq!(found.inquiries[1].name, "김*늘");
        assert!(!serde_json::to_string(&found).unwrap().contains("example.com"));
        assert_eq!(found.assignees, ["kim", "lee"]);
        assert!(site.log().await.is_empty(), "a list is nothing that someone opened");
    }

    #[rstest]
    #[case::last_failed(&["sent", "failed"], true)]
    #[case::another_one_since(&["failed", "sending"], false)]
    #[case::none(&[], false)]
    #[tokio::test]
    async fn lists_tell_that_nobody_got_the_last_answer(#[case] states: &[&str], #[case] failed: bool) {
        let site = Site::new().await;
        for (index, state) in (0..).zip(states) {
            // The other way round than their IDs.
            site.reply("group", &format!("{}", 9 - index), state, index).await;
        }
        let mark = async || site.search(looking_for("tour")).await.inquiries[0].mail_failed;
        assert_eq!(mark().await, failed);
        // Whoever ends it all the same has nothing left to do, until someone opens it again.
        site.put("group", InquiryState::Done).await;
        assert!(!mark().await);
        site.put("group", InquiryState::Working).await;
        assert_eq!(mark().await, failed);
    }

    #[tokio::test]
    async fn whoever_opens_one_is_on_record_by_its_number() {
        let site = Site::new().await;
        site.reply("group", "second", "sending", 2).await;
        site.reply("group", "third", "sending", 3).await;
        let own = site.open("group").await.unwrap();
        assert_eq!((own.name.as_str(), own.email.as_str()), ("김하늘", "group@example.com"));
        assert_eq!(own.body, "내용\n둘째 줄");
        assert_eq!(own.replies.iter().map(|own| own.id.as_str()).collect::<Vec<_>>(), ["second", "third"]);
        assert_eq!(own.people, BTreeMap::from([("kim".to_string(), "김하늘".to_string())]));
        assert_eq!(site.log().await, [("inquiries.viewed".to_string(), Some("2".to_string()))]);
        assert!(site.open("nothing").await.is_err());
        // From the log, which has nothing else.
        let same = site.open("2").await.unwrap();
        assert_eq!((same.id.as_str(), same.replies.len()), ("group", 2));
        assert_eq!(site.log().await.len(), 2);
        assert!(site.open("99").await.is_err());
    }

    #[tokio::test]
    async fn someone_works_on_it_once_it_is_theirs() {
        let site = Site::new().await;
        let agreed = entries::ActiveModel { keeps_months: Set(Some(36)), ..Default::default() };
        entries::Entity::update_many().set(agreed).exec(site.db()).await.unwrap();
        assert!(site.assign("group", Some("nobody")).await.is_err());
        let now = site.assign("group", Some("lee")).await.unwrap();
        assert_eq!((now.state, now.assignee.as_deref()), (InquiryState::Working, Some("lee")));
        // The same again is no change.
        site.assign("group", Some("lee")).await.unwrap();
        assert_eq!(site.log().await.len(), 1);
        // Another one opens nothing again, and nobody ends it.
        let done = site.put("group", InquiryState::Done).await;
        assert!(done.erase_on.is_some());
        let now = site.assign("group", Some("kim")).await.unwrap();
        assert_eq!((now.state, now.erase_on), (InquiryState::Done, done.erase_on));
        let now = site.assign("group", None).await.unwrap();
        assert_eq!((now.state, now.assignee), (InquiryState::Done, None));
    }

    #[derive(Serialize)]
    struct Deleted {
        username: &'static str,
    }

    impl yeollin_plugin::Event for Deleted {
        const NAME: &'static str = "auth.user.deleted";
    }

    impl Site {
        /// Without the account of someone who is remembered for as long as the activity log is.
        async fn without(&self, username: &'static str) {
            let one = auth::models::user::Entity::delete_many();
            let one = one.filter(auth::models::user::Column::Username.eq(username));
            one.exec(self.db()).await.unwrap();
            auth::models::retired_username::ActiveModel {
                username: Set(username.to_string()),
                name: Set(Some("이도윤".to_string())),
                retired_at: Set(chrono::Utc::now().into()),
            }
            .insert(self.db())
            .await
            .unwrap();
            let leaves = SubscriberRegistration::inline("open", ["auth.user.deleted"], |event, db| {
                Box::pin(leave_open(event, db))
            });
            let events = EventBus::new(self.db().clone(), [leaves.for_plugin("test")]).unwrap();
            let mut transaction = events.begin().await.unwrap();
            transaction.emit(&Deleted { username }).await.unwrap();
            transaction.commit().await.unwrap();
        }

        async fn assignee_of(&self, id: &str) -> Option<String> {
            find(self.db(), id).await.unwrap().assignee
        }
    }

    #[tokio::test]
    async fn open_inquiries_of_a_deleted_account_wait_for_someone_else() {
        let site = Site::new().await;
        for id in ["parking", "group", "refund"] {
            site.assign(id, Some("lee")).await.unwrap();
        }
        site.assign("refund", Some("kim")).await.unwrap();
        site.put("parking", InquiryState::Done).await;
        let log = site.log().await.len();
        site.without("lee").await;

        assert_eq!(site.assignee_of("group").await, None);
        assert_eq!(find(site.db(), "group").await.unwrap().state, "working", "it does not go back");
        assert_eq!(site.assignee_of("refund").await.as_deref(), Some("kim"));
        // It tells who has done it, with the last name.
        assert_eq!(site.assignee_of("parking").await.as_deref(), Some("lee"));
        assert_eq!(site.open("parking").await.unwrap().people["lee"], "이도윤");
        assert_eq!(site.log().await.len(), log + 1, "only that someone opened it just now");
        let nobody = InquiryConditions { unassigned: Some(true), ..Default::default() };
        assert_eq!(site.search(nobody.clone()).await.inquiries[0].id, "group");

        // Someone has to look after it again.
        let now = site.put("parking", InquiryState::Working).await;
        assert_eq!(now.assignee, None);
        assert_eq!(site.search(nobody).await.total, 2);
    }

    #[tokio::test]
    async fn whoever_has_an_account_keeps_what_is_opened_again() {
        let site = Site::new().await;
        site.assign("group", Some("lee")).await.unwrap();
        site.put("group", InquiryState::Done).await;
        let now = site.put("group", InquiryState::Working).await;
        assert_eq!(now.assignee.as_deref(), Some("lee"));
    }

    #[tokio::test]
    async fn nobody_is_taken_for_someone_who_is_long_gone() {
        let site = Site::new().await;
        site.assign("parking", Some("lee")).await.unwrap();
        site.put("parking", InquiryState::Done).await;
        site.reply("parking", "answer", "sent", 0).await;
        site.without("lee").await;
        // Someone else takes it over after that, which the activity log tells for years.
        let taken = AssigneeChanged {
            actor: "kim".to_string(),
            number: 1,
            from: Some("lee".to_string()),
            to: Some("kim".to_string()),
        };
        let mut transaction = site.events.begin().await.unwrap();
        transaction.emit(&taken).await.unwrap();
        transaction.commit().await.unwrap();

        let accounts = AccountPlaces::new(crate::metadata().accounts);
        let now = chrono::Utc::now().fixed_offset();
        let yesterday = now - chrono::Duration::days(1);
        let forget = auth::forget_deleted_accounts;
        assert_eq!(forget(&site.events, &accounts, yesterday).await.unwrap(), 0);
        assert_eq!(site.assignee_of("parking").await.as_deref(), Some("lee"), "still remembered");
        assert_eq!(forget(&site.events, &accounts, now).await.unwrap(), 1);

        let (log, _) = site.events.audited_events(0, 50, &AuditFilter::default()).await.unwrap();
        let taken = log.iter().find(|record| record.payload["to"] == "kim").unwrap();
        assert_eq!(taken.payload["from"], "");
        let own = site.open("parking").await.unwrap();
        assert_eq!((own.assignee.as_deref(), own.replies[0].author.as_str()), (Some(""), ""));
        let other = notes::AddInquiryNoteRequest {
            inquiry_id: "parking".to_string(),
            text: Some("메모".to_string()),
        };
        let events = Extension(site.events.clone());
        let _ = notes::add_inquiry_note(events, kim(), Json(other)).await.unwrap();
        forget(&site.events, &accounts, now).await.unwrap();
        assert_eq!(site.open("parking").await.unwrap().notes[0].author, "kim");
    }

    #[tokio::test]
    async fn nothing_is_left_of_a_deleted_inquiry() {
        let site = Site::new().await;
        let source = site.folder.path().join("source");
        std::fs::write(&source, "list").unwrap();
        for entry in ["group", "refund"] {
            let id = format!("file-of-{entry}");
            site.storage.store_file("inquiries", &id, &source).await.unwrap();
            stored_files::ActiveModel {
                id: Set(id),
                entry_id: Set(entry.to_string()),
                name: Set("list.txt".to_string()),
                mime_type: Set("text/plain".to_string()),
                size_bytes: Set(4),
                created_at: Set(chrono::Utc::now().into()),
            }
            .insert(site.db())
            .await
            .unwrap();
            site.reply(entry, &format!("reply-to-{entry}"), "sending", 0).await;
            let request = notes::AddInquiryNoteRequest {
                inquiry_id: entry.to_string(),
                text: Some(" 전화함 ".to_string()),
            };
            let events = Extension(site.events.clone());
            let _ = notes::add_inquiry_note(events, kim(), Json(request)).await.unwrap();
        }
        let (events, storage) = (Extension(site.events.clone()), Extension(site.storage.clone()));
        let mailer = Extension(Mailer::default());
        let id = Path("group".to_string());
        let _ = delete_inquiry(events, mailer, storage, kim(), id).await.unwrap();
        assert!(site.open("group").await.is_err());
        assert!(site.storage.open_file("inquiries", "file-of-group").await.is_err());
        assert_eq!(replies::Entity::find().count(site.db()).await.unwrap(), 1);
        assert_eq!(stored_notes::Entity::find().count(site.db()).await.unwrap(), 1);
        assert_eq!(site.log().await[0], ("inquiries.deleted".to_string(), Some("2".to_string())));
        let other = site.open("refund").await.unwrap();
        assert_eq!((other.files.len(), other.replies.len(), other.notes.len()), (1, 1, 1));
        assert_eq!(other.notes[0].text, "전화함");
        assert!(site.storage.open_file("inquiries", "file-of-refund").await.is_ok());
    }
}
