//! Boards and posts on their way into the trash and back.

use std::{future::Future, pin::Pin};

use sea_orm::{ActiveModelTrait, EntityTrait, IntoActiveModel};
use yeollin_plugin::{
    yeollin_core::{
        content_trash_kind, normalize_slug, own_part_in_trash, restore_content,
        ContentCollections, ContentLanguages, Images,
    },
    Discarded, EventTransaction, PluginError, PluginResult, Restored, Restoring, TrashKind,
    WidgetText,
};

use crate::{
    attachments,
    audit::BoardRestored,
    board::{is_slug_free, last_position, suggest_slug, Board},
    models::{boards, categories, posts},
    names::{self, unreadable},
    post::content,
};

const KIND: &str = "boards";

pub(crate) fn boards() -> TrashKind {
    TrashKind::new(KIND, WidgetText::new("Boards", "게시판"), restore)
}

/// The name of the kind is the one that content of this collection has, so that the
/// languages of the site also count the posts in the trash.
pub(crate) fn posts() -> TrashKind {
    let name = content_trash_kind(content().shape().name);
    TrashKind::new(name, WidgetText::new("Posts", "게시판 글"), restore_post)
}

pub(crate) fn discarded(board: &Board, name: &str) -> PluginResult<Discarded> {
    Ok(Discarded {
        id: board.board.id.clone(),
        kind: KIND.to_string(),
        name: name.to_string(),
        storage: None,
        size_bytes: 0,
        data: serde_json::to_value(board).map_err(unreadable)?,
        parent: None,
    })
}

/// It comes back behind the other boards. Old slugs that lead to another one by now
/// stay with that one.
///
/// The public API does not have it until an administrator says so, because all of its
/// posts would be on the site again at once.
fn restore<'a>(
    transaction: &'a mut EventTransaction,
    Restoring { item, actor, slug }: Restoring,
) -> Pin<Box<dyn Future<Output = PluginResult<Restored>> + Send + 'a>> {
    Box::pin(async move {
        let db = transaction.connection();
        let mut board: Board = serde_json::from_value(item.data).map_err(unreadable)?;
        if let Some(slug) = slug {
            board.board.slug = normalize_slug(&slug)?;
        }
        if !is_slug_free(db, &board.board.slug).await? {
            return Ok(Restored::SlugTaken {
                suggestion: suggest_slug(db, &board.board.slug).await?,
                slug: board.board.slug,
            });
        }
        let mut old_slugs = vec![];
        for old in std::mem::take(&mut board.old_slugs) {
            if old.slug != board.board.slug && is_slug_free(db, &old.slug).await? {
                old_slugs.push(old);
            }
        }
        board.old_slugs = old_slugs;
        board.board.public = false;
        board.board.position = last_position(db).await?;
        board.insert(db).await?;
        let languages = ContentLanguages::load(db).await?;
        let name = names::shown(&names::read(&board.board.names)?, &languages).to_string();
        transaction
            .emit(&BoardRestored {
                actor,
                board_id: board.board.id,
                name,
                slug: board.board.slug,
            })
            .await?;
        Ok(Restored::Done)
    })
}

/// It comes back as a draft with the number that it had.
fn restore_post<'a>(
    transaction: &'a mut EventTransaction,
    Restoring { item, actor, .. }: Restoring,
) -> Pin<Box<dyn Future<Output = PluginResult<Restored>> + Send + 'a>> {
    Box::pin(async move {
        // Written up to 30 days ago, so a new column of posts needs a default there.
        let mut own: posts::Model =
            serde_json::from_value(own_part_in_trash(&item)).map_err(unreadable)?;
        let db = transaction.connection();
        if boards::Entity::find_by_id(&own.board_id).one(db).await?.is_none() {
            return Err(PluginError::conflict("The board of this post is deleted")
                .with_code("BOARD_DELETED"));
        }
        if let Some(category) = &own.category_id {
            if categories::Entity::find_by_id(category).one(db).await?.is_none() {
                own.category_id = None;
            }
        }
        own.publish_at = None;
        own.seen = false;
        let collections = ContentCollections::new([content().shape()], Images::Served);
        restore_content(transaction, &collections, &actor, &item, None).await?;
        let db = transaction.connection();
        own.into_active_model().reset_all().insert(db).await?;
        attachments::restore(db, &item.id).await?;
        Ok(Restored::Done)
    })
}
