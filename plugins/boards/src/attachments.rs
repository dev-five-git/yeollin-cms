//! Files that visitors download from a post.
//!
//! The storage has a file as soon as someone chooses it. It belongs to a post when that
//! is saved with it, and is gone after a day if nobody does so.

use std::{collections::HashMap, time::Duration};

use axum::{body::Body, http::Response};
use chrono::Utc;
use sea_orm::{
    prelude::DateTimeWithTimeZone, ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait,
    IntoActiveModel, Order, QueryFilter, QueryOrder, Set,
};
use serde::Serialize;
use vespera::Schema;
use yeollin_plugin::{
    download::download, Discarded, JobContext, PluginError,
    PluginResult, RuntimeStorage, Trash,
};

use crate::{
    models::{attachments, boards},
    names::unreadable,
    PLUGIN_NAME,
};

/// Of one post.
const MAX_FILES: usize = 10;
/// For how long an upload waits for its post to be saved.
const UNSAVED_HOURS: i64 = 24;
/// Between two looks for uploads that nobody has saved.
pub(crate) const PAUSE: Duration = Duration::from_secs(60 * 60);
/// What the trash calls them. Its list only has their posts.
pub(crate) const KIND: &str = "boards.attachments";

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub size_bytes: i64,
}

impl From<attachments::Model> for Attachment {
    fn from(file: attachments::Model) -> Self {
        Self {
            id: file.id,
            name: file.name,
            mime_type: file.mime_type,
            size_bytes: file.size_bytes,
        }
    }
}

/// Files by the entries of their posts, in the order in which people see them.
pub(crate) async fn of_posts(
    db: &impl ConnectionTrait,
    entries: Vec<String>,
) -> PluginResult<HashMap<String, Vec<attachments::Model>>> {
    let found = attachments::Entity::find()
        .filter(attachments::Column::EntryId.is_in(entries))
        .order_by(attachments::Column::Position, Order::Asc)
        .all(db)
        .await?;
    let mut posts: HashMap<String, Vec<attachments::Model>> = HashMap::new();
    for file in found {
        if let Some(entry) = file.entry_id.clone() {
            posts.entry(entry).or_default().push(file);
        }
    }
    Ok(posts)
}

pub(crate) async fn of_post(
    db: &impl ConnectionTrait,
    entry: &str,
) -> PluginResult<Vec<attachments::Model>> {
    Ok(of_posts(db, vec![entry.to_string()]).await?.remove(entry).unwrap_or_default())
}

pub(crate) async fn find(db: &impl ConnectionTrait, id: &str) -> PluginResult<attachments::Model> {
    attachments::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Attachment not found"))
}

/// Why nobody can add a file to a post of this board, if so.
pub(crate) fn check_board(board: &boards::Model) -> PluginResult<()> {
    if board.attachments_enabled {
        return Ok(());
    }
    Err(PluginError::bad_request("Posts of this board take no files")
        .with_code("ATTACHMENTS_DISABLED"))
}

/// Fails if a post would have too many files. One that already has more may keep them.
pub(crate) fn check_choice(wanted: &[String], before: usize) -> PluginResult<()> {
    if wanted.len() <= MAX_FILES.max(before) {
        return Ok(());
    }
    Err(PluginError::bad_request(format!("A post has at most {MAX_FILES} attachments"))
        .with_code("TOO_MANY_ATTACHMENTS"))
}

/// Give a post these files in this order. Answers what it has now, and the IDs of those
/// it has no longer. Pass them to [`remove_files`] after the transaction.
pub(crate) async fn assign(
    db: &impl ConnectionTrait,
    board: &boards::Model,
    entry: &str,
    before: Vec<attachments::Model>,
    wanted: &[String],
) -> PluginResult<(Vec<attachments::Model>, Vec<String>)> {
    check_choice(wanted, before.len())?;
    let mut left: HashMap<_, _> = before.into_iter().map(|file| (file.id.clone(), file)).collect();
    let mut files = vec![];
    for (position, id) in (0..).zip(wanted) {
        let file = match left.remove(id) {
            Some(file) => file,
            None => unsaved(db, board, id).await?,
        };
        let mut file = file.into_active_model();
        file.entry_id = Set(Some(entry.to_string()));
        file.position = Set(position);
        files.push(file.update(db).await?);
    }
    let removed: Vec<_> = left.into_keys().collect();
    delete(db, &removed).await?;
    Ok((files, removed))
}

/// An upload that no post has yet.
async fn unsaved(
    db: &impl ConnectionTrait,
    board: &boards::Model,
    id: &str,
) -> PluginResult<attachments::Model> {
    check_board(board)?;
    attachments::Entity::find_by_id(id)
        .filter(attachments::Column::EntryId.is_null())
        .filter(attachments::Column::BoardId.eq(&board.id))
        .one(db)
        .await?
        .ok_or_else(|| {
            PluginError::bad_request("An attachment has to be uploaded again")
                .with_code("UNKNOWN_ATTACHMENT")
        })
}

pub(crate) async fn delete(db: &impl ConnectionTrait, ids: &[String]) -> PluginResult<()> {
    attachments::Entity::delete_many()
        .filter(attachments::Column::Id.is_in(ids))
        .exec(db)
        .await?;
    Ok(())
}

/// Move the files of a post into the trash, as parts of it. Answers the IDs of those to
/// pass to [`remove_files`] after the transaction.
pub(crate) async fn discard(
    db: &impl ConnectionTrait,
    trash: Trash,
    actor: &str,
    files: Vec<attachments::Model>,
) -> PluginResult<Vec<String>> {
    let ids: Vec<_> = files.iter().map(|file| file.id.clone()).collect();
    for file in files {
        let item = Discarded {
            id: file.id.clone(),
            kind: KIND.to_string(),
            name: file.name.clone(),
            storage: Some(PLUGIN_NAME.to_string()),
            size_bytes: file.size_bytes,
            parent: file.entry_id.clone(),
            data: serde_json::to_value(file).map_err(unreadable)?,
        };
        trash.discard(db, actor, item).await?;
    }
    delete(db, &ids).await?;
    Ok(match trash {
        Trash::Kept => vec![],
        Trash::Skipped => ids,
    })
}

/// Write a file back that came into the trash with a post.
pub(crate) async fn restore(db: &impl ConnectionTrait, part: Discarded) -> PluginResult<()> {
    // Written up to 30 days ago, so a new column needs a default there.
    let file: attachments::Model = serde_json::from_value(part.data).map_err(unreadable)?;
    file.into_active_model().reset_all().insert(db).await?;
    Ok(())
}

/// Files that nothing refers to any more.
pub(crate) async fn remove_files(storage: &RuntimeStorage, ids: Vec<String>) {
    for id in ids {
        if let Err(error) = storage.remove_file(PLUGIN_NAME, &id).await {
            tracing::warn!(%error, %id, "Could not remove the file of an attachment");
        }
    }
}

pub(crate) async fn serve(
    storage: &RuntimeStorage,
    file: attachments::Model,
    caching: &'static str,
) -> PluginResult<Response<Body>> {
    let stored = storage.open_file(PLUGIN_NAME, &file.id).await?;
    download(stored, &file.name, &file.mime_type, file.size_bytes, caching)
}

/// Runs now and then. People choose files and leave without saving.
pub(crate) async fn forget_unsaved(context: JobContext) -> anyhow::Result<()> {
    let Some(storage) = &context.storage else { return Ok(()) };
    let earliest: DateTimeWithTimeZone =
        (Utc::now() - chrono::Duration::hours(UNSAVED_HOURS)).into();
    let unsaved = attachments::Entity::find()
        .filter(attachments::Column::EntryId.is_null())
        .filter(attachments::Column::CreatedAt.lt(earliest))
        .all(&context.db)
        .await?;
    for file in unsaved {
        // Someone may be saving it right now.
        let deleted = attachments::Entity::delete_many()
            .filter(attachments::Column::Id.eq(&file.id))
            .filter(attachments::Column::EntryId.is_null())
            .exec(&context.db)
            .await?;
        if deleted.rows_affected > 0 {
            remove_files(storage, vec![file.id]).await;
        }
    }
    Ok(())
}
