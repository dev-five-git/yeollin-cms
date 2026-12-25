//! Deleted items, mounted at `/api/trash`. Administrators only.

use std::collections::VecDeque;

use axum::{extract::Query, Extension, Json};
use chrono::TimeDelta;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        find_in_trash, list_trash, purge_trash, restore_content, suggest_slug, take_from_trash,
        ContentCollections, ContentError, TrashFilter, TrashItem, TRASH_DAYS,
    },
    Authorize, CurrentUser, EventBus, EventTransaction, PluginError, PluginResult, Purging,
    Restored, Restoring, RuntimeStorage, TrashKinds, WidgetText,
};

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;
/// The most that one request restores or purges, which is a page of the list.
const MAX_ITEMS: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Schema)]
#[serde(rename_all = "lowercase")]
pub enum TrashOrder {
    /// What was deleted first.
    Asc,
    #[default]
    Desc,
}

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListTrashQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    /// Part of the name.
    pub search: Option<String>,
    /// Name of one of the `kinds`.
    pub kind: Option<String>,
    pub order: Option<TrashOrder>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct TrashItemResponse {
    pub id: String,
    pub kind: String,
    /// Empty for a draft without a title.
    pub name: String,
    pub deleted_by: String,
    pub deleted_at: String,
    /// When it is deleted for good.
    pub expires_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct TrashKindResponse {
    pub name: String,
    pub title: WidgetText,
    /// What to tell when one is back, with `{name}` for its name. Nothing if there is
    /// nothing special about it.
    pub restored_note: Option<WidgetText>,
    /// What to add when some are back together with other items.
    pub several_note: Option<WidgetText>,
    /// What to tell when something else has its slug, with `{slug}` for it.
    pub slug_note: Option<WidgetText>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListTrashResponse {
    pub items: Vec<TrashItemResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    /// Everything that the installed plugins delete into the trash.
    pub kinds: Vec<TrashKindResponse>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct RestoreRequest {
    pub ids: Vec<String>,
    /// Another slug, for a single entry whose own one is taken.
    #[serde(default)]
    pub slug: Option<String>,
}

/// An entry whose slug leads somewhere else by now.
#[derive(Debug, Serialize, Schema)]
pub struct TakenSlug {
    pub id: String,
    pub name: String,
    pub slug: String,
    /// One that is free, such as `about-2`.
    pub suggestion: String,
}

/// An item that has nowhere to go back to.
#[derive(Debug, Serialize, Schema)]
pub struct BlockedItem {
    pub id: String,
    pub name: String,
    /// What to do, in a few words.
    pub title: WidgetText,
    pub note: WidgetText,
    /// Another item of the trash that has to come back before. Nothing if this one can
    /// never come back.
    pub first: Option<FirstItem>,
    /// What is in the way, if someone can do something about it.
    pub open: Option<InTheWay>,
}

#[derive(Debug, Serialize, Schema)]
pub struct InTheWay {
    /// Address in the admin.
    pub href: String,
    /// What to call going there.
    pub label: WidgetText,
}

#[derive(Debug, Serialize, Schema)]
pub struct FirstItem {
    pub id: String,
    pub kind: String,
    pub name: String,
    /// What to call restoring it.
    pub label: WidgetText,
}

/// Items that are in none of the lists are not in the trash anymore.
#[derive(Debug, Default, Serialize, Schema)]
pub struct RestoreResponse {
    pub restored: Vec<String>,
    /// Still in the trash.
    pub taken: Vec<TakenSlug>,
    /// Still in the trash as well.
    pub blocked: Vec<BlockedItem>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct PurgeRequest {
    pub ids: Vec<String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PurgeResponse {
    /// How many were still there.
    pub purged: usize,
}

#[derive(Debug, Serialize, Schema)]
pub struct LossesResponse {
    pub notes: Vec<WidgetText>,
}

/// List what was deleted, newest first unless `order` says otherwise.
#[vespera::route(get, tags = ["trash"])]
pub async fn list_deleted(
    Extension(events): Extension<EventBus>,
    Extension(kinds): Extension<TrashKinds>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListTrashQuery>,
) -> Result<Json<ListTrashResponse>, PluginError> {
    current.require_role("admin")?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let wanted = query.kind.filter(|kind| !kind.is_empty());
    let filter = TrashFilter {
        kinds: kinds
            .iter()
            .map(|kind| kind.name().to_string())
            .filter(|name| wanted.as_ref().is_none_or(|wanted| wanted == name))
            .collect(),
        search: query.search.unwrap_or_default().trim().to_string(),
        oldest_first: query.order.unwrap_or_default() == TrashOrder::Asc,
    };
    let (items, total) = list_trash(events.database(), &filter, page, page_size).await?;

    Ok(Json(ListTrashResponse {
        items: items
            .into_iter()
            .map(|item| TrashItemResponse {
                expires_at: (item.deleted_at + TimeDelta::days(TRASH_DAYS)).to_rfc3339(),
                id: item.id,
                kind: item.kind,
                name: item.name,
                deleted_by: item.deleted_by,
                deleted_at: item.deleted_at.to_rfc3339(),
            })
            .collect(),
        total,
        page,
        page_size,
        kinds: kinds
            .iter()
            .map(|kind| TrashKindResponse {
                name: kind.name().to_string(),
                title: kind.title().clone(),
                restored_note: kind.restored_note().cloned(),
                several_note: kind.several_note().cloned(),
                slug_note: kind.slug_note().cloned(),
            })
            .collect(),
    }))
}

/// Bring items back. Content comes back as a draft.
///
/// Entries whose slug is taken stay in the trash and are listed with a free one,
/// to send again as `slug`.
#[vespera::route(post, path = "/restore", tags = ["trash"])]
pub async fn restore_deleted(
    Extension(events): Extension<EventBus>,
    Extension(kinds): Extension<TrashKinds>,
    Extension(collections): Extension<ContentCollections>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<RestoreRequest>,
) -> Result<Json<RestoreResponse>, PluginError> {
    current.require_role("admin")?;
    check(&request.ids)?;
    if request.slug.is_some() && request.ids.len() != 1 {
        return Err(PluginError::bad_request("A slug is for one entry"));
    }

    let mut response = RestoreResponse::default();
    let mut ids = VecDeque::from(request.ids);
    let mut again = ids.len();
    while let Some(id) = ids.pop_front() {
        let mut transaction = events.begin().await?;
        let Some(item) = take_from_trash(transaction.connection(), &id).await? else {
            continue;
        };
        let kind = kinds.get(&item.kind).ok_or_else(|| {
            PluginError::conflict(format!("No plugin restores `{}`", item.kind))
        })?;
        let name = item.name.clone();
        let wanted = Restoring {
            item,
            actor: current.sub.clone(),
            slug: request.slug.clone(),
        };
        let restored = match kind.restore() {
            Some(restore) => restore(&mut transaction, wanted).await?,
            None => restore_entry(&mut transaction, &collections, wanted).await?,
        };
        match restored {
            Restored::Done => {
                transaction.commit().await?;
                response.restored.push(id);
            }
            Restored::SlugTaken { slug, suggestion } => {
                transaction.rollback().await?;
                response.taken.push(TakenSlug {
                    id,
                    name,
                    slug,
                    suggestion,
                });
            }
            Restored::Blocked(blocked) => {
                transaction.rollback().await?;
                // What it waits for may come later in this request.
                let first = blocked.first.as_ref().map(|(first, _)| first);
                if again > 0 && first.is_some_and(|first| ids.contains(first)) {
                    again -= 1;
                    ids.push_back(id);
                    continue;
                }
                let first = match blocked.first {
                    Some((first, label)) => {
                        let found = find_in_trash(events.database(), &first).await?;
                        found.map(|TrashItem { id, kind, name, .. }| FirstItem {
                            id,
                            kind,
                            name,
                            label,
                        })
                    }
                    None => None,
                };
                response.blocked.push(BlockedItem {
                    id,
                    name,
                    title: blocked.title,
                    note: blocked.note,
                    first,
                    open: blocked.open.map(|(href, label)| InTheWay { href, label }),
                });
            }
        }
    }
    Ok(Json(response))
}

/// Entries of content collections, which no plugin has to write back.
async fn restore_entry(
    transaction: &mut EventTransaction,
    collections: &ContentCollections,
    Restoring { item, actor, slug }: Restoring,
) -> PluginResult<Restored> {
    match restore_content(transaction, collections, &actor, &item, slug.as_deref()).await {
        Ok(()) => Ok(Restored::Done),
        Err(ContentError::DuplicateSlug(slug) | ContentError::OldSlug { slug, .. }) => {
            Ok(Restored::SlugTaken {
                suggestion: suggest_slug(transaction, &item).await?,
                slug,
            })
        }
        Err(error) => Err(error.into()),
    }
}

/// Tell what else would be gone if items were deleted for good.
#[vespera::route(post, path = "/losses", tags = ["trash"])]
pub async fn tell_losses(
    Extension(events): Extension<EventBus>,
    Extension(kinds): Extension<TrashKinds>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<PurgeRequest>,
) -> Result<Json<LossesResponse>, PluginError> {
    current.require_role("admin")?;
    check(&request.ids)?;
    let db = events.database();
    let mut found = vec![];
    for id in &request.ids {
        found.extend(find_in_trash(db, id).await?);
    }
    let mut notes = vec![];
    for kind in kinds.iter() {
        let Some(losses) = kind.losses() else { continue };
        let of_kind = found.iter().filter(|item| item.kind == kind.name());
        let items: Vec<_> = of_kind.map(|item| item.id.clone()).collect();
        if !items.is_empty() {
            let purging = Purging { items: &items, all: &request.ids };
            notes.extend(losses(db, purging).await?);
        }
    }
    Ok(Json(LossesResponse { notes }))
}

/// Delete items and their files for good.
#[vespera::route(post, path = "/purge", tags = ["trash"])]
pub async fn purge_deleted(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<PurgeRequest>,
) -> Result<Json<PurgeResponse>, PluginError> {
    current.require_role("admin")?;
    check(&request.ids)?;
    let purged = purge_trash(&events, Some(&storage), Some(&current.sub), &request.ids).await?;
    Ok(Json(PurgeResponse { purged }))
}

fn check(ids: &[String]) -> Result<(), PluginError> {
    if ids.is_empty() || ids.len() > MAX_ITEMS {
        return Err(PluginError::bad_request(format!(
            "Name 1 to {MAX_ITEMS} items"
        )));
    }
    Ok(())
}
