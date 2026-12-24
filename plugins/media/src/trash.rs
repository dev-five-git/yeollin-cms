//! Files on their way into the trash and back.

use std::{future::Future, pin::Pin};

use sea_orm::{ActiveModelTrait, ConnectionTrait, EntityTrait, Set};
use serde::Serialize;
use yeollin_plugin::{
    Discarded, Event, EventTransaction, PluginError, PluginResult, Restored, Restoring, Trash,
    TrashKind, WidgetText,
};

use crate::{models::asset, routes::MediaResponse, PLUGIN_NAME};

pub(crate) fn kind() -> TrashKind {
    TrashKind::new(PLUGIN_NAME, WidgetText::new("Media", "미디어"), restore)
}

/// The address of the file finds nothing from now on. The file itself stays if the
/// trash keeps it.
pub(crate) async fn discard(
    db: &impl ConnectionTrait,
    trash: Trash,
    actor: &str,
    file: asset::Model,
) -> PluginResult<()> {
    asset::Entity::delete_by_id(&file.id).exec(db).await?;
    let file = MediaResponse::from(file);
    let item = Discarded {
        id: file.id.clone(),
        kind: PLUGIN_NAME.to_string(),
        name: file.original_name.clone(),
        storage: Some(PLUGIN_NAME.to_string()),
        size_bytes: file.size_bytes,
        data: serde_json::to_value(file).map_err(unreadable)?,
        parent: None,
    };
    trash.discard(db, actor, item).await?;
    Ok(())
}

/// Content that refers to the file shows it again, as its address is the same.
fn restore<'a>(
    transaction: &'a mut EventTransaction,
    Restoring { item, actor, .. }: Restoring,
) -> Pin<Box<dyn Future<Output = PluginResult<Restored>> + Send + 'a>> {
    Box::pin(async move {
        let media: MediaResponse = serde_json::from_value(item.data).map_err(unreadable)?;
        asset::ActiveModel {
            id: Set(media.id.clone()),
            reference: Set(media.reference.clone()),
            original_name: Set(media.original_name.clone()),
            mime_type: Set(media.mime_type.clone()),
            size_bytes: Set(media.size_bytes),
            uploaded_by: Set(media.uploaded_by.clone()),
            created_at: Set(media.created_at.parse().map_err(unreadable)?),
            alt_text: Set(media.alt_text.clone()),
        }
        .insert(transaction.connection())
        .await?;
        transaction.emit(&MediaRestored { actor, media }).await?;
        Ok(Restored::Done)
    })
}

fn unreadable(error: impl std::fmt::Display) -> PluginError {
    tracing::error!(%error, "A file in the trash cannot be read or written");
    PluginError::internal()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaRestored {
    actor: String,
    media: MediaResponse,
}

impl Event for MediaRestored {
    const NAME: &'static str = "media.restored";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.media.original_name.clone())
    }
}
