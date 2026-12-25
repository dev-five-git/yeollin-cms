//! Questions, mounted at `/api/faq`. Everyone who works in the admin writes them.

pub mod categories;
pub mod public;

use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, ModelTrait,
    QueryFilter, QuerySelect, QueryTrait, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    moved,
    names::unreadable,
    neighbor,
    yeollin_core::{
        entry_in, entry_title_contains, random_id, ContentCreated, ContentDeleted,
        ContentLanguages, ContentPublished, ContentQuery, ContentSeenChanged, ContentTranslation,
        ContentUnpublished, ContentUpdated, Images, LanguageState, TranslationInput,
    },
    Authorize, ContentBase, ContentError, ContentPatch, ContentRecord, ContentRepository,
    ContentStatus, CurrentUser, EditConflict, EventBus, NewContent, PluginError, PluginResult,
    Trash, DEFAULT_CONTENT_PAGE_SIZE,
};

use self::categories::FaqCategoryResponse;
use crate::{
    audit::QuestionMoved,
    category::{all_categories, called, choose, find_category},
    models::questions,
    question::{
        all_questions, bottom, is_public, open, options_edit, place_of, questions_in, repository,
        tell, QuestionFields,
    },
    response::QuestionResponse,
};

/// As many entries as [`ContentRepository::list`] answers at once.
const MAX_PAGE_SIZE: u64 = 100;
/// What the list calls questions without a category.
const NO_CATEGORY: &str = "none";

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListQuestionsQuery {
    /// ID of the category, or `none` for questions without one.
    pub category: Option<String>,
    /// Part of the question in the default language.
    pub search: Option<String>,
    /// Language in which the question is not finished, or no longer up to date.
    pub incomplete: Option<String>,
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListQuestionsResponse {
    /// In the order in which visitors see them: by category, then by place. Those without a
    /// category come last.
    pub questions: Vec<QuestionResponse>,
    /// All of them, whatever the list shows.
    pub categories: Vec<FaqCategoryResponse>,
    /// How many questions have no category.
    pub uncategorized: u64,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreateQuestionRequest {
    /// The question in the default language.
    pub title: String,
    /// In the default language. Without an answer when left out.
    pub fields: Option<QuestionFields>,
    /// ID. None when left out or empty.
    pub category_id: Option<String>,
    /// Show it on the site at once, which needs an answer.
    pub public: bool,
}

/// Revisions that were on screen. A part left out is not checked.
#[derive(Clone, Copy, Debug, Default, Deserialize, Schema)]
#[serde(default)]
pub struct QuestionBase {
    pub content: Option<i32>,
    pub options: Option<i32>,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateQuestionRequest {
    /// The question in the default language.
    pub title: Option<String>,
    /// In the default language.
    pub fields: Option<QuestionFields>,
    /// It goes to the bottom of another category. Empty for none.
    pub category_id: Option<String>,
    /// Whether it is on the site, which needs an answer.
    pub public: Option<bool>,
    /// Saving fails with `EDIT_CONFLICT` if a part that it changes has a newer revision.
    pub base: Option<QuestionBase>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct MoveQuestionRequest {
    /// Before the question above it, or else behind the one below it.
    pub up: bool,
}

#[derive(Debug, Serialize, Schema)]
pub struct MoveQuestionResponse {
    /// False if it was at the end already.
    pub moved: bool,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteQuestionResponse {
    pub deleted_id: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct QuestionTranslationResponse {
    pub locale: String,
    pub state: LanguageState,
    /// The question.
    pub title: String,
    pub fields: QuestionFields,
    /// Declared complete by a person. Only then is it public.
    pub complete: bool,
    /// State of the default language now. Send it back when saving.
    pub source_revision: i32,
    /// Set while the default language is newer.
    pub text_changed_at: Option<String>,
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
    /// Zero until someone writes the translation. Send it back when saving.
    pub revision: i32,
}

impl From<ContentTranslation<QuestionFields>> for QuestionTranslationResponse {
    fn from(translation: ContentTranslation<QuestionFields>) -> Self {
        Self {
            locale: translation.locale,
            state: translation.state,
            title: translation.title,
            fields: translation.fields,
            complete: translation.complete,
            source_revision: translation.source_revision,
            text_changed_at: translation.text_changed_at,
            updated_at: translation.updated_at,
            updated_by: translation.updated_by,
            revision: translation.revision,
        }
    }
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SaveQuestionTranslationRequest {
    /// The question.
    pub title: String,
    pub fields: QuestionFields,
    /// Needs a question and an answer.
    pub complete: bool,
    /// `sourceRevision` of the translation that was on screen.
    pub source_revision: Option<i32>,
    /// `revision` of the translation that was on screen.
    pub revision: Option<i32>,
}

/// List the questions, with the categories that they can have.
#[vespera::route(get, tags = ["faq"])]
pub async fn list_questions(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListQuestionsQuery>,
) -> Result<Json<ListQuestionsResponse>, PluginError> {
    current.require_staff()?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(DEFAULT_CONTENT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let categories = all_categories(&db).await?;
    let mut found = all_questions(&db, &categories).await?;
    // Before anything is left out, so that a search does not change the places.
    let mut counts: HashMap<Option<String>, u64> = HashMap::new();
    let mut places = HashMap::new();
    for own in &found {
        let count = counts.entry(own.category_id.clone()).or_default();
        *count += 1;
        places.insert(own.entry_id.clone(), *count);
    }

    match query.category.as_deref() {
        None => {}
        Some(NO_CATEGORY) => found.retain(|own| own.category_id.is_none()),
        Some(id) => {
            find_category(&db, id).await?;
            found.retain(|own| own.category_id.as_deref() == Some(id));
        }
    }
    let search = query.search.as_deref().map(str::trim).filter(|search| !search.is_empty());
    let conditions = ContentQuery {
        only: search.map(entry_title_contains).into_iter().collect(),
        incomplete: query.incomplete,
        ..ContentQuery::default()
    };
    let mut records = read_all(&repository(db, images), &found, conditions).await?;
    found.retain(|own| records.contains_key(&own.entry_id));

    let total = found.len() as u64;
    let skipped = usize::try_from((page - 1).saturating_mul(page_size)).unwrap_or(usize::MAX);
    Ok(Json(ListQuestionsResponse {
        questions: found
            .into_iter()
            .skip(skipped)
            .take(page_size as usize)
            .filter_map(|own| {
                let record = records.remove(&own.entry_id)?;
                let place = places.get(&own.entry_id).copied().unwrap_or_default();
                Some(QuestionResponse::new(own, record, place))
            })
            .collect(),
        uncategorized: counts.get(&None::<String>).copied().unwrap_or_default(),
        categories: categories
            .into_iter()
            .map(|category| {
                let questions = counts.get(&Some(category.id.clone())).copied();
                FaqCategoryResponse::new(category, questions.unwrap_or_default())
            })
            .collect::<PluginResult<_>>()?,
        total,
        page,
        page_size,
    }))
}

/// The content of those questions that meet the conditions, by its ID.
async fn read_all(
    repository: &ContentRepository<QuestionFields>,
    questions: &[questions::Model],
    conditions: ContentQuery,
) -> PluginResult<HashMap<String, ContentRecord<QuestionFields>>> {
    let mut records = HashMap::new();
    for some in questions.chunks(MAX_PAGE_SIZE as usize) {
        let ids = questions::Entity::find()
            .select_only()
            .column(questions::Column::EntryId)
            .filter(questions::Column::EntryId.is_in(some.iter().map(|own| &own.entry_id)))
            .into_query();
        let mut query = ContentQuery {
            page: 1,
            page_size: MAX_PAGE_SIZE,
            ..conditions.clone()
        };
        query.only.push(entry_in(ids));
        let found = repository.list(query).await?;
        records.extend(found.entries.into_iter().map(|record| (record.id.clone(), record)));
    }
    Ok(records)
}

/// Even a private question needs this much, or nobody could tell it from the others.
fn check_title(title: &str) -> PluginResult<()> {
    if title.trim().is_empty() {
        return Err(ContentError::Incomplete(vec!["title".to_string()]).into());
    }
    Ok(())
}

/// Add a question, for the bottom of its category.
#[vespera::route(post, tags = ["faq"])]
pub async fn create_question(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreateQuestionRequest>,
) -> Result<Json<QuestionResponse>, PluginError> {
    current.require_staff()?;
    check_title(&request.title)?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    transaction.expect_new("faq", &actor).await?;
    let db = transaction.connection();
    let category_id = choose(db, request.category_id.as_deref().unwrap_or_default()).await?;
    let input = NewContent {
        title: request.title,
        // Nobody sees it. Sites ask for all questions at once.
        slug: random_id(),
        fields: request.fields.unwrap_or_default(),
    };
    let mut record = repository.create_in(db, &actor, input).await?;
    let own = questions::ActiveModel {
        entry_id: Set(record.id.clone()),
        place: Set(bottom(db, category_id.as_deref()).await?),
        category_id: Set(category_id),
        options_edit: Set(0),
        ..Default::default()
    }
    .insert(db)
    .await?;
    if request.public {
        let status = ContentStatus::Published;
        (record, _) = repository.transition_in(db, &actor, &record.id, status).await?;
    }
    let place = place_of(db, &own).await?;
    let content = tell(repository.snapshot(&record)?, false, false);
    transaction.made("faq", &actor, &record.id).await?;
    transaction.emit(&ContentCreated { actor, content }).await?;
    if request.public {
        let content = tell(repository.snapshot(&record)?, false, true);
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(Json(QuestionResponse::new(own, record, place)))
}

/// Read a question.
#[vespera::route(get, path = "/{id}", tags = ["faq"])]
pub async fn get_question(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<QuestionResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db.clone(), images);
    let transaction = db.begin().await?;
    let (own, record) = open(&transaction, &repository, &id).await?;
    let place = place_of(&transaction, &own).await?;
    Ok(Json(QuestionResponse::new(own, record, place)))
}

/// Change a question in the default language, and what every language shares.
///
/// Visitors see it at once if it is on the site.
#[vespera::route(put, path = "/{id}", tags = ["faq"])]
pub async fn update_question(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdateQuestionRequest>,
) -> Result<Json<QuestionResponse>, PluginError> {
    current.require_staff()?;
    if let Some(title) = &request.title {
        check_title(title)?;
    }
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (mut own, mut record) = open(db, &repository, &id).await?;
    let was = is_public(&record);
    let is = request.public.unwrap_or(was);
    let edits =
        request.title.is_some() || request.fields.is_some() || request.category_id.is_some();

    // First of all, as a private question can do without an answer. What someone writes
    // while hiding it also has to stay inside.
    let mut hidden = None;
    if was && !is {
        (record, _) = repository.transition_in(db, &actor, &id, ContentStatus::Draft).await?;
        hidden = Some(tell(repository.snapshot(&record)?, true, false));
    }
    let mut edited = None;
    if edits {
        let base = request.base.unwrap_or_default();
        let category_id = match request.category_id.as_deref() {
            Some(id) => choose(db, id).await?,
            None => own.category_id.clone(),
        };
        let moves = category_id != own.category_id;
        let mut unseen = vec![];
        if moves && base.options.is_some_and(|seen| seen != own.options_edit) {
            unseen.push(EditConflict {
                part: "options".to_string(),
                edit: options_edit(&own),
            });
        }
        let patch = ContentPatch {
            // Also there if only the category changes, so that the entry is as new as it is.
            title: Some(request.title.unwrap_or(record.title)),
            slug: None,
            remember_old_slug: false,
            old_slugs: None,
            fields: request.fields,
            fields_to_save: Default::default(),
            base: ContentBase {
                content: base.content,
                slug: None,
                media: None,
            },
        };
        let update = match repository.update_in(db, &actor, &id, patch).await {
            Ok(update) => Some(update.record),
            Err(ContentError::Conflict(others)) => {
                unseen.extend(others.into_iter().map(EditConflict::from));
                None
            }
            Err(error) => return Err(error.into()),
        };
        record = match update {
            Some(record) if unseen.is_empty() => record,
            _ => return Err(PluginError::edit_conflict(unseen)),
        };
        if moves {
            own.place = bottom(db, category_id.as_deref()).await?;
            own.category_id = category_id;
            own.options_edit += 1;
            own.options_edited_at = Some(chrono::Utc::now().into());
            own.options_edited_by = Some(actor.clone());
            own.clone().into_active_model().reset_all().update(db).await?;
        }
        edited = Some(tell(repository.snapshot(&record)?, was && is, was && is));
    }
    let mut shown = None;
    if !was && is {
        (record, _) = repository.transition_in(db, &actor, &id, ContentStatus::Published).await?;
        shown = Some(tell(repository.snapshot(&record)?, false, true));
    }
    let place = place_of(db, &own).await?;

    if let Some(content) = hidden {
        transaction.emit(&ContentUnpublished { actor: actor.clone(), content }).await?;
    }
    if let Some(content) = edited {
        transaction.emit(&ContentUpdated { actor: actor.clone(), content }).await?;
    }
    if let Some(content) = shown {
        transaction.emit(&ContentPublished { actor, content }).await?;
    }
    transaction.commit().await?;
    Ok(Json(QuestionResponse::new(own, record, place)))
}

/// Read a question in one of the other languages.
#[vespera::route(get, path = "/{id}/translations/{locale}", tags = ["faq"])]
pub async fn get_question_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
) -> Result<Json<QuestionTranslationResponse>, PluginError> {
    current.require_staff()?;
    Ok(Json(repository(db, images).translation(&id, &locale).await?.into()))
}

/// Write a question in one of the other languages.
#[vespera::route(put, path = "/{id}/translations/{locale}", tags = ["faq"])]
pub async fn save_question_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
    Json(request): Json<SaveQuestionTranslationRequest>,
) -> Result<Json<QuestionTranslationResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let input = TranslationInput {
        title: request.title,
        fields: request.fields,
        complete: request.complete,
        source_revision: request.source_revision,
        revision: request.revision,
    };
    let (translation, mut saved) = repository
        .save_translation_in(transaction.connection(), &current.sub, &id, &locale, input)
        .await?;
    saved.published = saved.published.map(|content| tell(content, true, true));
    transaction.emit(&saved).await?;
    transaction.commit().await?;
    Ok(Json(translation.into()))
}

/// Move a question one place up or down in its category.
#[vespera::route(post, path = "/{id}/move", tags = ["faq"])]
pub async fn move_question(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<MoveQuestionRequest>,
) -> Result<Json<MoveQuestionResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (own, record) = open(db, &repository, &id).await?;
    let mut questions = questions_in(db, own.category_id.as_deref()).await?;
    let from = questions.iter().position(|other| other.entry_id == id).unwrap_or_default();
    let Some(to) = neighbor(from, request.up, questions.len()) else {
        return Ok(Json(MoveQuestionResponse { moved: false }));
    };
    questions.swap(from, to);
    for (place, question) in (0..).zip(questions) {
        if question.place != place {
            let mut stored = question.into_active_model();
            stored.place = Set(place);
            stored.update(db).await?;
        }
    }
    let category = match &own.category_id {
        Some(id) => {
            let languages = ContentLanguages::load(db).await?;
            Some(called(&find_category(db, id).await?, &languages)?)
        }
        None => None,
    };
    let event = QuestionMoved {
        actor: current.sub,
        id,
        name: record.title.clone(),
        category,
        changes: moved(from, to),
    };
    transaction.emit(&event).await?;
    if is_public(&record) {
        // Visitors see the order as well.
        let content = tell(repository.snapshot(&record)?, true, true);
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(Json(MoveQuestionResponse { moved: true }))
}

/// Delete a question. It can come back from the trash as a private one.
#[vespera::route(delete, path = "/{id}", tags = ["faq"])]
pub async fn delete_question(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeleteQuestionResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (own, record) = open(db, &repository, &id).await?;
    let was = is_public(&record);
    let kept = serde_json::to_value(&own).map_err(unreadable)?;
    let record = repository.delete_in(db, trash, &current.sub, &id, kept).await?;
    own.delete(db).await?;
    let content = tell(repository.snapshot(&record)?, was, false);
    transaction.emit(&ContentDeleted { actor: current.sub, content }).await?;
    transaction.commit().await?;
    Ok(Json(DeleteQuestionResponse { deleted_id: id }))
}
