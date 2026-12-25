//! What administrators write about an inquiry for each other. Whoever asked never sees it.

use axum::{extract::Path, Extension, Json};
use chrono::Utc;
use sea_orm::{ActiveModelTrait, ConnectionTrait, EntityTrait, IntoActiveModel, Set};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{Authorize, CurrentUser, EventBus, PluginError, PluginResult};

use super::find;
use crate::models::notes;

/// As with the notes about members.
const MAX_NOTE_CHARS: usize = 1_000;

#[derive(Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryNote {
    pub id: i64,
    /// Username.
    pub author: String,
    pub text: String,
    pub created_at: String,
    pub edited_at: Option<String>,
}

impl From<notes::Model> for InquiryNote {
    fn from(own: notes::Model) -> Self {
        Self {
            id: own.id,
            author: own.author,
            text: own.text,
            created_at: own.created_at.to_rfc3339(),
            edited_at: own.edited_at.map(|time| time.to_rfc3339()),
        }
    }
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct AddInquiryNoteRequest {
    pub inquiry_id: String,
    pub text: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct EditInquiryNoteRequest {
    pub text: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteInquiryNoteResponse {
    pub deleted_id: i64,
}

fn written(text: Option<String>) -> PluginResult<String> {
    let text = text.unwrap_or_default().trim().to_string();
    match text.chars().count() {
        0 => Err(PluginError::invalid_fields([("text", "missing")])),
        length if length > MAX_NOTE_CHARS => Err(PluginError::invalid_fields([("text", "tooLong")])),
        _ => Ok(text),
    }
}

/// Nobody changes what someone else has written.
async fn own_note(
    db: &impl ConnectionTrait,
    id: i64,
    current: &CurrentUser,
) -> PluginResult<notes::Model> {
    let gone = || PluginError::not_found("Note not found").with_code("UNKNOWN_NOTE");
    let note = notes::Entity::find_by_id(id).one(db).await?.ok_or_else(gone)?;
    if note.author != current.sub {
        return Err(PluginError::forbidden("Someone else wrote this").with_code("NOT_YOURS"));
    }
    Ok(note)
}

/// Write something down about an inquiry.
#[vespera::route(post, tags = ["inquiries"])]
pub async fn add_inquiry_note(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<AddInquiryNoteRequest>,
) -> Result<Json<InquiryNote>, PluginError> {
    current.require_staff()?;
    let text = written(request.text)?;
    let transaction = events.begin().await?;
    transaction.expect_new("inquiries/notes", &current.sub).await?;
    let db = transaction.connection();
    let entry = find(db, &request.inquiry_id).await?;
    let note = notes::ActiveModel {
        entry_id: Set(entry.id),
        author: Set(current.sub.clone()),
        text: Set(text),
        created_at: Set(Utc::now().fixed_offset()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    transaction.made("inquiries/notes", &current.sub, &note.id.to_string()).await?;
    transaction.commit().await?;
    Ok(Json(note.into()))
}

/// Change a note of one's own.
#[vespera::route(patch, path = "/{id}", tags = ["inquiries"])]
pub async fn edit_inquiry_note(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i64>,
    Json(request): Json<EditInquiryNoteRequest>,
) -> Result<Json<InquiryNote>, PluginError> {
    current.require_staff()?;
    let text = written(request.text)?;
    let db = events.database();
    let note = own_note(db, id, &current).await?;
    // Such as one that comes again, because only the answer got lost.
    if note.text == text {
        return Ok(Json(note.into()));
    }
    let mut note = note.into_active_model();
    note.text = Set(text);
    note.edited_at = Set(Some(Utc::now().fixed_offset()));
    Ok(Json(note.update(db).await?.into()))
}

/// Delete a note of one's own for good.
#[vespera::route(delete, path = "/{id}", tags = ["inquiries"])]
pub async fn delete_inquiry_note(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i64>,
) -> Result<Json<DeleteInquiryNoteResponse>, PluginError> {
    current.require_staff()?;
    let db = events.database();
    let note = own_note(db, id, &current).await?;
    notes::Entity::delete_by_id(note.id).exec(db).await?;
    Ok(Json(DeleteInquiryNoteResponse { deleted_id: note.id }))
}
