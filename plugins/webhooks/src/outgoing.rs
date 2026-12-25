//! What webhooks tell other services.
//!
//! Events inside the CMS carry account names, drafts, and records of who read
//! personal data. None of them is passed on as it is: only eight things are told
//! outside, and only with the values that this file names.

use serde::{Deserialize, Serialize};
use serde_json::{from_value, json, to_value, Value};
use yeollin_plugin::{
    yeollin_core::{
        ContentSnapshot, CONTENT_DELETED_EVENT, CONTENT_LANGUAGES_CHANGED_EVENT, CONTENT_PUBLISHED_EVENT,
        CONTENT_SEEN_CHANGED_EVENT,
        CONTENT_TRANSLATION_SAVED_EVENT, CONTENT_UNPUBLISHED_EVENT, CONTENT_UPDATED_EVENT,
    },
    ContentStatus, EventEnvelope,
};

const FORM_SUBMITTED_EVENT: &str = "forms.submitted";
const INQUIRY_RECEIVED_EVENT: &str = "inquiries.received";
const MEDIA_UPLOADED_EVENT: &str = "media.uploaded";
const MEDIA_DELETED_EVENT: &str = "media.deleted";
const MEDIA_RESTORED_EVENT: &str = "media.restored";

/// Everything that an endpoint can ask for.
pub(crate) const EVENT_NAMES: [&str; 8] = [
    CONTENT_DELETED_EVENT,
    CONTENT_PUBLISHED_EVENT,
    CONTENT_UNPUBLISHED_EVENT,
    CONTENT_UPDATED_EVENT,
    FORM_SUBMITTED_EVENT,
    INQUIRY_RECEIVED_EVENT,
    MEDIA_DELETED_EVENT,
    MEDIA_UPLOADED_EVENT,
];

/// The events inside the CMS that lead to one of them.
pub(crate) const SOURCES: [&str; 12] = [
    CONTENT_DELETED_EVENT,
    CONTENT_LANGUAGES_CHANGED_EVENT,
    CONTENT_PUBLISHED_EVENT,
    CONTENT_SEEN_CHANGED_EVENT,
    CONTENT_TRANSLATION_SAVED_EVENT,
    CONTENT_UNPUBLISHED_EVENT,
    CONTENT_UPDATED_EVENT,
    FORM_SUBMITTED_EVENT,
    INQUIRY_RECEIVED_EVENT,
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
        // For the site that shows it, a translation is a change of the entry, and a file
        // from the trash is there like a new one.
        let told = match event.name.as_str() {
            name @ (CONTENT_PUBLISHED_EVENT
            | CONTENT_UPDATED_EVENT
            | CONTENT_LANGUAGES_CHANGED_EVENT
            | CONTENT_SEEN_CHANGED_EVENT
            | CONTENT_UNPUBLISHED_EVENT
            | CONTENT_DELETED_EVENT) => told_of(name, from_value::<OfContent>(payload)?.content),
            CONTENT_TRANSLATION_SAVED_EVENT => {
                let OfTranslation { locale, published } = from_value(payload)?;
                published.map(|content| {
                    let payload = json!({ "content": shown(content), "locale": locale });
                    (CONTENT_UPDATED_EVENT, payload)
                })
            }
            FORM_SUBMITTED_EVENT => {
                Some((FORM_SUBMITTED_EVENT, to_value(from_value::<FormSubmitted>(payload)?)?))
            }
            INQUIRY_RECEIVED_EVENT => {
                Some((INQUIRY_RECEIVED_EVENT, to_value(from_value::<InquiryReceived>(payload)?)?))
            }
            MEDIA_UPLOADED_EVENT | MEDIA_RESTORED_EVENT => {
                Some((MEDIA_UPLOADED_EVENT, to_value(from_value::<MediaUploaded>(payload)?)?))
            }
            MEDIA_DELETED_EVENT => {
                Some((MEDIA_DELETED_EVENT, to_value(from_value::<MediaDeleted>(payload)?)?))
            }
            _ => None,
        };
        Ok(told.map(|(name, payload)| Self {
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

/// Neither who asks nor what.
#[derive(Serialize, Deserialize)]
struct InquiryReceived {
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

/// What visitors notice of an event. Nothing if they could not see the entry before,
/// and still cannot.
fn told_of(event: &str, content: ContentSnapshot) -> Option<(&'static str, Value)> {
    let public = content.status == ContentStatus::Published;
    let (before, now) = match (&content.own, event) {
        (Some(own), _) => (own.seen_before, own.seen),
        (None, CONTENT_PUBLISHED_EVENT) => (false, public),
        (None, CONTENT_UNPUBLISHED_EVENT) => (true, false),
        (None, CONTENT_DELETED_EVENT) => (public, false),
        (None, _) => (public, public),
    };
    match (before, now) {
        (false, false) => None,
        (false, true) => Some((CONTENT_PUBLISHED_EVENT, json!({ "content": shown(content) }))),
        (true, true) => Some((CONTENT_UPDATED_EVENT, json!({ "content": shown(content) }))),
        (true, false) => {
            let name = match event {
                CONTENT_DELETED_EVENT => CONTENT_DELETED_EVENT,
                _ => CONTENT_UNPUBLISHED_EVENT,
            };
            Some((name, json!({ "content": gone(content) })))
        }
    }
}

/// What the public API answers about the entry in the default language.
fn shown(content: ContentSnapshot) -> Value {
    let more = json!({
        "fields": content.fields.clone(),
        "publishedAt": content.published_at.clone(),
        "updatedAt": content.updated_at.clone(),
    });
    merged(gone(content), more)
}

/// Enough to find the entry and take it down. Its text is not public anymore.
fn gone(content: ContentSnapshot) -> Value {
    let address = match content.own {
        Some(own) => Value::Object(own.address),
        None => json!({ "slug": content.slug }),
    };
    let entry = json!({
        "id": content.id,
        "collection": content.collection,
        "title": content.title,
    });
    merged(entry, address)
}

fn merged(mut one: Value, other: Value) -> Value {
    if let (Value::Object(one), Value::Object(other)) = (&mut one, other) {
        one.extend(other);
    }
    one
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

    fn post(status: &str, seen_before: bool, seen: bool) -> Value {
        let mut post = entry(status);
        post["collection"] = "posts".into();
        post["own"] = json!({
            "seenBefore": seen_before, "seen": seen,
            "address": { "board": "notice", "number": 12 },
        });
        json!({ "actor": "haneul", "content": post })
    }

    fn post_address() -> Value {
        json!({ "id": "a1", "collection": "posts", "title": "소개", "board": "notice", "number": 12 })
    }

    fn public_post() -> Value {
        json!({ "content": merged(post_address(), json!({
            "fields": { "body": "본문" }, "publishedAt": "2026-12-24T10:00:00+09:00",
            "updatedAt": "2026-12-24T10:00:00+09:00",
        })) })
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
    #[case::post_published("content.published", post("published", false, true), Some(("content.published", public_post())))]
    #[case::post_of_a_private_board("content.published", post("published", false, false), None)]
    #[case::post_updated("content.updated", post("published", true, true), Some(("content.updated", public_post())))]
    #[case::post_taken_down("content.unpublished", post("draft", true, false), Some(("content.unpublished", json!({ "content": post_address() }))))]
    #[case::planned_time_has_come("content.seen_changed", post("published", false, true), Some(("content.published", public_post())))]
    #[case::last_day_is_over("content.seen_changed", post("published", true, false), Some(("content.unpublished", json!({ "content": post_address() }))))]
    #[case::post_deleted("content.deleted", post("published", true, false), Some(("content.deleted", json!({ "content": post_address() }))))]
    #[case::translated("content.translation_saved", translation(Some(entry("published"))), Some(("content.updated", json!({ "content": public(), "locale": "en" }))))]
    #[case::translation_in_progress("content.translation_saved", translation(None), None)]
    #[case::old_slugs("content.old_slugs_changed", json!({ "actor": "haneul", "slug": "about" }), None)]
    #[case::form("forms.submitted", json!({ "formId": "f", "submissionId": "s", "formName": "문의", "number": 3 }), Some(("forms.submitted", json!({ "formName": "문의", "number": 3 }))))]
    #[case::inquiry("inquiries.received", json!({ "inquiryId": "i", "number": 812 }), Some(("inquiries.received", json!({ "number": 812 }))))]
    #[case::inquiry_read("inquiries.viewed", json!({ "actor": "haneul", "number": 812 }), None)]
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
