//! Inquiries as a file, once the reason is on record.

use std::collections::BTreeMap;

use axum::{Extension, Json};
use sea_orm::EntityTrait;
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::RichText, Authorize, CurrentUser, EventBus, ExportReason, PluginError,
};

use crate::{
    audit::InquiriesExported,
    finding::{names_of, InquiryConditions},
    models::{files, replies},
    state::InquiryState,
};

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportInquiriesRequest {
    pub conditions: Option<InquiryConditions>,
    pub reason: ExportReason,
    /// Needed for `other`.
    pub reason_detail: Option<String>,
}

/// Nothing of it is hidden.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportedInquiry {
    pub number: i32,
    pub title: String,
    pub name: String,
    pub email: String,
    pub body: String,
    pub state: InquiryState,
    /// Username.
    pub assignee: Option<String>,
    /// Names only.
    pub files: Vec<String>,
    /// Without formatting, the oldest first.
    pub answers: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportInquiriesResponse {
    /// The latest first.
    pub inquiries: Vec<ExportedInquiry>,
    /// Names of administrators, by their usernames.
    pub people: BTreeMap<String, String>,
}

/// Every inquiry that fits the conditions.
#[vespera::route(post, tags = ["inquiries"])]
pub async fn export_inquiries(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<ExportInquiriesRequest>,
) -> Result<Json<ExportInquiriesResponse>, PluginError> {
    current.require_staff()?;
    let reason_detail = request.reason.detail(request.reason_detail.as_deref())?;
    let db = events.database();
    let conditions = request.conditions.unwrap_or_default();
    let found = conditions.find(&Clock::read(db).await?)?.all(db).await?;
    // Of every inquiry, as a question for these would have too many values.
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in files::Entity::find().all(db).await? {
        names.entry(file.entry_id).or_default().push(file.name);
    }
    let mut answers: BTreeMap<String, Vec<replies::Model>> = BTreeMap::new();
    for reply in replies::Entity::find().all(db).await? {
        answers.entry(reply.entry_id.clone()).or_default().push(reply);
    }
    let inquiries: Vec<_> = found
        .into_iter()
        .map(|own| {
            let mut answers = answers.remove(&own.id).unwrap_or_default();
            answers.sort_by_key(|reply| reply.created_at);
            let text = |reply: &replies::Model| RichText::from_html(&reply.body).plain_text();
            ExportedInquiry {
                state: InquiryState::of(&own),
                files: names.remove(&own.id).unwrap_or_default(),
                answers: answers.iter().map(text).collect(),
                created_at: own.created_at.to_rfc3339(),
                number: own.number,
                title: own.title,
                name: own.name,
                email: own.email,
                body: own.body,
                assignee: own.assignee,
            }
        })
        .collect();

    let mut transaction = events.begin().await?;
    transaction
        .emit(&InquiriesExported {
            actor: current.sub,
            reason: request.reason,
            reason_detail,
            searched: conditions.is_search(),
            state: conditions.state,
            assignee: conditions.assignee,
            unassigned: conditions.unassigned == Some(true),
            member_id: conditions.member_id,
            from: conditions.from,
            to: conditions.to,
            count: inquiries.len(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(ExportInquiriesResponse { inquiries, people: names_of(db).await? }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::tests::{kim, Site};

    #[tokio::test]
    async fn a_file_has_everything_and_the_log_only_why() {
        let site = Site::new().await;
        site.reply("group", "9", "sent", 0).await;
        site.reply("group", "1", "sent", 1).await;
        let request = |reason, detail: Option<&str>| {
            let conditions = InquiryConditions { search: Some("김하늘".to_string()), ..Default::default() };
            let request = ExportInquiriesRequest {
                conditions: Some(conditions),
                reason,
                reason_detail: detail.map(String::from),
            };
            export_inquiries(Extension(site.events.clone()), kim(), Json(request))
        };
        assert!(request(ExportReason::Other, None).await.is_err());
        assert!(site.log().await.is_empty());
        let file = request(ExportReason::Work, None).await.unwrap().0;
        let [own] = &file.inquiries[..] else { panic!("{file:?}") };
        assert_eq!((own.name.as_str(), own.email.as_str()), ("김하늘", "group@example.com"));
        assert_eq!(own.answers, ["답변", "답변"]);
        assert_eq!(site.log().await, [("inquiries.exported".to_string(), None)]);
        let (log, _) = site.events.audited_events(0, 1, &Default::default()).await.unwrap();
        assert!(!log[0].payload.to_string().contains("하늘"));
        assert_eq!((&log[0].payload["searched"], &log[0].payload["count"]), (&true.into(), &1.into()));
    }
}
