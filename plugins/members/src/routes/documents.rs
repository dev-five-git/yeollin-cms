//! What members are asked about policies. Only administrators have to do with it, as with
//! the policies themselves.

use axum::{extract::Path, Extension, Json};
use serde::{Deserialize, Serialize};
use serde_json::json;
use vespera::Schema;
use yeollin_plugin::{
    names::shown,
    yeollin_core::{ContentLanguages, Images},
    Authorize, CurrentUser, EventBus, PluginError, PluginResult, SettingChange,
};

use crate::{
    audit::DocumentChanged,
    consent::{
        all_documents, asks_again, count_agreed, count_members, is_answered, set_asks,
        set_asks_again, Asks, Document,
    },
};

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberDocument {
    /// ID of the kind of policy.
    pub kind_id: String,
    pub asks: Asks,
    /// Someone has answered already, so `asks` cannot change anymore.
    pub locked: bool,
    /// Whether a version is in force, so that people are asked at all.
    pub in_force: bool,
    /// Members who have not agreed to any version.
    pub without_consent: u64,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberDocumentsResponse {
    /// People who are members now.
    pub members: u64,
    /// In the order of the policies.
    pub documents: Vec<MemberDocument>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMemberDocumentRequest {
    pub asks: Option<Asks>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberVersion {
    /// Whether members have to agree again once it is in force.
    pub asks_again: bool,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMemberVersionRequest {
    pub asks_again: Option<bool>,
}

async fn shown_document(
    db: &sea_orm::DatabaseConnection,
    document: &Document,
    members: u64,
) -> PluginResult<MemberDocument> {
    Ok(MemberDocument {
        kind_id: document.kind_id.clone(),
        asks: document.asks,
        locked: is_answered(db, &document.kind_id).await?,
        in_force: document.current().is_some(),
        without_consent: members.saturating_sub(count_agreed(db, &document.kind_id).await?),
    })
}

async fn find(events: &EventBus, images: Images, kind_id: &str) -> PluginResult<Document> {
    all_documents(events.database(), events, images)
        .await?
        .into_iter()
        .find(|own| own.kind_id == kind_id)
        .ok_or_else(|| PluginError::not_found("Policy not found").with_code("UNKNOWN_KIND"))
}

/// List what members are asked about each policy.
#[vespera::route(get, tags = ["members"])]
pub async fn list_member_documents(
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<MemberDocumentsResponse>, PluginError> {
    current.require_role("admin")?;
    let db = events.database();
    let members = count_members(db).await?;
    let mut documents = vec![];
    for document in all_documents(db, &events, images).await? {
        documents.push(shown_document(db, &document, members).await?);
    }
    Ok(Json(MemberDocumentsResponse { members, documents }))
}

/// Change what members are asked about a policy, before anyone has answered.
#[vespera::route(patch, path = "/{kind_id}", tags = ["members"])]
pub async fn update_member_document(
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(kind_id): Path<String>,
    Json(request): Json<UpdateMemberDocumentRequest>,
) -> Result<Json<MemberDocument>, PluginError> {
    current.require_role("admin")?;
    let db = events.database();
    let mut document = find(&events, images, &kind_id).await?;
    if let Some(asks) = request.asks.filter(|asks| *asks != document.asks) {
        let mut transaction = events.begin().await?;
        if is_answered(transaction.connection(), &kind_id).await? {
            return Err(PluginError::conflict("Members have answered about this policy")
                .with_code("HAS_ANSWERS"));
        }
        set_asks(transaction.connection(), &kind_id, asks).await?;
        let languages = ContentLanguages::load(transaction.connection()).await?;
        transaction
            .emit(&DocumentChanged {
                actor: current.sub,
                id: kind_id,
                name: shown(&document.names, &languages).to_string(),
                changes: vec![SettingChange {
                    key: "asks".to_string(),
                    before: json!(document.asks),
                    after: json!(asks),
                }],
            })
            .await?;
        transaction.commit().await?;
        document.asks = asks;
    }
    let members = count_members(db).await?;
    Ok(Json(shown_document(db, &document, members).await?))
}

/// The policy that a version belongs to. Whether the version has taken effect comes with it.
async fn find_version(
    events: &EventBus,
    images: Images,
    id: &str,
) -> PluginResult<(Document, bool)> {
    for document in all_documents(events.database(), events, images).await? {
        let started = document.started.iter().any(|own| own.id == id);
        if started || document.next.as_ref().is_some_and(|own| own.id == id) {
            return Ok((document, started));
        }
    }
    Err(PluginError::not_found("Version not found").with_code("UNKNOWN_VERSION"))
}

/// Tell whether members have to agree again to a version.
#[vespera::route(get, path = "/versions/{id}", tags = ["members"])]
pub async fn read_member_version(
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<MemberVersion>, PluginError> {
    current.require_role("admin")?;
    find_version(&events, images, &id).await?;
    Ok(Json(MemberVersion { asks_again: asks_again(events.database(), &id).await? }))
}

/// Say whether members have to agree again, before the version is in force.
#[vespera::route(patch, path = "/versions/{id}", tags = ["members"])]
pub async fn update_member_version(
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdateMemberVersionRequest>,
) -> Result<Json<MemberVersion>, PluginError> {
    current.require_role("admin")?;
    let (document, started) = find_version(&events, images, &id).await?;
    let before = asks_again(events.database(), &id).await?;
    let after = request.asks_again.unwrap_or(before);
    if after != before {
        // People have been asked by then, or told that they are not.
        if started {
            let over = "This version has taken effect";
            return Err(PluginError::conflict(over).with_code("ALREADY_STARTED"));
        }
        let mut transaction = events.begin().await?;
        set_asks_again(transaction.connection(), &id, after).await?;
        let languages = ContentLanguages::load(transaction.connection()).await?;
        let number = document.next.map_or(0, |own| own.number);
        transaction
            .emit(&DocumentChanged {
                actor: current.sub,
                name: format!("{} v{number}", shown(&document.names, &languages)),
                id,
                changes: vec![SettingChange {
                    key: "asksAgain".to_string(),
                    before: json!(before),
                    after: json!(after),
                }],
            })
            .await?;
        transaction.commit().await?;
    }
    Ok(Json(MemberVersion { asks_again: after }))
}
