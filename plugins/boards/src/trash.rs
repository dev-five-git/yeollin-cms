//! Boards and posts on their way into the trash and back.

use std::{future::Future, pin::Pin};

use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    IntoActiveModel, Order, QueryFilter, QueryOrder,
};
use serde::{Deserialize, Serialize};
use yeollin_plugin::{
    yeollin_core::{
        content_trash_kind, count_parts, find_in_trash, items_in_trash, normalize_slug,
        own_part_in_trash, restore_content, restore_content_part, take_parts,
        ContentCollections, ContentLanguages, ContentSeenChanged, Images,
    },
    Blocked, ContentRepository, Discarded, EventTransaction, PluginResult, Purging, Restored,
    Restoring, Trash, TrashKind, WidgetText,
};

use crate::{
    attachments,
    audit::BoardRestored,
    board::{is_slug_free, last_position, suggest_slug, Board},
    edits::Edit,
    models::{boards, categories, post_edits, posts},
    names::{self, unreadable},
    post::{content, Post, PostFields},
};

const KIND: &str = "boards";

pub(crate) fn boards() -> TrashKind {
    TrashKind::new(KIND, WidgetText::new("Boards", "게시판"), restore)
        .with_restored_note(WidgetText::new(
            "Restored the board {name}, which is private. You can make it public in its settings.",
            "{name} 게시판을 비공개로 복원했습니다. 게시판 설정에서 공개로 바꿀 수 있습니다.",
        ))
        .with_several_note(WidgetText::new(
            "Boards came back private. You can make them public in their settings.",
            "게시판은 비공개로 돌아왔습니다. 게시판 설정에서 공개로 바꿀 수 있습니다.",
        ))
        .with_losses(losses)
        .with_slug_note(WidgetText::new(
            "Another board uses the slug {slug}. With a new one, this board comes back private.",
            "'{slug}' 주소 이름을 다른 게시판이 쓰고 있습니다. 새 주소 이름으로 복원하면 비공개로 돌아옵니다.",
        ))
}

/// The name of the kind is the one that content of this collection has, so that the
/// languages of the site also count the posts in the trash.
pub(crate) fn posts() -> TrashKind {
    TrashKind::new(posts_kind(), WidgetText::new("Posts", "게시판 글"), restore_post)
}

fn posts_kind() -> String {
    content_trash_kind(content().shape().name)
}

/// A board takes its posts with it, and leaves those that were deleted before it without
/// a place to go back to.
fn losses<'a>(
    db: &'a DatabaseConnection,
    Purging { items, all }: Purging<'a>,
) -> Pin<Box<dyn Future<Output = PluginResult<Option<WidgetText>>> + Send + 'a>> {
    Box::pin(async move {
        let kind = posts_kind();
        let inside = count_parts(db, &kind, items).await?;
        let mut alone = 0;
        for post in items_in_trash(db, &kind).await? {
            if !all.contains(&post.id) && items.contains(&read_own(&post)?.board_id) {
                alone += 1;
            }
        }
        let posts = |count: u64| if count == 1 { "post" } else { "posts" };
        let (mut en, mut ko) = (vec![], vec![]);
        if inside > 0 {
            en.push(format!(
                "{inside} {} and the attachments are deleted for good as well.",
                posts(inside)
            ));
            ko.push(format!("글 {inside}건과 첨부 파일도 함께 영구 삭제됩니다."));
        }
        if alone > 0 {
            en.push(format!(
                "{alone} {} of this board, in the trash apart from it, cannot come back either.",
                posts(alone)
            ));
            ko.push(format!(
                "휴지통에 따로 있는 이 게시판의 글 {alone}건도 복원할 수 없게 됩니다."
            ));
        }
        Ok((!en.is_empty()).then(|| WidgetText::new(en.join(" "), ko.join(" "))))
    })
}

/// A board in the trash, where its names do not follow the default language of the site.
#[derive(Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    board: Board,
    /// The default language when someone deleted it. Older versions did not keep it.
    #[serde(default)]
    default_locale: Option<String>,
}

pub(crate) fn discarded(
    board: &Board,
    name: &str,
    languages: &ContentLanguages,
) -> PluginResult<Discarded> {
    let kept = Kept {
        board: board.clone(),
        default_locale: Some(languages.default.clone()),
    };
    Ok(Discarded {
        id: board.board.id.clone(),
        kind: KIND.to_string(),
        name: name.to_string(),
        storage: None,
        size_bytes: 0,
        data: serde_json::to_value(kept).map_err(unreadable)?,
        parent: None,
    })
}

/// Delete every post of a board, as parts of it. Answers how many there were, and the
/// IDs of the files to remove after the transaction.
pub(crate) async fn discard_posts(
    transaction: &mut EventTransaction,
    repository: &ContentRepository<PostFields>,
    copies: &ContentRepository<PostFields>,
    trash: Trash,
    actor: &str,
    board: &Board,
) -> PluginResult<(usize, Vec<String>)> {
    let found = posts::Entity::find()
        .filter(posts::Column::BoardId.eq(&board.board.id))
        .order_by(posts::Column::Number, Order::Asc)
        .all(transaction.connection())
        .await?;
    let count = found.len();
    let mut removed = vec![];
    for own in found {
        let db = transaction.connection();
        let id = own.entry_id.clone();
        let files = attachments::of_post(db, &id).await?;
        removed.extend(attachments::discard(db, trash, actor, files).await?);
        if let Some(edit) = Edit::load(db, &id).await? {
            removed.extend(edit.discard(db, copies, trash, actor).await?);
        }
        let kept = serde_json::to_value(&own).map_err(unreadable)?;
        let parent = &board.board.id;
        let record = repository.delete_part_in(db, trash, actor, &id, kept, parent).await?;
        posts::Entity::delete_by_id(own.number).exec(db).await?;
        // The activity log only has the board. Webhooks tell of what visitors saw.
        if own.seen {
            let mut post = Post { own, board: board.clone(), files: vec![], edit: None };
            let content = post.tell(repository.snapshot(&record)?, false);
            transaction.emit(&ContentSeenChanged { content }).await?;
        }
    }
    Ok((count, removed))
}

/// Write the posts of a board back as they were, with their numbers and files. Nobody
/// sees them, because the board is private.
async fn restore_posts(db: &DatabaseTransaction, board: &str) -> PluginResult<usize> {
    let collections = collections();
    let parts = take_parts(db, board).await?;
    let count = parts.len();
    for part in parts {
        let mut own = read_own(&part)?;
        own.seen = false;
        restore_content_part(db, &collections, &part).await?;
        own.into_active_model().reset_all().insert(db).await?;
        restore_parts(db, &collections, &part.id).await?;
    }
    Ok(count)
}

/// Write back what came into the trash with a post: its files, and changes that visitors
/// had not seen yet.
async fn restore_parts(
    db: &DatabaseTransaction,
    collections: &ContentCollections,
    entry: &str,
) -> PluginResult<()> {
    for part in take_parts(db, entry).await? {
        if part.kind == attachments::KIND {
            attachments::restore(db, part).await?;
            continue;
        }
        restore_content_part(db, collections, &part).await?;
        let edit: post_edits::Model =
            serde_json::from_value(own_part_in_trash(&part)).map_err(unreadable)?;
        edit.into_active_model().reset_all().insert(db).await?;
        for file in take_parts(db, &part.id).await? {
            attachments::restore(db, file).await?;
        }
    }
    Ok(())
}

fn collections() -> ContentCollections {
    ContentCollections::new([content().shape()], Images::Served)
}

/// Written up to 30 days ago, so a new column of posts needs a default there.
fn read_own(item: &Discarded) -> PluginResult<posts::Model> {
    serde_json::from_value(own_part_in_trash(item)).map_err(unreadable)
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
        let Kept { mut board, default_locale } =
            serde_json::from_value(item.data).map_err(unreadable)?;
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
        let languages = ContentLanguages::load(db).await?;
        let before = default_locale.as_ref().unwrap_or(&languages.default);
        board.follow(before, &languages.default)?;
        board.board.position = last_position(db).await?;
        board.insert(db).await?;
        let posts = restore_posts(db, &board.board.id).await?;
        let name = names::shown(&names::read(&board.board.names)?, &languages).to_string();
        transaction
            .emit(&BoardRestored {
                actor,
                board_id: board.board.id,
                name,
                slug: board.board.slug,
                posts,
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
        let mut own = read_own(&item)?;
        let db = transaction.connection();
        if boards::Entity::find_by_id(&own.board_id).one(db).await?.is_none() {
            return Ok(Restored::Blocked(without_board(db, &own.board_id).await?));
        }
        if let Some(category) = &own.category_id {
            if categories::Entity::find_by_id(category).one(db).await?.is_none() {
                own.category_id = None;
            }
        }
        own.publish_at = None;
        own.seen = false;
        restore_content(transaction, &collections(), &actor, &item, None).await?;
        let db = transaction.connection();
        own.into_active_model().reset_all().insert(db).await?;
        restore_parts(db, &collections(), &item.id).await?;
        Ok(Restored::Done)
    })
}

/// Why a post cannot come back, whose board is gone.
async fn without_board(db: &DatabaseTransaction, board: &str) -> PluginResult<Blocked> {
    let Some(board) = find_in_trash(db, board).await? else {
        return Ok(Blocked {
            title: WidgetText::new("This post cannot be restored", "이 글은 복원할 수 없습니다"),
            note: WidgetText::new(
                "The board of this post has been deleted for good.",
                "이 글이 있던 게시판이 영구 삭제되었습니다.",
            ),
            first: None,
            open: None,
        });
    };
    Ok(Blocked {
        title: WidgetText::new("Restore the board first", "게시판을 먼저 복원하세요"),
        note: WidgetText::new(
            format!(
                "The board {} of this post is in the trash as well. Its posts come back with                  it, and it comes back private.",
                board.name
            ),
            format!(
                "이 글이 있던 '{}' 게시판도 휴지통에 있습니다. 게시판을 복원하면 글도 함께 돌아옵니다.                  게시판은 비공개로 돌아옵니다.",
                board.name
            ),
        ),
        first: Some((board.id, WidgetText::new("Restore the board", "게시판 복원"))),
        open: None,
    })
}
