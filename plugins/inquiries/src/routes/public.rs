//! What visitors do on the site.
//!
//! Members can send the token of their session as `Authorization: Bearer …`.

use axum::{
    extract::{Multipart, Query},
    http::HeaderMap,
    Extension, Json,
};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    uploads::{read_answers, read_files},
    yeollin_core::ContentLanguages,
    EventBus, Mailer, PluginError, RuntimeStorage, Visitors,
};

use crate::{
    settings::{Consent, InquirySettings},
    state::period,
    submit::{
        check_file, check_room, save, save_with_files, SubmitInquiryRequest, SubmitInquiryResponse,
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
    check_room(events.database(), 1).await?;
    let uploads = read_files(&mut multipart, check_file).await?;
    let response = save_with_files(events, mailer, storage, request, member_id, uploads).await?;
    Ok(Json(response))
}
