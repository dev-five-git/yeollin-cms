//! What people deleted, for as long as it can come back.
//!
//! Something that is deleted leaves the tables of its plugin and waits here. No
//! list, public API, or file address can show it by mistake then, and its slug is
//! free for others. Restoring it writes it back.

use std::time::Duration;

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, FromQueryResult, Order,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use serde::Serialize;
use serde_json::Value;

use crate::{contains, models::trash, Event, EventBus, EventError, RuntimeStorage};

/// For how long something can come back. Nobody can change it.
pub const TRASH_DAYS: i64 = 30;
/// How often the server looks for what has been there for longer.
const EXPIRY_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// What happens to something that people delete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trash {
    /// It can come back for a while.
    Kept,
    /// It is gone at once, because no installed plugin could bring it back.
    Skipped,
}

impl Trash {
    /// Keep the item, in the transaction that deletes it, or drop it.
    ///
    /// Whoever drops one with a file removes the file once the transaction is
    /// committed.
    pub async fn discard(
        self,
        db: &impl ConnectionTrait,
        actor: &str,
        item: Discarded,
    ) -> Result<(), DbErr> {
        match self {
            Self::Kept => item.store(db, actor).await,
            Self::Skipped => Ok(()),
        }
    }
}

/// Something that a plugin deletes.
#[derive(Clone, Debug)]
pub struct Discarded {
    pub id: String,
    /// Which kind of the plugins it is, such as `media`.
    pub kind: String,
    /// What people call it.
    pub name: String,
    /// Namespace in the runtime storage of the file with the same id, if it has
    /// one. The file stays until the item is deleted for good.
    pub storage: Option<String>,
    pub size_bytes: i64,
    /// Everything it takes to bring it back.
    pub data: Value,
    /// Another item that it came with, such as the post that a file belongs to. The
    /// list only has that one. Both come back together, and are gone for good together.
    pub parent: Option<String>,
}

impl From<trash::Model> for Discarded {
    fn from(item: trash::Model) -> Self {
        Self {
            id: item.id,
            kind: item.kind,
            name: item.name,
            storage: item.storage,
            size_bytes: item.size_bytes,
            data: item.data,
            parent: item.parent_id,
        }
    }
}

impl Discarded {
    /// Put it into the trash. Plugins call [`Trash::discard`] instead.
    pub async fn store(self, db: &impl ConnectionTrait, actor: &str) -> Result<(), DbErr> {
        trash::ActiveModel {
            id: Set(self.id),
            kind: Set(self.kind),
            name: Set(self.name),
            deleted_by: Set(actor.to_string()),
            deleted_at: Set(chrono::Utc::now().into()),
            storage: Set(self.storage),
            size_bytes: Set(self.size_bytes),
            data: Set(self.data),
            parent_id: Set(self.parent),
        }
        .insert(db)
        .await?;
        Ok(())
    }
}

/// What the list tells about an item.
#[derive(Clone, Debug, PartialEq, Eq, FromQueryResult)]
pub struct TrashItem {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub deleted_by: String,
    pub deleted_at: chrono::DateTime<chrono::FixedOffset>,
}

#[derive(Clone, Debug, Default)]
pub struct TrashFilter {
    pub kinds: Vec<String>,
    /// Part of the name.
    pub search: String,
    pub oldest_first: bool,
}

/// One page of the trash, and how many items there are on all of them.
pub async fn list_trash(
    db: &impl ConnectionTrait,
    filter: &TrashFilter,
    page: u64,
    page_size: u64,
) -> Result<(Vec<TrashItem>, u64), DbErr> {
    let mut found = trash::Entity::find()
        .select_only()
        .columns([
            trash::Column::Id,
            trash::Column::Kind,
            trash::Column::Name,
            trash::Column::DeletedBy,
            trash::Column::DeletedAt,
        ])
        .filter(trash::Column::ParentId.is_null())
        .filter(trash::Column::Kind.is_in(&filter.kinds));
    if !filter.search.is_empty() {
        found = found.filter(contains(trash::Column::Name, &filter.search));
    }
    let order = if filter.oldest_first { Order::Asc } else { Order::Desc };
    let pages = found
        .order_by(trash::Column::DeletedAt, order)
        .order_by(trash::Column::Id, Order::Asc)
        .into_model::<TrashItem>()
        .paginate(db, page_size);
    let total = pages.num_items().await?;
    Ok((pages.fetch_page(page.saturating_sub(1)).await?, total))
}

/// Size of the files of one kind, which take up space until they are gone for good.
pub async fn trash_size(db: &impl ConnectionTrait, kind: &str) -> Result<i64, DbErr> {
    Ok(trash::Entity::find()
        .select_only()
        .column_as(trash::Column::SizeBytes.sum(), "bytes")
        .filter(trash::Column::Kind.eq(kind))
        .into_tuple::<Option<i64>>()
        .one(db)
        .await?
        .flatten()
        .unwrap_or(0))
}

/// What the trash has under an ID, unless it is part of another item.
pub async fn find_in_trash(
    db: &impl ConnectionTrait,
    id: &str,
) -> Result<Option<TrashItem>, DbErr> {
    trash::Entity::find_by_id(id)
        .filter(trash::Column::ParentId.is_null())
        .into_model::<TrashItem>()
        .one(db)
        .await
}

/// How many items of one kind came with any of the others.
pub async fn count_parts(
    db: &impl ConnectionTrait,
    kind: &str,
    parents: &[String],
) -> Result<u64, DbErr> {
    trash::Entity::find()
        .filter(trash::Column::Kind.eq(kind))
        .filter(trash::Column::ParentId.is_in(parents))
        .count(db)
        .await
}

/// Everything of one kind that was deleted by itself.
pub async fn items_in_trash(
    db: &impl ConnectionTrait,
    kind: &str,
) -> Result<Vec<Discarded>, DbErr> {
    let found = trash::Entity::find()
        .filter(trash::Column::Kind.eq(kind))
        .filter(trash::Column::ParentId.is_null())
        .all(db)
        .await?;
    Ok(found.into_iter().map(Discarded::from).collect())
}

/// Take an item out of the trash to write it back in the same transaction. Nothing if it
/// is part of another one. Whoever restores it also takes what [`take_parts`] has.
pub async fn take_from_trash(
    db: &impl ConnectionTrait,
    id: &str,
) -> Result<Option<Discarded>, DbErr> {
    let whole = trash::Entity::find_by_id(id).filter(trash::Column::ParentId.is_null());
    let Some(item) = whole.one(db).await? else {
        return Ok(None);
    };
    trash::Entity::delete_by_id(id).exec(db).await?;
    Ok(Some(item.into()))
}

/// Take out what came with an item. Parts can have parts of their own.
pub async fn take_parts(
    db: &impl ConnectionTrait,
    parent: &str,
) -> Result<Vec<Discarded>, DbErr> {
    let parts = trash::Entity::find()
        .filter(trash::Column::ParentId.eq(parent))
        .order_by(trash::Column::Id, Order::Asc)
        .all(db)
        .await?;
    if !parts.is_empty() {
        trash::Entity::delete_many()
            .filter(trash::Column::ParentId.eq(parent))
            .exec(db)
            .await?;
    }
    Ok(parts.into_iter().map(Discarded::from).collect())
}

/// Something is gone for good.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashPurged {
    /// Nobody if its time was over.
    pub actor: Option<String>,
    pub id: String,
    pub kind: String,
    pub name: String,
}

impl Event for TrashPurged {
    const NAME: &'static str = "trash.purged";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        self.actor.clone()
    }

    fn subject(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

/// Delete items for good, with their parts and files. Answers how many there were.
pub async fn purge_trash(
    events: &EventBus,
    storage: Option<&RuntimeStorage>,
    actor: Option<&str>,
    ids: &[String],
) -> Result<usize, EventError> {
    let mut transaction = events.begin().await?;
    let mut files = vec![];
    let mut purged = 0;
    for id in ids {
        let Some(item) = take_from_trash(transaction.connection(), id).await? else {
            continue;
        };
        purged += 1;
        let mut parents = vec![item.id.clone()];
        while let Some(parent) = parents.pop() {
            for part in take_parts(transaction.connection(), &parent).await? {
                files.extend(part.storage.map(|namespace| (namespace, part.id.clone())));
                parents.push(part.id);
            }
        }
        transaction
            .emit(&TrashPurged {
                actor: actor.map(str::to_string),
                id: item.id.clone(),
                kind: item.kind,
                name: item.name,
            })
            .await?;
        files.extend(item.storage.map(|namespace| (namespace, item.id)));
    }
    transaction.commit().await?;

    for (namespace, id) in files {
        let Some(storage) = storage else { continue };
        match storage.remove_file(&namespace, &id).await {
            Ok(true) => {}
            Ok(false) => tracing::warn!(%namespace, %id, "A purged item had no file"),
            Err(error) => {
                tracing::warn!(%error, %namespace, %id, "Could not remove a purged file");
            }
        }
    }
    Ok(purged)
}

/// Delete for good what has been in the trash for longer than it stays there.
pub async fn purge_expired_trash(
    events: &EventBus,
    storage: Option<&RuntimeStorage>,
) -> Result<usize, EventError> {
    let cutoff = chrono::Utc::now() - chrono::Duration::days(TRASH_DAYS);
    let expired: Vec<String> = trash::Entity::find()
        .select_only()
        .column(trash::Column::Id)
        .filter(trash::Column::DeletedAt.lte(cutoff))
        .filter(trash::Column::ParentId.is_null())
        .into_tuple()
        .all(events.database())
        .await?;
    if expired.is_empty() {
        return Ok(0);
    }
    purge_trash(events, storage, None, &expired).await
}

/// Look for expired items now and then, for as long as the server runs.
pub fn start_trash_expiry(
    events: EventBus,
    storage: Option<RuntimeStorage>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(EXPIRY_INTERVAL);
        loop {
            interval.tick().await;
            match purge_expired_trash(&events, storage.as_ref()).await {
                Ok(0) => {}
                Ok(purged) => tracing::info!(purged, "Emptied expired items from the trash"),
                Err(error) => tracing::error!(%error, "Could not empty the trash"),
            }
        }
    })
}
