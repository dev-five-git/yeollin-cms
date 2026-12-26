//! Inquiries that go, with everything that belongs to them.

use sea_orm::{ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter};
use yeollin_plugin::{yeollin_core::Erasure, JobContext, Mailer, PluginResult, RuntimeStorage};

use crate::{
    models::{entries, files, notes, replies},
    PLUGIN_NAME,
};

/// Delete an inquiry for good. Answers that have not gone out yet are not sent.
///
/// The files go first. If one cannot be removed, everything stays, so that nobody thinks it
/// is gone.
pub(crate) async fn erase(
    db: &DatabaseTransaction,
    mailer: Mailer,
    storage: &RuntimeStorage,
    id: &str,
) -> PluginResult<()> {
    for file in files::Entity::find().filter(files::Column::EntryId.eq(id)).all(db).await? {
        storage.remove_file(PLUGIN_NAME, &file.id).await?;
    }
    files::Entity::delete_many().filter(files::Column::EntryId.eq(id)).exec(db).await?;
    replies::Entity::delete_many().filter(replies::Column::EntryId.eq(id)).exec(db).await?;
    notes::Entity::delete_many().filter(notes::Column::EntryId.eq(id)).exec(db).await?;
    mailer.forget(db, id).await?;
    entries::Entity::delete_by_id(id).exec(db).await?;
    // Again after someone restores a backup.
    Ok(Erasure::new(PLUGIN_NAME, id, serde_json::json!({})).remember(db).await?)
}

/// A backup brings back inquiries that have gone since it was made.
pub(crate) async fn erase_again(
    context: JobContext,
    erased: Vec<Erasure>,
) -> anyhow::Result<()> {
    let Some(storage) = context.storage else { return Ok(()) };
    for Erasure { record_id: id, .. } in erased {
        if entries::Entity::find_by_id(&id).one(&context.db).await?.is_none() {
            continue;
        }
        let transaction = context.events.begin().await?;
        erase(transaction.connection(), context.mailer.clone(), &storage, &id)
            .await
            .map_err(|error| anyhow::anyhow!("{error:?}"))?;
        transaction.commit().await?;
    }
    Ok(())
}
