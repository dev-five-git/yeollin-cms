//! What the site of a customer reads, mounted at `/api/boards/public`. Nobody signs in
//! for it, so nothing here may tell that a private board, a draft, or a planned post
//! exists.

use std::collections::HashMap;

use axum::{extract::Query, Extension, Json};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        entry_in, entry_published_by, entry_translated_into, ContentLanguages, ContentQuery,
        ContentSort, Images, MissingTranslation, PublishedContent, SortOrder,
    },
    ContentRecord, ContentStatus, PluginError, PluginResult, DEFAULT_CONTENT_PAGE_SIZE,
};

use crate::{
    board::Board,
    models::{categories, posts},
    names,
    post::{entry_ids, repository, PostFields},
    visibility::{Clock, PostStatus},
};

#[derive(Debug, Deserialize, Schema)]
pub struct PublicBoardsQuery {
    /// Language code. The default language when left out.
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PublicBoardsResponse {
    /// In the order of the menu that administrators see.
    pub boards: Vec<PublicBoard>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PublicBoard {
    pub slug: String,
    /// In the default language if it has no name in the one asked for.
    pub name: String,
    /// Empty if the board does not use them.
    pub categories: Vec<PublicCategory>,
}

#[derive(Clone, Debug, Serialize, Schema)]
pub struct PublicCategory {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPostsQuery {
    /// Slug of the board.
    pub board: String,
    /// ID of a category.
    pub category: Option<String>,
    pub locale: Option<String>,
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPostsResponse {
    /// Pinned posts first, then the newest.
    pub posts: Vec<PublicPostSummary>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPostSummary {
    /// Stays the same for as long as the post exists.
    pub number: i32,
    pub title: String,
    pub category: Option<PublicCategory>,
    pub pinned: bool,
    pub hero_image: Option<String>,
    pub hero_alt: String,
    pub published_at: Option<String>,
    pub updated_at: String,
    /// Language of the title.
    pub locale: String,
    /// False when the default language stands in for the one asked for.
    pub translated: bool,
}

#[derive(Debug, Deserialize, Schema)]
pub struct PublicPostQuery {
    pub number: i32,
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPost {
    pub number: i32,
    /// Slug of its board.
    pub board: String,
    /// Empty if there is no translation and the site leaves such posts empty.
    pub title: String,
    pub fields: PostFields,
    pub category: Option<PublicCategory>,
    pub pinned: bool,
    pub published_at: Option<String>,
    pub updated_at: String,
    /// Language of the title and the fields.
    pub locale: String,
    /// False when the default language stands in for the one asked for.
    pub translated: bool,
}

/// List the public boards.
#[vespera::route(get, tags = ["boards"])]
pub async fn public_boards(
    Extension(db): Extension<DatabaseConnection>,
    Query(query): Query<PublicBoardsQuery>,
) -> Result<Json<PublicBoardsResponse>, PluginError> {
    let languages = ContentLanguages::load(&db).await?;
    let locale = query.locale.as_deref();
    let boards = Board::all(&db).await?.into_iter().filter(|board| board.board.public);
    Ok(Json(PublicBoardsResponse {
        boards: boards
            .map(|board| {
                Ok(PublicBoard {
                    name: called(&board.board.names, &languages, locale)?,
                    categories: match board.board.categories_enabled {
                        true => categories_of(&board.categories, &languages, locale)?,
                        false => vec![],
                    },
                    slug: board.board.slug,
                })
            })
            .collect::<PluginResult<_>>()?,
    }))
}

/// List the posts of a board that visitors can see.
///
/// Answers with `MOVED` and the slug that the board has now if it had this one before.
/// Posts without a translation are left out if the site leaves them empty.
#[vespera::route(get, path = "/posts", tags = ["boards"])]
pub async fn public_posts(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Query(query): Query<PublicPostsQuery>,
) -> Result<Json<PublicPostsResponse>, PluginError> {
    let languages = ContentLanguages::load(&db).await?;
    let clock = Clock::read(&db).await?;
    let board = public_board(&db, &query.board).await?;
    let locale = query.locale.as_deref();

    let mut own = vec![Condition::any()
        .add(posts::Column::EndsOn.is_null())
        .add(posts::Column::EndsOn.gte(clock.today()))
        .into()];
    if let Some(category) = &query.category {
        // Without categories nobody can know the ID of one.
        let known = board.board.categories_enabled;
        own.push(posts::Column::CategoryId.eq(if known { category.as_str() } else { "" }));
    }
    let mut only = vec![entry_published_by(clock.now, true)];
    only.push(entry_in(entry_ids(&board.board.id, own)));
    let other = locale.filter(|locale| *locale != languages.default);
    if let (Some(locale), MissingTranslation::Empty) = (other, languages.missing_translation) {
        let public = languages.other(locale).is_some_and(|language| language.public);
        only.push(entry_translated_into(if public { locale } else { "" }));
    }
    let pinned = vec![posts::Column::Pinned.eq(true)];
    let repository = repository(db.clone(), images);
    let found = repository
        .list(ContentQuery {
            page: query.page.unwrap_or(1),
            page_size: query.page_size.unwrap_or(DEFAULT_CONTENT_PAGE_SIZE),
            status: Some(ContentStatus::Published),
            sort: ContentSort::PublishedAt,
            order: SortOrder::Desc,
            only,
            first: board
                .board
                .pinning_enabled
                .then(|| entry_in(entry_ids(&board.board.id, pinned))),
            ..ContentQuery::default()
        })
        .await?;

    let ids: Vec<_> = found.entries.iter().map(|entry| entry.id.clone()).collect();
    let mut own: HashMap<_, _> = posts::Entity::find()
        .filter(posts::Column::EntryId.is_in(ids))
        .all(&db)
        .await?
        .into_iter()
        .map(|own| (own.entry_id.clone(), own))
        .collect();
    let mut summaries = vec![];
    for content in repository.shown_in(found.entries, locale).await? {
        let PublishedContent { record, locale: shown, translated } = content;
        // Nothing if someone has just deleted it.
        let Some(own) = own.remove(&record.id) else { continue };
        summaries.push(PublicPostSummary {
            number: own.number,
            category: category_of(&board, &own, &languages, locale)?,
            pinned: own.pinned && board.board.pinning_enabled,
            title: record.title,
            hero_image: record.fields.hero_image,
            hero_alt: record.fields.hero_alt,
            published_at: record.published_at,
            updated_at: record.updated_at,
            locale: shown,
            translated,
        });
    }
    Ok(Json(PublicPostsResponse {
        posts: summaries,
        total: found.total,
        page: found.page,
        page_size: found.page_size,
    }))
}

/// Read a post by its number. Every post that visitors cannot see answers like one that
/// does not exist.
#[vespera::route(get, path = "/post", tags = ["boards"])]
pub async fn public_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Query(query): Query<PublicPostQuery>,
) -> Result<Json<PublicPost>, PluginError> {
    let missing = || PluginError::not_found("Post not found");
    let languages = ContentLanguages::load(&db).await?;
    let clock = Clock::read(&db).await?;
    let own = posts::Entity::find_by_id(query.number).one(&db).await?.ok_or_else(missing)?;
    let board = Board::find(&db, &own.board_id).await.map_err(|_| missing())?;
    let repository = repository(db, images);
    let record: ContentRecord<PostFields> =
        repository.get(&own.entry_id).await.map_err(|_| missing())?;
    if !board.board.public || clock.status_of(&own, &record) != PostStatus::Published {
        return Err(missing());
    }
    let locale = query.locale.as_deref();
    let content = repository.shown_in(vec![record], locale).await?.pop().ok_or_else(missing)?;
    Ok(Json(PublicPost {
        number: own.number,
        category: category_of(&board, &own, &languages, locale)?,
        pinned: own.pinned && board.board.pinning_enabled,
        board: board.board.slug,
        title: content.record.title,
        fields: content.record.fields,
        published_at: content.record.published_at,
        updated_at: content.record.updated_at,
        locale: content.locale,
        translated: content.translated,
    }))
}

/// A board that visitors can see, by its slug.
async fn public_board(db: &impl ConnectionTrait, slug: &str) -> PluginResult<Board> {
    let boards = Board::all(db).await?;
    let mut boards = boards.into_iter().filter(|board| board.board.public);
    let found = boards.find(|board| {
        board.board.slug == slug || board.old_slugs.iter().any(|old| old.slug == slug)
    });
    match found {
        Some(board) if board.board.slug == slug => Ok(board),
        Some(board) => Err(PluginError::moved(board.board.slug)),
        None => Err(PluginError::not_found("Board not found")),
    }
}

fn category_of(
    board: &Board,
    own: &posts::Model,
    languages: &ContentLanguages,
    locale: Option<&str>,
) -> PluginResult<Option<PublicCategory>> {
    let chosen = own.category_id.as_ref().filter(|_| board.board.categories_enabled);
    let found = board.categories.iter().find(|category| Some(&category.id) == chosen);
    Ok(categories_of(found, languages, locale)?.pop())
}

fn categories_of<'a>(
    categories: impl IntoIterator<Item = &'a categories::Model>,
    languages: &ContentLanguages,
    locale: Option<&str>,
) -> PluginResult<Vec<PublicCategory>> {
    categories
        .into_iter()
        .map(|category| {
            Ok(PublicCategory {
                id: category.id.clone(),
                name: called(&category.names, languages, locale)?,
            })
        })
        .collect()
}

fn called(
    stored: &serde_json::Value,
    languages: &ContentLanguages,
    locale: Option<&str>,
) -> PluginResult<String> {
    let names = names::read(stored)?;
    let own = locale.and_then(|locale| names.get(locale));
    Ok(own.map_or_else(|| names::shown(&names, languages), String::as_str).to_string())
}
