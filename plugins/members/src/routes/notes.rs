//! What administrators write about a member for each other. Members never see it.

use axum::{extract::Path, Extension, Json};
use chrono::Utc;
use sea_orm::{ActiveModelTrait, ConnectionTrait, EntityTrait, IntoActiveModel, Set};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{Authorize, CurrentUser, EventBus, PluginError, PluginResult};

use super::accounts::MemberNote;
use crate::{finding::find_member, joining::problem, models::notes, rules};

const MAX_NOTE_CHARS: usize = 1_000;

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct AddMemberNoteRequest {
    pub member_id: String,
    pub text: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct EditMemberNoteRequest {
    pub text: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteMemberNoteResponse {
    pub deleted_id: i64,
}

fn written(text: Option<String>) -> PluginResult<String> {
    rules::text(&text.unwrap_or_default(), MAX_NOTE_CHARS)
        .map_err(|reason| problem("text", reason))
}

/// Nobody changes what someone else has written.
async fn own_note(
    db: &impl ConnectionTrait,
    id: i64,
    current: &CurrentUser,
) -> PluginResult<notes::Model> {
    let note = notes::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Note not found").with_code("UNKNOWN_NOTE"))?;
    if note.author != current.sub {
        return Err(PluginError::forbidden("Someone else wrote this").with_code("NOT_YOURS"));
    }
    Ok(note)
}

/// Write something down about a member.
#[vespera::route(post, tags = ["members"])]
pub async fn add_member_note(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<AddMemberNoteRequest>,
) -> Result<Json<MemberNote>, PluginError> {
    current.require_staff()?;
    let text = written(request.text)?;
    let transaction = events.begin().await?;
    transaction.expect_new("members/notes", &current.sub).await?;
    let db = transaction.connection();
    let member = find_member(db, &request.member_id).await?;
    let note = notes::ActiveModel {
        member_id: Set(member.id),
        author: Set(current.sub.clone()),
        text: Set(text),
        created_at: Set(Utc::now().fixed_offset()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    transaction.made("members/notes", &current.sub, &note.id.to_string()).await?;
    transaction.commit().await?;
    Ok(Json(note.into()))
}

/// Change a note of one's own.
#[vespera::route(patch, path = "/{id}", tags = ["members"])]
pub async fn edit_member_note(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i64>,
    Json(request): Json<EditMemberNoteRequest>,
) -> Result<Json<MemberNote>, PluginError> {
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
#[vespera::route(delete, path = "/{id}", tags = ["members"])]
pub async fn delete_member_note(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i64>,
) -> Result<Json<DeleteMemberNoteResponse>, PluginError> {
    current.require_staff()?;
    let db = events.database();
    let note = own_note(db, id, &current).await?;
    notes::Entity::delete_by_id(note.id).exec(db).await?;
    Ok(Json(DeleteMemberNoteResponse { deleted_id: note.id }))
}
