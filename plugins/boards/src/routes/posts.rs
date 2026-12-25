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
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, DatabaseTransaction,
    EntityTrait, QueryFilter, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        entry_in, entry_published_by, entry_title_contains, entry_was_published, find_copies,
        random_id, ContentCreated, ContentDeleted, ContentPublished, ContentQuery, ContentSnapshot,
        ContentSort, ContentTranslation, ContentUnpublished, ContentUpdated, Images,
        LanguageState, LanguageStatus, SortOrder, TranslationInput,
    },
    Authorize, ContentBase, ContentError, ContentPatch, ContentRecord, ContentRepository,
    ContentStatus, CurrentUser, EditConflict, EventBus, FieldsToSave, NewContent, PluginError,
    PluginResult, RuntimeStorage, Trash, DEFAULT_CONTENT_PAGE_SIZE,
};

use crate::{
    attachments::{assign, discard, of_posts, remove_files, Attachment},
    audit::{PostEdited, PostEditsDropped, PostStep, ReviewCancelled, ReviewRequested},
    board::Board,
    edits::{finish, forget, publish, take_over, Edit},
    models::{attachments, posts},
    names::unreadable,
    options::{OptionChanges, Options},
    post::{copies, entry_ids, options_edit, repository, Post, PostFields, COLLECTION},
    post_response::{PostEdit, PostResponse},
    review::{self, check_unlocked, ReviewState},
    visibility::{PostClock, PostStatus},
};

/// What a list calls posts without a category.
const NO_CATEGORY: &str = "none";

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
    /// Such as `2026-12-20T09:00:00+09:00`, or `2026-12-20T09:00` in the time zone of
    /// the site.
    pub publish_at: Option<String>,
    /// Such as `2026-11-09`.
    pub ends_on: Option<String>,
    /// IDs of uploads for the board, in the order in which people see them.
    #[serde(default)]
    pub attachments: Vec<String>,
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
    /// When to publish it, empty for at once. A post that is on the site keeps its time.
    pub publish_at: Option<String>,
    /// Last day on the site, empty if it stays.
    pub ends_on: Option<String>,
    /// IDs of all files that it has from now on, in order. Those left out are deleted.
    pub attachments: Option<Vec<String>>,
    /// Saving fails with `EDIT_CONFLICT` if a part that it changes has a newer revision.
    pub base: Option<PostBase>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PostChanges {
    /// What visitors see, or will at the time of the post.
    pub before: PostVersion,
    pub after: PostVersion,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PostVersion {
    pub category_id: Option<String>,
    pub pinned: bool,
    pub publish_at: Option<String>,
    pub ends_on: Option<String>,
    pub attachments: Vec<Attachment>,
    /// In every language of the site, the default one first.
    pub texts: Vec<PostText>,
}

impl PostVersion {
    fn new(options: Options, files: Vec<attachments::Model>) -> Self {
        Self {
            category_id: options.category_id,
            pinned: options.pinned,
            publish_at: options.publish_at.map(|time| time.to_rfc3339()),
            ends_on: options.ends_on.map(|day| day.to_string()),
            attachments: files.into_iter().map(Attachment::from).collect(),
            texts: vec![],
        }
    }
}

#[derive(Debug, Serialize, Schema)]
pub struct PostText {
    pub locale: String,
    pub title: String,
    pub fields: PostFields,
    /// Whether visitors get it.
    pub complete: bool,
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

    let clock = Clock::read(&db).await?;
    let mut own = vec![];
    match query.category.as_deref() {
        Some(NO_CATEGORY) => own.push(posts::Column::CategoryId.is_null()),
        Some(id) => own.push(posts::Column::CategoryId.eq(id)),
        None => {}
    }
    let mut only = vec![];
    only.extend(search.map(entry_title_contains));
    match query.status {
        Some(PostStatus::Draft) => {
            only.push(entry_was_published(false));
            own.push(posts::Column::Review.is_null());
        }
        Some(PostStatus::Unpublished) => {
            only.push(entry_was_published(true));
            own.push(posts::Column::Review.is_null());
        }
        // Also changes to posts that are on the site.
        Some(PostStatus::InReview) => {
            own.push(posts::Column::Review.eq(ReviewState::Requested.stored()));
        }
        Some(PostStatus::Rejected) => {
            own.push(posts::Column::Review.eq(ReviewState::Rejected.stored()));
        }
        Some(PostStatus::Scheduled) => only.push(entry_published_by(clock.now, false)),
        Some(PostStatus::Published) => {
            only.push(entry_published_by(clock.now, true));
            own.push(
                Condition::any()
                    .add(posts::Column::EndsOn.is_null())
                    .add(posts::Column::EndsOn.gte(clock.today()))
                    .into(),
            );
        }
        Some(PostStatus::Ended) => {
            only.push(entry_published_by(clock.now, true));
            own.push(posts::Column::EndsOn.lt(clock.today()));
        }
        None => {}
    }
    only.push(entry_in(entry_ids(&board.id, own)));
    let found = repository(db.clone(), images)
        .list(ContentQuery {
            page: query.page.unwrap_or(1),
            page_size: query.page_size.unwrap_or(DEFAULT_CONTENT_PAGE_SIZE),
            status: query.status.and_then(|status| match status {
                PostStatus::Draft | PostStatus::Unpublished => Some(ContentStatus::Draft),
                PostStatus::Scheduled | PostStatus::Published | PostStatus::Ended => {
                    Some(ContentStatus::Published)
                }
                PostStatus::InReview | PostStatus::Rejected => None,
            }),
            incomplete: query.incomplete,
            sort,
            order,
            only,
            first: pinned_first
                .then(|| entry_in(entry_ids(&board.id, vec![posts::Column::Pinned.eq(true)]))),
            search: None,
        })
        .await?;

    let ids: Vec<_> = found.entries.iter().map(|entry| entry.id.clone()).collect();
    let mut files = of_posts(&db, ids.clone()).await?;
    let mut edits: HashMap<_, _> = find_copies(&db, COLLECTION, &ids)
        .await?
        .into_iter()
        .map(|copy| {
            let edit = PostEdit {
                edited_at: copy.updated_at,
                edited_by: copy.updated_by.unwrap_or_default(),
            };
            (copy.of, edit)
        })
        .collect();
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
            .filter_map(|record| {
                let files = files.remove(&record.id).unwrap_or_default();
                Some(PostResponse {
                    edit: edits.remove(&record.id),
                    ..PostResponse::new(own.remove(&record.id)?, files, record, &clock)
                })
            })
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
    transaction.expect_new("boards/posts", &current.sub).await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let board = Board::find(db, &request.board_id).await?;
    let options = Options::default().change(
        OptionChanges {
            category_id: request.category_id,
            pinned: Some(request.pinned),
            publish_at: request.publish_at,
            ends_on: request.ends_on,
        },
        &board,
        &clock,
    )?;
    let input = NewContent {
        title: request.title,
        // Nobody sees it. Posts have numbers.
        slug: random_id(),
        fields: request.fields,
    };
    let record = repository.create_in(db, &current.sub, input).await?;
    let own = posts::ActiveModel {
        entry_id: Set(record.id.clone()),
        board_id: Set(board.board.id.clone()),
        category_id: Set(options.category_id),
        pinned: Set(options.pinned),
        publish_at: Set(options.publish_at),
        ends_on: Set(options.ends_on),
        seen: Set(false),
        options_edit: Set(0),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let (files, _) = assign(db, &board.board, &record.id, vec![], &request.attachments).await?;
    let mut post = Post { own, board, files, edit: None };
    transaction.made("boards/posts", &current.sub, &record.id).await?;
    transaction
        .emit(&ContentCreated {
            actor: current.sub,
            content: post.tell(repository.snapshot(&record)?, false),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(PostResponse::new(post.own, post.files, record, &clock)))
}

/// Read a post, with changes that visitors do not see yet.
#[vespera::route(get, path = "/{id}", tags = ["posts"])]
pub async fn get_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let (repository, copies) = (repository(db.clone(), images), copies(db.clone(), images));
    let transaction = db.begin().await?;
    let clock = Clock::read(&transaction).await?;
    let (post, record) = Post::open(&transaction, &repository, &id).await?;
    let changed = post.changed(&transaction, &copies).await?;
    Ok(Json(PostResponse::of(post, record, changed, &clock)?))
}

/// Read what changes to a post do, beside what visitors see, or will at its time.
#[vespera::route(get, path = "/{id}/changes", tags = ["posts"])]
pub async fn get_post_changes(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostChanges>, PluginError> {
    current.require_staff()?;
    let (repository, copies) = (repository(db.clone(), images), copies(db.clone(), images));
    let transaction = db.begin().await?;
    let (post, _) = Post::open(&transaction, &repository, &id).await?;
    transaction.commit().await?;
    let Some(edit) = post.edit else { return Err(no_changes()) };
    let after = PostVersion::new(edit.options(), edit.files(&post.files)?);
    Ok(Json(PostChanges {
        before: PostVersion {
            texts: texts(&repository, &id).await?,
            ..PostVersion::new(Options::of(&post.own), post.files)
        },
        after: PostVersion {
            texts: texts(&copies, &edit.copy.id).await?,
            ..after
        },
    }))
}

fn no_changes() -> PluginError {
    PluginError::conflict("Visitors see everything of the post already").with_code("NO_CHANGES")
}

/// The default language first.
async fn texts(
    repository: &ContentRepository<PostFields>,
    id: &str,
) -> PluginResult<Vec<PostText>> {
    let record = repository.get(id).await?;
    let mut texts = vec![];
    for (position, LanguageStatus { locale, state }) in record.languages.into_iter().enumerate() {
        texts.push(if position == 0 {
            PostText {
                locale,
                title: record.title.clone(),
                fields: record.fields.clone(),
                complete: state == LanguageState::Complete,
            }
        } else {
            let ContentTranslation { title, fields, complete, .. } =
                repository.translation(id, &locale).await?;
            PostText { locale, title, fields, complete }
        });
    }
    Ok(texts)
}

/// Change a post in the default language, and what every language shares.
///
/// Where somebody has to approve posts, visitors go on to see one that is on the site as it
/// was until then.
#[vespera::route(put, path = "/{id}", tags = ["posts"])]
pub async fn update_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Extension(storage): Extension<RuntimeStorage>,
    Path(id): Path<String>,
    Json(request): Json<UpdatePostRequest>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let (repository, copies) = (repository(db.clone(), images), copies(db, images));
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut post, before) = Post::open(db, &repository, &id).await?;
    check_unlocked(&post.own)?;
    let status = clock.status_of(&post.own, &before);
    let had_changes = post.edit.is_some();
    if post.is_edited_apart(before.status) {
        post.edit(db).await?;
    }
    let texts = if post.edit.is_some() { &copies } else { &repository };
    let change = change(db, texts, &clock, &actor, &mut post, status, request).await?;
    let mut removed = change.removed;
    let response = if post.edit.is_some() && post.board.board.approval_enabled {
        if !had_changes && !change.anything {
            // Nobody has to approve what is the same.
            return Ok(Json(PostResponse::new(post.own, post.files, before, &clock)));
        }
        transaction.emit(&PostEdited(post.step(&actor, before.title.clone()))).await?;
        PostResponse::of(post, before, Some(change.record), &clock)?
    } else {
        let (record, content) = if post.edit.is_some() {
            post.check_complete(db, &repository, &copies).await?;
            let finished = finish(db, &repository, &clock, &actor, &mut post, status).await?;
            removed.extend(finished.removed);
            (finished.record, finished.content)
        } else {
            let mut record = change.record;
            if change.moved && status == PostStatus::Scheduled {
                // Without a time it does not wait any longer.
                record = publish(db, &repository, &clock, &actor, &mut post).await?;
            }
            let seen = post.is_seen(clock.status_of(&post.own, &record));
            let content = post.tell(repository.snapshot(&record)?, seen);
            post.save(db).await?;
            (record, content)
        };
        transaction.emit(&ContentUpdated { actor, content }).await?;
        PostResponse::new(post.own, post.files, record, &clock)
    };
    transaction.commit().await?;
    remove_files(&storage, removed).await;
    Ok(Json(response))
}

/// What a request has done to a post, or to its changes if they wait apart.
struct Change {
    record: ContentRecord<PostFields>,
    /// Whether anything is not as it was.
    anything: bool,
    /// Whether it has another time to be published.
    moved: bool,
    /// IDs of files to remove after the transaction.
    removed: Vec<String>,
}

/// Change what people work on, which `texts` has.
async fn change(
    db: &DatabaseTransaction,
    texts: &ContentRepository<PostFields>,
    clock: &Clock,
    actor: &str,
    post: &mut Post,
    status: PostStatus,
    request: UpdatePostRequest,
) -> PluginResult<Change> {
    let id = post.edit.as_ref().map_or(&post.own.entry_id, |edit| &edit.copy.id).clone();
    let before = texts.get_in(db, &id).await?;
    let base = request.base.unwrap_or_default();
    let (options, last, files) = match &post.edit {
        Some(edit) => (edit.options(), edit.options_edit(), edit.file_ids()?),
        None => (
            Options::of(&post.own),
            options_edit(&post.own),
            post.files.iter().map(|file| file.id.clone()).collect(),
        ),
    };
    let mut wanted = options.clone().change(
        OptionChanges {
            category_id: request.category_id,
            pinned: request.pinned,
            publish_at: request.publish_at,
            ends_on: request.ends_on,
        },
        &post.board,
        clock,
    )?;
    if matches!(status, PostStatus::Published | PostStatus::Ended) {
        wanted.publish_at = options.publish_at;
    }
    let moved = wanted.publish_at != options.publish_at;
    let files = request.attachments.filter(|wanted| *wanted != files);
    let chosen = wanted != options || files.is_some();
    let mut unseen = vec![];
    if chosen && base.options.is_some_and(|seen| seen != last.revision) {
        unseen.push(EditConflict {
            part: "options".to_string(),
            edit: last,
        });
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
    let record = match texts.update_in(db, actor, &id, patch).await {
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

    let mut removed = vec![];
    if let Some(edit) = &mut post.edit {
        if chosen {
            edit.choose(wanted, actor);
        }
        if let Some(files) = files {
            removed = edit.choose_files(db, &post.board.board, &post.files, &files).await?;
        }
        edit.save(db).await?;
    } else {
        if chosen {
            wanted.put(&mut post.own, actor);
        }
        if let Some(files) = files {
            let before = std::mem::take(&mut post.files);
            let entry = post.own.entry_id.clone();
            (post.files, removed) =
                assign(db, &post.board.board, &entry, before, &files).await?;
        }
    }
    let same_texts = record.content_edit.revision == before.content_edit.revision
        && record.media_edit.revision == before.media_edit.revision;
    Ok(Change {
        record,
        anything: chosen || !same_texts,
        moved,
        removed,
    })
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
    let copy = find_copies(&db, COLLECTION, std::slice::from_ref(&id)).await?.pop();
    let translation = match copy {
        Some(copy) => copies(db, images).translation(&copy.id, &locale).await?,
        None => repository(db, images).translation(&id, &locale).await?,
    };
    Ok(Json(translation.into()))
}

/// Write a post in one of the other languages.
#[vespera::route(put, path = "/{id}/translations/{locale}", tags = ["posts"])]
pub async fn save_post_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
    Json(request): Json<SavePostTranslationRequest>,
) -> Result<Json<PostTranslationResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let (repository, copies) = (repository(db.clone(), images), copies(db, images));
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut post, record) = Post::open(db, &repository, &id).await?;
    check_unlocked(&post.own)?;
    let status = clock.status_of(&post.own, &record);
    let input = TranslationInput {
        title: request.title,
        fields: request.fields,
        complete: request.complete,
        source_revision: request.source_revision,
        revision: request.revision,
    };
    let mut removed = vec![];
    let translation = if post.is_edited_apart(record.status) {
        let copy = post.edit(db).await?.copy.id.clone();
        let (translation, saved) =
            copies.save_translation_in(db, &actor, &copy, &locale, input).await?;
        if post.board.board.approval_enabled {
            let step = PostStep {
                locale: Some(saved.locale),
                ..post.step(&actor, record.title)
            };
            transaction.emit(&PostEdited(step)).await?;
        } else {
            post.check_complete(db, &repository, &copies).await?;
            let finished = finish(db, &repository, &clock, &actor, &mut post, status).await?;
            removed = finished.removed;
            let content = finished.content;
            transaction.emit(&ContentUpdated { actor, content }).await?;
        }
        translation
    } else {
        let (translation, mut saved) =
            repository.save_translation_in(db, &actor, &id, &locale, input).await?;
        saved.published = saved
            .published
            .filter(|_| post.is_seen(status))
            .map(|content| post.tell(content, true));
        post.save(db).await?;
        transaction.emit(&saved).await?;
        translation
    };
    transaction.commit().await?;
    remove_files(&storage, removed).await;
    Ok(Json(translation.into()))
}

/// Publish a post, at once or at the time that it has.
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
    let clock = Clock::read(db).await?;
    let (mut post, before) = Post::open(db, &repository, &id).await?;
    if post.board.board.approval_enabled {
        return Err(PluginError::conflict("Someone else has to approve posts of this board")
            .with_code("APPROVAL_REQUIRED"));
    }
    if before.status == ContentStatus::Published {
        return Ok(Json(PostResponse::new(post.own, post.files, before, &clock)));
    }
    let options = Options::of(&post.own);
    options.check_start(&clock)?;
    options.check_end(&clock)?;
    let record = publish(db, &repository, &clock, &current.sub, &mut post).await?;
    let seen = post.is_seen(clock.status_of(&post.own, &record));
    let content = post.tell(repository.snapshot(&record)?, seen);
    post.save(db).await?;
    transaction.emit(&ContentPublished { actor: current.sub, content }).await?;
    transaction.commit().await?;
    Ok(Json(PostResponse::new(post.own, post.files, record, &clock)))
}

/// Take a post down. One that is scheduled does not wait any longer.
///
/// If it has changes that visitors have not seen, only those stay. A request to approve
/// them ends. Nobody has to approve this.
#[vespera::route(post, path = "/{id}/unpublish", tags = ["posts"])]
pub async fn unpublish_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut post, before) = Post::open(db, &repository, &id).await?;
    if before.status == ContentStatus::Draft {
        return Ok(Json(PostResponse::new(post.own, post.files, before, &clock)));
    }
    let removed = take_over(db, &mut post).await?;
    review::clear(&mut post.own);
    post.own.publish_at = None;
    let (record, _) =
        repository.transition_in(db, &current.sub, &id, ContentStatus::Draft).await?;
    let content = ContentSnapshot {
        // Nobody has approved the other one.
        title: before.title,
        ..repository.snapshot(&record)?
    };
    let content = post.tell(content, false);
    post.save(db).await?;
    transaction.emit(&ContentUnpublished { actor: current.sub, content }).await?;
    transaction.commit().await?;
    remove_files(&storage, removed).await;
    Ok(Json(PostResponse::new(post.own, post.files, record, &clock)))
}

/// Ask somebody else to approve a post, or the changes to one that is on the site.
///
/// Nobody can change it until somebody decides, or cancels the request.
#[vespera::route(post, path = "/{id}/review", tags = ["posts"])]
pub async fn request_review(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let (repository, copies) = (repository(db.clone(), images), copies(db, images));
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut post, record) = Post::open(db, &repository, &id).await?;
    let changed = post.changed(db, &copies).await?;
    if !post.board.board.approval_enabled {
        return Err(PluginError::conflict("Nobody has to approve posts of this board")
            .with_code("APPROVAL_DISABLED"));
    }
    if ReviewState::of(&post.own) == Some(ReviewState::Requested) {
        return Ok(Json(PostResponse::of(post, record, changed, &clock)?));
    }
    if record.status == ContentStatus::Published && changed.is_none() {
        return Err(no_changes());
    }
    post.check_complete(db, &repository, &copies).await?;
    let options = post.edit.as_ref().map_or_else(|| Options::of(&post.own), Edit::options);
    // Visitors have seen the others already.
    if !matches!(clock.status_of(&post.own, &record), PostStatus::Published | PostStatus::Ended) {
        options.check_start(&clock)?;
        options.check_end(&clock)?;
    }
    review::request(&mut post.own, &current.sub);
    post.save(db).await?;
    let step = post.step(&current.sub, record.title.clone());
    transaction.emit(&ReviewRequested(step)).await?;
    transaction.commit().await?;
    Ok(Json(PostResponse::of(post, record, changed, &clock)?))
}

/// Take a request back, so that people can go on to change the post.
#[vespera::route(delete, path = "/{id}/review", tags = ["posts"])]
pub async fn cancel_review(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let (repository, copies) = (repository(db.clone(), images), copies(db, images));
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut post, record) = Post::open(db, &repository, &id).await?;
    if ReviewState::of(&post.own) != Some(ReviewState::Requested) {
        return Err(PluginError::conflict("Nobody is asked to approve the post any more")
            .with_code("REVIEW_GONE"));
    }
    review::clear(&mut post.own);
    post.save(db).await?;
    let changed = post.changed(db, &copies).await?;
    let step = post.step(&current.sub, record.title.clone());
    transaction.emit(&ReviewCancelled(step)).await?;
    transaction.commit().await?;
    Ok(Json(PostResponse::of(post, record, changed, &clock)?))
}

/// Forget the changes that visitors have not seen, with the files that came with them.
#[vespera::route(delete, path = "/{id}/changes", tags = ["posts"])]
pub async fn drop_post_changes(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PostResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut post, record) = Post::open(db, &repository, &id).await?;
    check_unlocked(&post.own)?;
    if post.edit.is_none() {
        return Ok(Json(PostResponse::new(post.own, post.files, record, &clock)));
    }
    let removed = forget(db, &mut post).await?;
    review::clear(&mut post.own);
    post.save(db).await?;
    let step = post.step(&current.sub, record.title.clone());
    transaction.emit(&PostEditsDropped(step)).await?;
    transaction.commit().await?;
    remove_files(&storage, removed).await;
    Ok(Json(PostResponse::new(post.own, post.files, record, &clock)))
}

/// Delete a post. It can come back from the trash, with the same number.
///
/// If it has changes that visitors have not seen, only those come back.
#[vespera::route(delete, path = "/{id}", tags = ["posts"])]
pub async fn delete_post(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    Extension(storage): Extension<RuntimeStorage>,
    Path(id): Path<String>,
) -> Result<Json<DeletePostResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (mut post, before) = Post::open(db, &repository, &id).await?;
    let mut removed = take_over(db, &mut post).await?;
    review::clear(&mut post.own);
    let own = serde_json::to_value(&post.own).map_err(unreadable)?;
    let record = repository.delete_in(db, trash, &current.sub, &id, own).await?;
    posts::Entity::delete_by_id(post.own.number).exec(db).await?;
    removed.extend(discard(db, trash, &current.sub, std::mem::take(&mut post.files)).await?);
    let content = ContentSnapshot {
        // Nobody has approved the other one.
        title: before.title,
        ..repository.snapshot(&record)?
    };
    let content = post.tell(content, false);
    transaction.emit(&ContentDeleted { actor: current.sub, content }).await?;
    transaction.commit().await?;
    remove_files(&storage, removed).await;
    Ok(Json(DeletePostResponse { deleted_id: id }))
}
