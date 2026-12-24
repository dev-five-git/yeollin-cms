//! Popups on their way into the trash and back.

use std::{future::Future, pin::Pin};

use sea_orm::{ActiveModelTrait, IntoActiveModel};
use yeollin_plugin::{
    yeollin_core::{
        content_trash_kind, own_part_in_trash, restore_content, ContentCollections, Images,
    },
    EventTransaction, PluginError, PluginResult, Restored, Restoring, TrashKind, WidgetText,
};

use crate::{
    models::popups,
    popup::{content, end},
};

/// The name of the kind is the one that content of this collection has, so that the
/// languages of the site also count the popups in the trash.
pub(crate) fn popups() -> TrashKind {
    let kind = content_trash_kind(content().shape().name);
    TrashKind::new(kind, WidgetText::new("Popups", "팝업"), restore)
        .with_restored_note(WidgetText::new(
            "Restored the popup {name}. It is not on the site until someone shows it again.",
            "{name} 팝업을 복원했습니다. 노출은 끝난 상태라 [다시 노출]을 눌러야 사이트에 보입니다.",
        ))
        .with_several_note(WidgetText::new(
            "Popups are not on the site until someone shows them again.",
            "팝업은 노출이 끝난 상태로 돌아왔습니다. [다시 노출]을 눌러야 사이트에 보입니다.",
        ))
}

pub(crate) fn unreadable(error: serde_json::Error) -> PluginError {
    tracing::error!(%error, "a popup cannot be read or written");
    PluginError::internal()
}

/// It comes back like one that someone has stopped, below all others.
fn restore<'a>(
    transaction: &'a mut EventTransaction,
    Restoring { item, actor, .. }: Restoring,
) -> Pin<Box<dyn Future<Output = PluginResult<Restored>> + Send + 'a>> {
    Box::pin(async move {
        // Written up to 30 days ago, so a new column of popups needs a default there.
        let mut own: popups::Model =
            serde_json::from_value(own_part_in_trash(&item)).map_err(unreadable)?;
        own.place = end(transaction.connection(), false).await?;
        own.stopped_at = Some(chrono::Utc::now().into());
        own.stopped_by = Some(actor.clone());
        own.restored = true;
        own.seen = false;
        let collections = ContentCollections::new([content().shape()], Images::Served);
        restore_content(transaction, &collections, &actor, &item, None).await?;
        own.into_active_model().reset_all().insert(transaction.connection()).await?;
        Ok(Restored::Done)
    })
}
