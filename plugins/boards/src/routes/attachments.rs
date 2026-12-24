//! Files of posts, mounted at `/api/boards/attachments`. Everyone who works in the admin
//! uploads them, and downloads them whether or not visitors can.

use axum::{
    body::Body,
    extract::{Path, Query},
    http::Response,
    Extension, Json,
};
use sea_orm::{ActiveModelTrait, DatabaseConnection, Set};
use serde::Deserialize;
use vespera::{
    multipart::{FieldData, TypedMultipart},
    Schema,
};
use yeollin_plugin::{
    format::{safe_file_name, Format},
    yeollin_core::random_id,
    Authorize, CurrentUser, PluginError, RuntimeStorage,
};

use crate::{
    attachments::{check_board, find, remove_files, serve, Attachment},
    board::Board,
    models::attachments,
    names::unreadable,
    PLUGIN_NAME,
};

const MEGABYTE: u64 = 1024 * 1024;

#[derive(Debug, Deserialize, Schema)]
pub struct UploadAttachmentQuery {
    /// ID of the board.
    pub board: String,
}

/// A hard cap protects the temporary file before the one of the board is checked.
#[derive(vespera::Multipart, Schema)]
#[try_from_multipart(strict)]
pub struct UploadAttachmentRequest {
    #[form_data(limit = "50MiB")]
    pub file: FieldData<vespera::tempfile::NamedTempFile>,
}

/// Upload a file for a post of the board.
///
/// Save the post with its ID in `attachments` within a day, or the file is gone.
#[vespera::route(post, tags = ["posts"])]
pub async fn upload_attachment(
    Extension(db): Extension<DatabaseConnection>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<UploadAttachmentQuery>,
    TypedMultipart(upload): TypedMultipart<UploadAttachmentRequest>,
) -> Result<Json<Attachment>, PluginError> {
    current.require_staff()?;
    let board = Board::find(&db, &query.board).await?.board;
    check_board(&board)?;
    let contents = &upload.file.contents;
    let size_bytes = contents.as_file().metadata().map_err(unreadable)?.len();
    if size_bytes == 0 {
        return Err(PluginError::bad_request("The uploaded file is empty").with_code("EMPTY_FILE"));
    }
    let most = board.attachment_max_mb;
    if size_bytes > u64::from(most.unsigned_abs()) * MEGABYTE {
        return Err(PluginError::payload_too_large(format!(
            "A file for this board may have {most} MB"
        )));
    }
    let format = Format::of_upload(contents.path()).await?;

    let id = random_id();
    storage.store_file(PLUGIN_NAME, &id, contents.path()).await?;
    let file = attachments::ActiveModel {
        id: Set(id.clone()),
        board_id: Set(board.id),
        entry_id: Set(None),
        position: Set(0),
        name: Set(format.file_name(&safe_file_name(upload.file.metadata.file_name.as_deref()))),
        mime_type: Set(format.mime.to_string()),
        size_bytes: Set(i64::try_from(size_bytes).map_err(unreadable)?),
        uploaded_by: Set(current.sub),
        created_at: Set(chrono::Utc::now().into()),
    }
    .insert(&db)
    .await;
    if file.is_err() {
        remove_files(&storage, vec![id]).await;
    }
    Ok(Json(file?.into()))
}

/// Download a file, also of a draft.
#[vespera::route(get, path = "/{id}", tags = ["posts"])]
pub async fn download_attachment(
    Extension(db): Extension<DatabaseConnection>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Response<Body>, PluginError> {
    current.require_staff()?;
    serve(&storage, find(&db, &id).await?, "private, no-store").await
}
