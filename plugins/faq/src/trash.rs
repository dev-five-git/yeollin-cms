//! Questions on their way into the trash and back.

use std::{future::Future, pin::Pin};

use sea_orm::{ActiveModelTrait, EntityTrait, IntoActiveModel};
use yeollin_plugin::{
    names::unreadable,
    yeollin_core::{
        content_trash_kind, own_part_in_trash, restore_content, ContentCollections, Images,
    },
    EventTransaction, PluginResult, Restored, Restoring, TrashKind, WidgetText,
};

use crate::{
    models::{question_categories, questions},
    question::{bottom, content},
};

/// The name of the kind is the one that content of this collection has, so that the
/// languages of the site also count the questions in the trash.
pub(crate) fn questions() -> TrashKind {
    let kind = content_trash_kind(content().shape().name);
    TrashKind::new(kind, WidgetText::new("FAQ", "FAQ"), restore)
        .with_restored_note(WidgetText::new(
            "Restored the question {name}, which is private. Make it public to show it on the site.",
            "{name} 질문을 비공개로 복원했습니다. 공개를 켜야 사이트에 보입니다.",
        ))
        .with_several_note(WidgetText::new(
            "Questions came back private. Make them public to show them on the site.",
            "질문은 비공개로 돌아왔습니다. 공개를 켜야 사이트에 보입니다.",
        ))
}

/// It comes back private, below the others of its category. Without one if that is gone.
fn restore<'a>(
    transaction: &'a mut EventTransaction,
    Restoring { item, actor, .. }: Restoring,
) -> Pin<Box<dyn Future<Output = PluginResult<Restored>> + Send + 'a>> {
    Box::pin(async move {
        // Written up to 30 days ago, so a new column of questions needs a default there.
        let mut own: questions::Model =
            serde_json::from_value(own_part_in_trash(&item)).map_err(unreadable)?;
        let db = transaction.connection();
        if let Some(id) = own.category_id.take() {
            let category = question_categories::Entity::find_by_id(id).one(db).await?;
            own.category_id = category.map(|category| category.id);
        }
        own.place = bottom(db, own.category_id.as_deref()).await?;
        let collections = ContentCollections::new([content().shape()], Images::Served);
        restore_content(transaction, &collections, &actor, &item, None).await?;
        own.into_active_model().reset_all().insert(transaction.connection()).await?;
        Ok(Restored::Done)
    })
}
