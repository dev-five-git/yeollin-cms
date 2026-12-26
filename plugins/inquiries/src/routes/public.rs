//! What visitors do on the site.
//!
//! Members can send the token of their session as `Authorization: Bearer …`.

use axum::{
    extract::{Multipart, Query},
    http::HeaderMap,
    Extension, Json,
};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    uploads::{read_answers, read_files},
    yeollin_core::ContentLanguages,
    EventBus, Mailer, PluginError, RuntimeStorage, Visitors,
};

use crate::{
    models::{entries, files, replies},
    settings::{Consent, InquirySettings},
    state::{period, InquiryState},
    submit::{
        check_file, check_room, save, save_with_files, SubmitInquiryRequest, SubmitInquiryResponse,
        MADE,
    },
};

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicInquiriesQuery {
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicInquiriesResponse {
    /// Show it to everyone who writes an inquiry, and ask whether they agree.
    pub consent: Consent,
}

/// What a site needs for its page.
#[vespera::route(get, tags = ["inquiries"])]
pub async fn public_inquiries(
    Extension(db): Extension<DatabaseConnection>,
    Query(query): Query<PublicInquiriesQuery>,
) -> Result<Json<PublicInquiriesResponse>, PluginError> {
    let languages = ContentLanguages::load(&db).await?;
    let settings = InquirySettings::read(&db).await?;
    let consent = settings.consent_in(&languages, query.locale.as_deref(), period(&db).await?);
    Ok(Json(PublicInquiriesResponse { consent }))
}

/// Send an inquiry. With an `Idempotency-Key` the same one counts once, however often it comes.
///
/// `SIGNED_OUT` means that the session of the member is over, and that nothing was received.
#[vespera::route(post, path = "/submit", tags = ["inquiries"])]
pub async fn submit_inquiry(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Extension(visitors): Extension<Visitors>,
    headers: HeaderMap,
    Json(request): Json<SubmitInquiryRequest>,
) -> Result<Json<SubmitInquiryResponse>, PluginError> {
    let member_id = visitors.find(events.database(), &headers).await?;
    let saved = save(&events, mailer, None, request, member_id, &[]).await?;
    Ok(Json(saved.response))
}

/// Send an inquiry with up to 3 files. The first part, `inquiry`, has the JSON of `/submit`;
/// every other part is a file called `files`.
#[vespera::route(post, path = "/submit-files", tags = ["inquiries"])]
pub async fn submit_inquiry_with_files(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(visitors): Extension<Visitors>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<SubmitInquiryResponse>, PluginError> {
    // Known before anyone sends megabytes for nothing.
    let member_id = visitors.find(events.database(), &headers).await?;
    let request = read_answers(&mut multipart, "inquiry").await?;
    // Whoever sends the same again needs no room for it.
    if events.begin().await?.made_before(MADE, "").await?.is_none() {
        check_room(events.database(), 1).await?;
    }
    let uploads = read_files(&mut multipart, check_file).await?;
    let response = save_with_files(events, mailer, storage, request, member_id, uploads).await?;
    Ok(Json(response))
}

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct OwnInquiriesQuery {
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct OwnAnswer {
    /// HTML, as in the content of the site.
    pub body: String,
    pub sent_at: String,
}

/// An inquiry as the member who sent it sees it.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct OwnInquiry {
    pub id: String,
    pub title: String,
    pub body: String,
    pub state: InquiryState,
    /// Names of the files.
    pub files: Vec<String>,
    /// The oldest first, also those whose mail did not arrive.
    pub answers: Vec<OwnAnswer>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct OwnInquiriesResponse {
    /// The latest first.
    pub inquiries: Vec<OwnInquiry>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

/// What the member who is signed in has asked, with the answers.
#[vespera::route(get, path = "/mine", tags = ["inquiries"])]
pub async fn own_inquiries(
    Extension(db): Extension<DatabaseConnection>,
    Extension(visitors): Extension<Visitors>,
    headers: HeaderMap,
    Query(query): Query<OwnInquiriesQuery>,
) -> Result<Json<OwnInquiriesResponse>, PluginError> {
    let nobody = || PluginError::unauthorized("Sign in first").with_code("SIGNED_OUT");
    let member = visitors.find(&db, &headers).await?.ok_or_else(nobody)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let pages = entries::Entity::find()
        .filter(entries::Column::MemberId.eq(&member))
        .order_by_desc(entries::Column::Number)
        .paginate(&db, page_size);
    let total = pages.num_items().await?;
    let mut inquiries = vec![];
    for own in pages.fetch_page(page - 1).await? {
        let answers = super::answers::all_replies(&db, &own.id).await?;
        let files = files::Entity::find()
            .filter(files::Column::EntryId.eq(&own.id))
            .order_by_asc(files::Column::Name)
            .all(&db)
            .await?;
        let answer = |reply: replies::Model| OwnAnswer {
            body: reply.body,
            sent_at: reply.created_at.to_rfc3339(),
        };
        inquiries.push(OwnInquiry {
            state: InquiryState::of(&own),
            files: files.into_iter().map(|file| file.name).collect(),
            answers: answers.into_iter().map(answer).collect(),
            created_at: own.created_at.to_rfc3339(),
            id: own.id,
            title: own.title,
            body: own.body,
        });
    }
    Ok(Json(OwnInquiriesResponse { inquiries, total, page, page_size }))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::Set;

    use super::*;
    use crate::routes::tests::Site;

    /// Whoever sends their own ID as the token.
    fn visitors() -> Extension<Visitors> {
        Extension(Visitors::new(Some(|_, headers| {
            Box::pin(async move {
                Ok(headers.get("authorization").map(|own| own.to_str().unwrap().to_string()))
            })
        })))
    }

    async fn mine(site: &Site, who: Option<&str>, visitors: Extension<Visitors>) -> Result<OwnInquiriesResponse, PluginError> {
        let mut headers = HeaderMap::new();
        if let Some(who) = who {
            headers.insert("authorization", who.parse().unwrap());
        }
        let db = Extension(site.db().clone());
        Ok(own_inquiries(db, visitors, headers, Query(OwnInquiriesQuery::default())).await?.0)
    }

    #[tokio::test]
    async fn members_see_their_own_inquiries_and_what_was_sent() {
        let site = Site::new().await;
        for (id, member) in [("parking", "sky"), ("group", "sky"), ("refund", "sea")] {
            let own = entries::ActiveModel {
                member_id: Set(Some(member.to_string())),
                assignee: Set(Some("kim".to_string())),
                draft: Set(Some("<p>쓰다 만 글</p>".to_string())),
                ..Default::default()
            };
            let one = entries::Entity::update_many().set(own).filter(entries::Column::Id.eq(id));
            one.exec(site.db()).await.unwrap();
        }
        site.reply("group", "answer", "failed", 0).await;
        let own = mine(&site, Some("sky"), visitors()).await.unwrap();
        let ids: Vec<_> = own.inquiries.iter().map(|own| own.id.as_str()).collect();
        assert_eq!((ids, own.total), (vec!["group", "parking"], 2));
        assert_eq!(own.inquiries[0].answers[0].body, "<p>답변</p>", "also without the mail");
        let told = serde_json::to_string(&own).unwrap();
        for secret in ["kim", "lee", "쓰다 만", "failed", "number"] {
            assert!(!told.contains(secret), "{secret} in {told}");
        }
        assert_eq!(mine(&site, Some("nobody"), visitors()).await.unwrap().total, 0);
    }

    #[rstest]
    #[case::not_signed_in(None, visitors())]
    #[case::site_without_members(Some("sky"), Extension(Visitors::default()))]
    #[tokio::test]
    async fn nobody_else_sees_any(#[case] who: Option<&str>, #[case] visitors: Extension<Visitors>) {
        let error = mine(&Site::new().await, who, visitors).await.unwrap_err();
        assert!(format!("{error:?}").contains("SIGNED_OUT"));
    }
}
