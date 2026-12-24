//! What webhooks tell other services.
//!
//! Events inside the CMS carry account names, drafts, and records of who read
//! personal data. None of them is passed on as it is: only seven things are told
//! outside, and only with the values that this file names.

use serde::{Deserialize, Serialize};
use serde_json::{from_value, json, to_value, Value};
use yeollin_plugin::{
    yeollin_core::{
        ContentSnapshot, CONTENT_DELETED_EVENT, CONTENT_LANGUAGES_CHANGED_EVENT, CONTENT_PUBLISHED_EVENT,
        CONTENT_TRANSLATION_SAVED_EVENT, CONTENT_UNPUBLISHED_EVENT, CONTENT_UPDATED_EVENT,
    },
    ContentStatus, EventEnvelope,
};

const FORM_SUBMITTED_EVENT: &str = "forms.submitted";
const MEDIA_UPLOADED_EVENT: &str = "media.uploaded";
const MEDIA_DELETED_EVENT: &str = "media.deleted";
const MEDIA_RESTORED_EVENT: &str = "media.restored";

/// Everything that an endpoint can ask for.
pub(crate) const EVENT_NAMES: [&str; 7] = [
    CONTENT_DELETED_EVENT,
    CONTENT_PUBLISHED_EVENT,
    CONTENT_UNPUBLISHED_EVENT,
    CONTENT_UPDATED_EVENT,
    FORM_SUBMITTED_EVENT,
    MEDIA_DELETED_EVENT,
    MEDIA_UPLOADED_EVENT,
];

/// The events inside the CMS that lead to one of them.
pub(crate) const SOURCES: [&str; 10] = [
    CONTENT_DELETED_EVENT,
    CONTENT_LANGUAGES_CHANGED_EVENT,
    CONTENT_PUBLISHED_EVENT,
    CONTENT_TRANSLATION_SAVED_EVENT,
    CONTENT_UNPUBLISHED_EVENT,
    CONTENT_UPDATED_EVENT,
    FORM_SUBMITTED_EVENT,
    MEDIA_DELETED_EVENT,
    MEDIA_RESTORED_EVENT,
    MEDIA_UPLOADED_EVENT,
];

/// The body of a delivery.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Message {
    /// Of the event. The same in every attempt.
    pub id: i64,
    pub name: String,
    pub payload: Value,
    pub created_at: chrono::DateTime<chrono::FixedOffset>,
}

impl Message {
    /// Nothing if the event stays inside.
    pub fn from_event(event: &EventEnvelope) -> serde_json::Result<Option<Self>> {
        let payload = event.payload.clone();
        let told = match event.name.as_str() {
            CONTENT_PUBLISHED_EVENT | CONTENT_UPDATED_EVENT | CONTENT_LANGUAGES_CHANGED_EVENT => {
                let OfContent { content } = from_value(payload)?;
                is_public(&content).then(|| json!({ "content": shown(content) }))
            }
            CONTENT_TRANSLATION_SAVED_EVENT => {
                let OfTranslation { locale, published } = from_value(payload)?;
                published.map(|content| json!({ "content": shown(content), "locale": locale }))
            }
            CONTENT_UNPUBLISHED_EVENT => {
                let OfContent { content } = from_value(payload)?;
                Some(json!({ "content": gone(content) }))
            }
            CONTENT_DELETED_EVENT => {
                let OfContent { content } = from_value(payload)?;
                is_public(&content).then(|| json!({ "content": gone(content) }))
            }
            FORM_SUBMITTED_EVENT => Some(to_value(from_value::<FormSubmitted>(payload)?)?),
            MEDIA_UPLOADED_EVENT | MEDIA_RESTORED_EVENT => Some(to_value(from_value::<MediaUploaded>(payload)?)?),
            MEDIA_DELETED_EVENT => Some(to_value(from_value::<MediaDeleted>(payload)?)?),
            _ => None,
        };
        // For the site that shows it, a translation is a change of the entry, and a
        // file from the trash is there like a new one.
        let name = match event.name.as_str() {
            CONTENT_TRANSLATION_SAVED_EVENT | CONTENT_LANGUAGES_CHANGED_EVENT => {
                CONTENT_UPDATED_EVENT
            }
            MEDIA_RESTORED_EVENT => MEDIA_UPLOADED_EVENT,
            name => name,
        };
        Ok(told.map(|payload| Self {
            id: event.id,
            name: name.to_string(),
            payload,
            created_at: event.created_at,
        }))
    }
}

#[derive(Deserialize)]
struct OfContent {
    content: ContentSnapshot,
}

#[derive(Deserialize)]
struct OfTranslation {
    locale: String,
    #[serde(default)]
    published: Option<ContentSnapshot>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FormSubmitted {
    form_name: String,
    number: i32,
}

#[derive(Serialize, Deserialize)]
struct MediaUploaded {
    media: MediaFile,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MediaFile {
    id: String,
    reference: String,
    original_name: String,
    mime_type: String,
    size_bytes: i64,
    alt_text: String,
    url: String,
    created_at: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MediaDeleted {
    id: String,
    reference: String,
    original_name: String,
}

fn is_public(content: &ContentSnapshot) -> bool {
    content.status == ContentStatus::Published
}

/// What the public API answers about the entry in the default language.
fn shown(content: ContentSnapshot) -> Value {
    json!({
        "id": content.id,
        "collection": content.collection,
        "title": content.title,
        "slug": content.slug,
        "fields": content.fields,
        "publishedAt": content.published_at,
        "updatedAt": content.updated_at,
    })
}

/// Enough to find the entry and take it down. Its text is not public anymore.
fn gone(content: ContentSnapshot) -> Value {
    json!({
        "id": content.id,
        "collection": content.collection,
        "title": content.title,
        "slug": content.slug,
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn entry(status: &str) -> Value {
        json!({
            "id": "a1", "collection": "pages", "title": "소개", "slug": "about",
            "status": status, "author": "haneul", "fields": { "body": "본문" },
            "createdAt": "2026-12-24T09:00:00+09:00", "updatedAt": "2026-12-24T10:00:00+09:00",
            "publishedAt": "2026-12-24T10:00:00+09:00",
        })
    }

    fn change(status: &str) -> Value {
        json!({ "actor": "haneul", "content": entry(status) })
    }

    fn translation(published: Option<Value>) -> Value {
        json!({
            "actor": "haneul", "contentId": "a1", "collection": "pages", "locale": "en",
            "title": "Unfinished", "complete": false, "published": published,
        })
    }

    fn public() -> Value {
        json!({
            "id": "a1", "collection": "pages", "title": "소개", "slug": "about",
            "fields": { "body": "본문" }, "publishedAt": "2026-12-24T10:00:00+09:00",
            "updatedAt": "2026-12-24T10:00:00+09:00",
        })
    }

    fn removed() -> Value {
        json!({ "content": { "id": "a1", "collection": "pages", "title": "소개", "slug": "about" } })
    }

    fn file(uploaded_by: Option<&str>) -> Value {
        let mut file = json!({
            "id": "f1", "reference": "r1", "originalName": "본관.png", "mimeType": "image/png",
            "sizeBytes": 12, "altText": "", "url": "/api/media/file?reference=r1",
            "createdAt": "2026-12-24T10:00:00+09:00",
        });
        if let Some(name) = uploaded_by {
            file["uploadedBy"] = name.into();
        }
        json!({ "media": file })
    }

    #[rstest]
    #[case::published("content.published", change("published"), Some(("content.published", json!({ "content": public() }))))]
    #[case::updated("content.updated", change("published"), Some(("content.updated", json!({ "content": public() }))))]
    #[case::other_languages("content.languages_changed", change("published"), Some(("content.updated", json!({ "content": public() }))))]
    #[case::other_languages_of_a_draft("content.languages_changed", change("draft"), None)]
    #[case::draft_saved("content.updated", change("draft"), None)]
    #[case::draft_created("content.created", change("draft"), None)]
    #[case::unpublished("content.unpublished", change("draft"), Some(("content.unpublished", removed())))]
    #[case::deleted("content.deleted", change("published"), Some(("content.deleted", removed())))]
    #[case::draft_deleted("content.deleted", change("draft"), None)]
    #[case::translated("content.translation_saved", translation(Some(entry("published"))), Some(("content.updated", json!({ "content": public(), "locale": "en" }))))]
    #[case::translation_in_progress("content.translation_saved", translation(None), None)]
    #[case::old_slugs("content.old_slugs_changed", json!({ "actor": "haneul", "slug": "about" }), None)]
    #[case::form("forms.submitted", json!({ "formId": "f", "submissionId": "s", "formName": "문의", "number": 3 }), Some(("forms.submitted", json!({ "formName": "문의", "number": 3 }))))]
    #[case::uploaded("media.uploaded", file(Some("haneul")), Some(("media.uploaded", file(None))))]
    #[case::file_restored("media.restored", file(Some("haneul")), Some(("media.uploaded", file(None))))]
    #[case::restored_as_a_draft("content.restored", change("draft"), None)]
    #[case::purged("trash.purged", json!({ "actor": "haneul", "id": "f1", "kind": "media", "name": "본관.png" }), None)]
    #[case::file_deleted("media.deleted", json!({ "id": "f1", "reference": "r1", "originalName": "본관.png", "actor": "haneul" }), Some(("media.deleted", json!({ "id": "f1", "reference": "r1", "originalName": "본관.png" }))))]
    #[case::account("auth.user.created", json!({ "username": "haneul", "role": "user" }), None)]
    #[case::response_read("forms.submission_viewed", json!({ "actor": "haneul" }), None)]
    fn only_public_things_leave_and_without_names(
        #[case] name: &str,
        #[case] payload: Value,
        #[case] told: Option<(&str, Value)>,
    ) {
        let event = EventEnvelope {
            id: 7,
            name: name.to_string(),
            payload,
            audit: true,
            created_at: chrono::Utc::now().into(),
        };
        let message = Message::from_event(&event).unwrap();
        assert_eq!(
            message.map(|message| (message.name, message.payload)),
            told.map(|(name, payload)| (name.to_string(), payload)),
        );
    }

    #[test]
    fn every_name_comes_from_an_event_that_is_read() {
        assert!(EVENT_NAMES.iter().all(|name| SOURCES.contains(name)));
    }
}
