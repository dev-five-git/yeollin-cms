//! Files of inquiries. They have no public address.

use axum::{body::Body, extract::Path, http::Response, Extension};
use sea_orm::EntityTrait;
use yeollin_plugin::{
    download::download, Authorize, CurrentUser, EventBus, PluginError, RuntimeStorage,
};

use super::find;
use crate::{audit::FileDownloaded, models::files, PLUGIN_NAME};

/// Download one file. The activity log keeps who did.
#[vespera::route(get, path = "/{id}", tags = ["inquiries"])]
pub async fn download_inquiry_file(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Response<Body>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let gone = || PluginError::not_found("File not found").with_code("UNKNOWN_FILE");
    let file = files::Entity::find_by_id(&id).one(db).await?.ok_or_else(gone)?;
    let number = find(db, &file.entry_id).await?.number;
    let stored = storage.open_file(PLUGIN_NAME, &file.id).await?;
    transaction.emit(&FileDownloaded { actor: current.sub, number }).await?;
    transaction.commit().await?;
    download(stored, &file.name, &file.mime_type, file.size_bytes, "private, no-store")
}
