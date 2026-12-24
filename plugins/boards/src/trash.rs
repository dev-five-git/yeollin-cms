//! Boards on their way into the trash and back.

use std::{future::Future, pin::Pin};

use yeollin_plugin::{
    yeollin_core::{normalize_slug, ContentLanguages},
    Discarded, EventTransaction, PluginResult, Restored, Restoring, TrashKind, WidgetText,
};

use crate::{
    audit::BoardRestored,
    board::{is_slug_free, last_position, suggest_slug, Board},
    names::{self, unreadable},
};

const KIND: &str = "boards";

pub(crate) fn kind() -> TrashKind {
    TrashKind::new(KIND, WidgetText::new("Boards", "게시판"), restore)
}

pub(crate) fn discarded(board: &Board, name: &str) -> PluginResult<Discarded> {
    Ok(Discarded {
        id: board.board.id.clone(),
        kind: KIND.to_string(),
        name: name.to_string(),
        storage: None,
        size_bytes: 0,
        data: serde_json::to_value(board).map_err(unreadable)?,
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
