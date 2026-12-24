//! Posts, mounted at `/api/boards/posts`. Everyone who works in the admin writes them.
//!
//! What they answer looks like the API of a content collection, so that both share an
//! editor.

use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, NotSet,
    QueryFilter, Set,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        entry_in, entry_title_contains, entry_was_published, ContentCreated, ContentDeleted,
        ContentEdit, ContentPublished, ContentQuery, ContentSort, ContentTranslation,
        ContentUnpublished, ContentUpdated, Images, LanguageState, LanguageStatus, SortOrder,
        TranslationInput,
    },
    Authorize, ContentBase, ContentError, ContentPatch, ContentRecord, ContentStatus, CurrentUser,
    EditConflict, EventBus, FieldsToSave, NewContent, PluginError, PluginResult, Trash,
    DEFAULT_CONTENT_PAGE_SIZE,
};

use crate::{
    board::{random_id, Board},
    models::posts,
    names::unreadable,
    post::{entry_ids, find, options_edit, repository, Post, PostFields},
};

/// What a list calls posts without a category.
const NO_CATEGORY: &str = "none";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum PostStatus {
    Draft,
    Published,
    /// It was published before.
    Unpublished,
}

impl PostStatus {
    fn of(record: &ContentRecord<PostFields>) -> Self {
        match (record.status, &record.first_published_at) {
            (ContentStatus::Published, _) => Self::Published,
            (ContentStatus::Draft, Some(_)) => Self::Unpublished,
            (ContentStatus::Draft, None) => Self::Draft,
        }
    }
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PostResponse {
    pub id: String,
    /// How the public API finds it. No other post gets it, not even after this one is
    /// deleted.
    pub number: i32,
    pub board_id: String,
    /// Nothing if it has none. Stays while the board does not use categories.
    pub category_id: Option<String>,
    /// Stays while the board does not pin posts.
    pub pinned: bool,
    pub title: String,
    pub status: PostStatus,
    pub author: String,
    pub fields: PostFields,
    pub created_at: String,
    pub updated_at: String,
    pub updated_by: String,
    pub published_at: Option<String>,
    /// Stays when the post is taken down.
    pub first_published_at: Option<String>,
    /// The default language first, then the others of the site.
    pub languages: Vec<LanguageStatus>,
    /// Last edit of the title and the fields in the default language.
    pub content_edit: ContentEdit,
    /// Last edit of the image.
    pub media_edit: ContentEdit,
    /// Last edit of the category or the pin.
    pub options_edit: ContentEdit,
    /// State of the texts and the image that translations are made from.
    pub source_revision: i32,
}

impl PostResponse {
    fn new(own: posts::Model, record: ContentRecord<PostFields>) -> Self {
        Self {
            number: own.number,
            options_edit: options_edit(&own),
            board_id: own.board_id,
            category_id: own.category_id,
            pinned: own.pinned,
            status: PostStatus::of(&record),
            id: record.id,
            title: record.title,
            author: record.author,
            fields: record.fields,
            created_at: record.created_at,
            updated_at: record.updated_at,
            updated_by: record.updated_by,
            published_at: record.published_at,
            first_published_at: record.first_published_at,
            languages: record.languages,
            content_edit: record.content_edit,
            media_edit: record.media_edit,
            source_revision: record.source_revision,
        }
    }
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListPostsQuery {
    /// ID of the board.
    pub board: String,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    /// Part of the title.
    pub search: Option<String>,
    /// ID of a category, or `none` for posts without one.
    pub category: Option<String>,
    pub status: Option<PostStatus>,
    /// Code of a language in which posts are not complete, or outdated.
    pub incomplete: Option<String>,
    /// `publishedAt` when left out.
    pub sort: Option<ContentSort>,
    /// `desc` when left out.
    pub order: Option<SortOrder>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListPostsResponse {
    pub entries: Vec<PostResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePostRequest {
    /// ID of the board.
    pub board_id: String,
    pub title: String,
    pub fields: PostFields,
    pub category_id: Option<String>,
    #[serde(default)]
    pub pinned: bool,
}

/// Revisions that were on screen. A part left out is not checked.
#[derive(Clone, Copy, Debug, Default, Deserialize, Schema)]
#[serde(default)]
pub struct PostBase {
    pub content: Option<i32>,
    pub media: Option<i32>,
    pub options: Option<i32>,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePostRequest {
    pub title: Option<String>,
    pub fields: Option<PostFields>,
    /// Which of the sent fields to store. All of them when left out.
    pub fields_to_save: Option<FieldsToSave>,
    /// Empty for no category.
    pub category_id: Option<String>,
    pub pinned: Option<bool>,
    /// Saving fails with `EDIT_CONFLICT` if a part that it changes has a newer revision.
    pub base: Option<PostBase>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeletePostResponse {
    pub deleted_id: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PostTranslationResponse {
    pub locale: String,
    pub state: LanguageState,
    pub title: String,
    pub fields: PostFields,
    /// Declared complete by a person. Only then is it public.
    pub complete: bool,
    /// State of the default language now. Send it back when saving.
    pub source_revision: i32,
    /// Set while the texts of the default language are newer.
    pub text_changed_at: Option<String>,
    /// Set while the image is newer.
    pub media_changed_at: Option<String>,
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
    /// Zero until someone writes the translation. Send it back when saving.
    pub revision: i32,
}

impl From<ContentTranslation<PostFields>> for PostTranslationResponse {
    fn from(translation: ContentTranslation<PostFields>) -> Self {
        Self {
            locale: translation.locale,
            state: translation.state,
            title: translation.title,
            fields: translation.fields,
            complete: translation.complete,
            source_revision: translation.source_revision,
            text_changed_at: translation.text_changed_at,
            media_changed_at: translation.media_changed_at,
            updated_at: translation.updated_at,
            updated_by: translation.updated_by,
            revision: translation.revision,
        }
    }
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SavePostTranslationRequest {
    pub title: String,
    pub fields: PostFields,
    /// Needs every required text.
    pub complete: bool,
    /// `sourceRevision` of the translation that was on screen.
    pub source_revision: Option<i32>,
    /// `revision` of the translation that was on screen.
    pub revision: Option<i32>,
}

/// List the posts of a board.
///
/// Pinned ones come first while the newest ones are at the top and nothing narrows the
/// list down.
#[vespera::route(get, tags = ["posts"])]
pub async fn list_posts(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListPostsQuery>,
) -> Result<Json<ListPostsResponse>, PluginError> {
    current.require_staff()?;
    let board = Board::find(&db, &query.board).await?.board;
    let search = query.search.as_deref().map(str::trim).filter(|search| !search.is_empty());
    let sort = query.sort.unwrap_or(ContentSort::PublishedAt);
    let order = query.order.unwrap_or_default();
    let everything = search.is_none()
        && query.category.is_none()
        && query.status.is_none()
        && query.incomplete.is_none();
    let newest_first = sort == ContentSort::PublishedAt && order == SortOrder::Desc;
    let pinned_first = board.pinning_enabled && everything && newest_first;

    let category = query.category.as_deref().map(|category| match category {
        NO_CATEGORY => posts::Column::CategoryId.is_null(),
        id => posts::Column::CategoryId.eq(id),
    });
    let mut only = vec![entry_in(entry_ids(&board.id, category))];
    only.extend(search.map(entry_title_contains));
    only.extend(match query.status {
        Some(PostStatus::Draft) => Some(entry_was_published(false)),
        Some(PostStatus::Unpublished) => Some(entry_was_published(true)),
        Some(PostStatus::Published) | None => None,
    });
    let found = repository(db.clone(), images)
        .list(ContentQuery {
            page: query.page.unwrap_or(1),
            page_size: query.page_size.unwrap_or(DEFAULT_CONTENT_PAGE_SIZE),
            status: query.status.map(|status| match status {
                PostStatus::Published => ContentStatus::Published,
                PostStatus::Draft | PostStatus::Unpublished => ContentStatus::Draft,
            }),
            incomplete: query.incomplete,
            sort,
            order,
            only,
            first: pinned_first
                .then(|| entry_in(entry_ids(&board.id, Some(posts::Column::Pinned.eq(true))))),
            search: None,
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
    Ok(Json(ListPostsResponse {
        entries: found
            .entries
            .into_iter()
            // Nothing if someone has just deleted it.
            .filter_map(|record| Some(PostResponse::new(own.remove(&record.id)?, record)))
            .collect(),
        total: found.total,
        page: found.page,
        page_size: found.page_size,
    }))
}

/// Write a post, as a draft.
#[vespera::route(post, tags = ["posts"])]
pub async fn create_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreatePostRequest>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let board = Board::find(db, &request.board_id).await?;
    let category_id = board.category(request.category_id.unwrap_or_default())?;
    let input = NewContent {
        title: request.title,
        // Nobody sees it. Posts have numbers.
        slug: random_id(),
        fields: request.fields,
    };
    let record = repository.create_in(db, &current.sub, input).await?;
    let own = posts::ActiveModel {
        number: NotSet,
        entry_id: Set(record.id.clone()),
        board_id: Set(board.board.id.clone()),
        category_id: Set(category_id),
        pinned: Set(request.pinned),
        options_edit: Set(0),
        options_edited_at: Set(None),
        options_edited_by: Set(None),
    }
    .insert(db)
    .await?;
    let post = Post { own, board };
    transaction
        .emit(&ContentCreated {
            actor: current.sub,
            content: post.told(repository.snapshot(&record)?, false, false),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(PostResponse::new(post.own, record)))
}

/// Read a post.
#[vespera::route(get, path = "/{id}", tags = ["posts"])]
pub async fn get_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let record = repository(db.clone(), images).get(&id).await?;
    Ok(Json(PostResponse::new(find(&db, &id).await?, record)))
}

/// Change a post in the default language, and what every language shares.
#[vespera::route(put, path = "/{id}", tags = ["posts"])]
pub async fn update_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdatePostRequest>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (mut post, before) = Post::open(db, &repository, &id).await?;
    let base = request.base.unwrap_or_default();

    let mut unseen = vec![];
    let category_id = match request.category_id {
        Some(category) => post.board.category(category)?,
        None => post.own.category_id.clone(),
    };
    let pinned = request.pinned.unwrap_or(post.own.pinned);
    if category_id != post.own.category_id || pinned != post.own.pinned {
        if base.options.is_some_and(|seen| seen != post.own.options_edit) {
            unseen.push(EditConflict {
                part: "options".to_string(),
                edit: options_edit(&post.own),
            });
        }
        post.own.category_id = category_id;
        post.own.pinned = pinned;
        post.own.options_edit += 1;
        post.own.options_edited_at = Some(chrono::Utc::now().into());
        post.own.options_edited_by = Some(current.sub.clone());
    }

    let patch = ContentPatch {
        // Also there if only the options change, so that the entry is as new as they are.
        title: Some(request.title.unwrap_or(before.title)),
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: request.fields,
        fields_to_save: request.fields_to_save.unwrap_or_default(),
        base: ContentBase {
            content: base.content,
            slug: None,
            media: base.media,
        },
    };
    let record = match repository.update_in(db, &current.sub, &id, patch).await {
        Ok(update) => Some(update.record),
        Err(ContentError::Conflict(others)) => {
            unseen.extend(others.into_iter().map(EditConflict::from));
            None
        }
        Err(error) => return Err(error.into()),
    };
    let Some(record) = record.filter(|_| unseen.is_empty()) else {
        return Err(PluginError::edit_conflict(unseen));
    };
    post.own.clone().into_active_model().reset_all().update(db).await?;
    let seen = post.seen(record.status);
    transaction
        .emit(&ContentUpdated {
            actor: current.sub,
            content: post.told(repository.snapshot(&record)?, seen, seen),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(PostResponse::new(post.own, record)))
}

/// Read a post in one of the other languages, empty until someone writes it.
#[vespera::route(get, path = "/{id}/translations/{locale}", tags = ["posts"])]
pub async fn get_post_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
) -> Result<Json<PostTranslationResponse>, PluginError> {
    current.require_staff()?;
    let translation = repository(db, images).translation(&id, &locale).await?;
    Ok(Json(translation.into()))
}

/// Write a post in one of the other languages.
#[vespera::route(put, path = "/{id}/translations/{locale}", tags = ["posts"])]
pub async fn save_post_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
    Json(request): Json<SavePostTranslationRequest>,
) -> Result<Json<PostTranslationResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (post, record) = Post::open(db, &repository, &id).await?;
    let input = TranslationInput {
        title: request.title,
        fields: request.fields,
        complete: request.complete,
        source_revision: request.source_revision,
        revision: request.revision,
    };
    let (translation, mut saved) = repository
        .save_translation_in(db, &current.sub, &id, &locale, input)
        .await?;
    saved.published = saved
        .published
        .filter(|_| post.seen(record.status))
        .map(|content| post.told(content, true, true));
    transaction.emit(&saved).await?;
    transaction.commit().await?;
    Ok(Json(translation.into()))
}

/// Publish a post.
#[vespera::route(post, path = "/{id}/publish", tags = ["posts"])]
pub async fn publish_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (post, _) = Post::open(db, &repository, &id).await?;
    if post.board.board.approval_enabled {
        return Err(PluginError::conflict("Someone else has to approve posts of this board")
            .with_code("APPROVAL_REQUIRED"));
    }
    let (record, changed) = repository
        .transition_in(db, &current.sub, &id, ContentStatus::Published)
        .await?;
    if changed {
        let content = repository.snapshot(&record)?;
        transaction
            .emit(&ContentPublished {
                actor: current.sub,
                content: post.told(content, false, post.seen(record.status)),
            })
            .await?;
        transaction.commit().await?;
    }
    Ok(Json(PostResponse::new(post.own, record)))
}

/// Take a post down.
#[vespera::route(post, path = "/{id}/unpublish", tags = ["posts"])]
pub async fn unpublish_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (post, before) = Post::open(db, &repository, &id).await?;
    let (record, changed) = repository
        .transition_in(db, &current.sub, &id, ContentStatus::Draft)
        .await?;
    if changed {
        let content = repository.snapshot(&record)?;
        transaction
            .emit(&ContentUnpublished {
                actor: current.sub,
                content: post.told(content, post.seen(before.status), false),
            })
            .await?;
        transaction.commit().await?;
    }
    Ok(Json(PostResponse::new(post.own, record)))
}

/// Delete a post. It can come back from the trash, with the same number.
#[vespera::route(delete, path = "/{id}", tags = ["posts"])]
pub async fn delete_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeletePostResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (post, _) = Post::open(db, &repository, &id).await?;
    let own = serde_json::to_value(&post.own).map_err(unreadable)?;
    let record = repository.delete_in(db, trash, &current.sub, &id, own).await?;
    posts::Entity::delete_by_id(post.own.number).exec(db).await?;
    transaction
        .emit(&ContentDeleted {
            actor: current.sub,
            content: post.told(repository.snapshot(&record)?, post.seen(record.status), false),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(DeletePostResponse { deleted_id: id }))
}
