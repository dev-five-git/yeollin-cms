//! Banners on their way into the trash and back.

use std::{future::Future, pin::Pin};

use sea_orm::{ActiveModelTrait, EntityTrait, IntoActiveModel};
use yeollin_plugin::{
    yeollin_core::{
        content_trash_kind, own_part_in_trash, restore_content, ContentCollections, Images,
    },
    Discarded, EventTransaction, PluginError, PluginResult, Restored, Restoring, TrashKind,
    WidgetText,
};

use crate::{
    banner::content,
    models::{banners, positions},
    position::{all_positions, bottom},
};

/// The name of the kind is the one that content of this collection has, so that the
/// languages of the site also count the banners in the trash.
pub(crate) fn kind() -> String {
    content_trash_kind(content().shape().name)
}

pub(crate) fn banners() -> TrashKind {
    TrashKind::new(kind(), WidgetText::new("Banners", "배너"), restore)
        .with_restored_note(WidgetText::new(
            "Restored the banner {name}. It is not on the site until someone shows it again.",
            "{name} 배너를 복원했습니다. 노출은 끝난 상태라 [다시 노출]을 눌러야 사이트에 보입니다.",
        ))
        .with_several_note(WidgetText::new(
            "Banners are not on the site until someone shows them again.",
            "배너는 노출이 끝난 상태로 돌아왔습니다. [다시 노출]을 눌러야 사이트에 보입니다.",
        ))
}

/// Written up to 30 days ago, so a new column of banners needs a default there.
pub(crate) fn read_own(item: &Discarded) -> PluginResult<banners::Model> {
    serde_json::from_value(own_part_in_trash(item)).map_err(unreadable)
}

pub(crate) fn unreadable(error: serde_json::Error) -> PluginError {
    tracing::error!(%error, "a banner cannot be read or written");
    PluginError::internal()
}

/// It comes back like one that someone has stopped, below the others of its position.
fn restore<'a>(
    transaction: &'a mut EventTransaction,
    Restoring { item, actor, .. }: Restoring,
) -> Pin<Box<dyn Future<Output = PluginResult<Restored>> + Send + 'a>> {
    Box::pin(async move {
        let mut own = read_own(&item)?;
        let db = transaction.connection();
        // Nobody can delete a position while the trash has a banner of it.
        if positions::Entity::find_by_id(&own.position_id).one(db).await?.is_none() {
            let first = all_positions(db).await?.into_iter().next();
            own.position_id = first.map(|position| position.id).unwrap_or_default();
        }
        own.place = bottom(db, &own.position_id).await?;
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
