//! Files of responses, mounted at `/api/forms/files`. They have no public address.

use axum::{body::Body, extract::Path, http::Response, Extension};
use sea_orm::EntityTrait;
use serde::Serialize;
use yeollin_plugin::{
    download::download, AuditKind, Authorize, CurrentUser, Event, EventBus, PluginError,
    RuntimeStorage,
};

use super::{canonical_id, submissions::find_submission};
use crate::{models::file, PLUGIN_NAME};

/// The name of the file is left out, as people name files after themselves.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileDownloaded {
    actor: String,
    form_id: String,
    form_name: String,
    submission_id: String,
    number: i32,
    file_id: String,
}

impl Event for FileDownloaded {
    const NAME: &'static str = "forms.file-downloaded";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(format!("{} #{}", self.form_name, self.number))
    }
}

/// Download one file. The activity log keeps who did
#[vespera::route(get, path = "/{id}", tags = ["forms"])]
pub async fn download_file(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Response<Body>, PluginError> {
    current.require_staff()?;
    let gone = || PluginError::not_found("File not found");
    let id = canonical_id(&id).ok_or_else(gone)?;
    let mut transaction = events.begin().await?;
    let model = file::Entity::find_by_id(&id)
        .one(transaction.connection())
        .await?
        .ok_or_else(gone)?;
    let (response, form_name) =
        find_submission(transaction.connection(), &model.submission_id).await?;
    let stored = storage.open_file(PLUGIN_NAME, &model.id).await?;
    transaction
        .emit(&FileDownloaded {
            actor: current.sub,
            form_id: response.form_id,
            form_name,
            submission_id: response.id,
            number: response.number,
            file_id: model.id,
        })
        .await?;
    transaction.commit().await?;

    let caching = "private, no-store";
    download(stored, &model.name, &model.mime_type, model.size_bytes, caching)
}
