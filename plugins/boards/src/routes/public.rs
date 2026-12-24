//! What the site of a customer reads, mounted at `/api/boards/public`. Nobody signs in
//! for it, so nothing here may tell that a private board, a draft, or a planned post
//! exists.

use std::collections::HashMap;

use axum::{body::Body, extract::Query, http::Response, Extension, Json};
use sea_orm::{
    sea_query::{ExprTrait, SimpleExpr},
    ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        content_index::{entry_says, update, words_of},
        entry_in, entry_published_by, entry_translated_into, ContentCollections,
        ContentLanguages, ContentQuery, ContentSort, Images, MissingTranslation,
        PublishedContent, SortOrder,
    },
    ContentRecord, ContentStatus, PluginError, PluginResult, RuntimeStorage,
    DEFAULT_CONTENT_PAGE_SIZE,
};

use crate::{
    attachments::{find, of_post, serve},
    board::Board,
    models::{attachments, categories, posts},
    names,
    post::{entry_ids, repository, PostFields},
    visibility::{neighbors, Neighbor, PostClock, PostStatus},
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
    /// Words of 2 to 200 letters in all. Finds posts that have every one of them in the
    /// title or the text that this answers with, also as a part of a longer word.
    pub search: Option<String>,
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPostsResponse {
    /// Pinned posts first, then the newest. Without pinned ones first if there is a search.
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
    /// The same in every language.
    pub attachments: Vec<PublicAttachment>,
    /// The post of the board that was published right before this one, whether or not one
    /// of them is pinned.
    pub previous: Option<PublicNeighbor>,
    /// The one that was published right after it.
    pub next: Option<PublicNeighbor>,
    pub published_at: Option<String>,
    pub updated_at: String,
    /// Language of the title and the fields.
    pub locale: String,
    /// False when the default language stands in for the one asked for.
    pub translated: bool,
}

#[derive(Debug, Serialize, Schema)]
pub struct PublicNeighbor {
    pub number: i32,
    pub title: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicAttachment {
    pub name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    /// Where visitors download it, for as long as they can see the post.
    pub url: String,
}

impl From<attachments::Model> for PublicAttachment {
    fn from(file: attachments::Model) -> Self {
        Self {
            url: format!("/api/boards/public/file?id={}", file.id),
            name: file.name,
            mime_type: file.mime_type,
            size_bytes: file.size_bytes,
        }
    }
}

#[derive(Debug, Deserialize, Schema)]
pub struct PublicFileQuery {
    pub id: String,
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
    Extension(collections): Extension<ContentCollections>,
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
    only.extend(needed_language(&languages, locale).map(entry_translated_into));
    let search = query.search.as_deref().map(str::trim).filter(|search| !search.is_empty());
    if let Some(search) = search {
        let words = words_of(search)?;
        update(&db, &collections, &languages.default).await?;
        only.push(shown_text_says(&words, &languages, locale));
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
            first: (board.board.pinning_enabled && search.is_none())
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
    let own = posts::Entity::find_by_id(query.number).one(&db).await?;
    let own = own.ok_or_else(missing)?;
    let seen = seen_post(&db, images, &own).await?;
    let (board, record) = seen.ok_or_else(missing)?;
    let files = of_post(&db, &own.entry_id).await?;
    let locale = query.locale.as_deref();
    let clock = Clock::read(&db).await?;
    let beside = neighbors(&db, &clock, &own, needed_language(&languages, locale)).await?;
    let repository = repository(db, images);
    let mut titles = [None, None];
    for (title, neighbor) in titles.iter_mut().zip(beside) {
        let Some(Neighbor { entry, number }) = neighbor else { continue };
        let record = repository.get(&entry).await?;
        let shown = repository.shown_in(vec![record], locale).await?.pop();
        *title = shown.map(|shown| PublicNeighbor {
            number,
            title: shown.record.title,
        });
    }
    let [previous, next] = titles;
    let content = repository.shown_in(vec![record], locale).await?.pop().ok_or_else(missing)?;
    Ok(Json(PublicPost {
        number: own.number,
        category: category_of(&board, &own, &languages, locale)?,
        pinned: own.pinned && board.board.pinning_enabled,
        board: board.board.slug,
        attachments: files.into_iter().map(PublicAttachment::from).collect(),
        previous,
        next,
        title: content.record.title,
        fields: content.record.fields,
        published_at: content.record.published_at,
        updated_at: content.record.updated_at,
        locale: content.locale,
        translated: content.translated,
    }))
}

/// Download a file of a post. Works for as long as visitors can see the post, also if its
/// board takes no more files.
#[vespera::route(get, path = "/file", tags = ["boards"])]
pub async fn public_file(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(storage): Extension<RuntimeStorage>,
    Query(query): Query<PublicFileQuery>,
) -> Result<Response<Body>, PluginError> {
    let missing = || PluginError::not_found("Attachment not found");
    let file = find(&db, &query.id).await?;
    let entry = file.entry_id.as_deref().ok_or_else(missing)?;
    let own = posts::Entity::find().filter(posts::Column::EntryId.eq(entry)).one(&db).await?;
    if seen_post(&db, images, &own.ok_or_else(missing)?).await?.is_none() {
        return Err(missing());
    }
    // Browsers ask every time, because the post may be gone by then.
    serve(&storage, file, "no-cache").await
}

/// The language into which a post has to be translated, or visitors would get an empty one.
/// No post has the empty one, which stands for a language that is not public.
fn needed_language<'a>(languages: &ContentLanguages, locale: Option<&'a str>) -> Option<&'a str> {
    let empty = languages.missing_translation == MissingTranslation::Empty;
    let other = locale.filter(|locale| empty && *locale != languages.default)?;
    Some(if is_public(languages, other) { other } else { "" })
}

fn is_public(languages: &ContentLanguages, locale: &str) -> bool {
    languages.other(locale).is_some_and(|language| language.public)
}

/// Posts with the words in what visitors get in the language, which is the default one
/// where a translation is missing.
fn shown_text_says(
    words: &[String],
    languages: &ContentLanguages,
    locale: Option<&str>,
) -> SimpleExpr {
    let in_default = entry_says(words, &languages.default);
    let Some(locale) = locale.filter(|locale| is_public(languages, locale)) else {
        return in_default;
    };
    let translated = || entry_translated_into(locale);
    Condition::any()
        .add(Condition::all().add(translated()).add(entry_says(words, locale)))
        .add(Condition::all().add(translated().not()).add(in_default))
        .into()
}

/// The post with its board, if visitors can see it now.
async fn seen_post(
    db: &DatabaseConnection,
    images: Images,
    own: &posts::Model,
) -> PluginResult<Option<(Board, ContentRecord<PostFields>)>> {
    let clock = Clock::read(db).await?;
    let board = Board::find(db, &own.board_id).await?;
    if !board.board.public {
        return Ok(None);
    }
    let record = repository(db.clone(), images).get(&own.entry_id).await?;
    let seen = clock.status_of(own, &record) == PostStatus::Published;
    Ok(seen.then_some((board, record)))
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
