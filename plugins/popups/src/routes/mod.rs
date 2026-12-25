//! Popups, mounted at `/api/popups`. Everyone who works in the admin makes them.

pub mod public;

use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, ModelTrait,
    Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait, Set,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    moved, neighbor,
    yeollin_core::{
        entry_in, random_id, ContentCreated, ContentDeleted, ContentPublished, ContentQuery,
        ContentSeenChanged, ContentTranslation, ContentUnpublished, ContentUpdated, Images,
        LanguageState, TranslationInput,
    },
    Authorize, ContentBase, ContentError, ContentPatch, ContentRecord, ContentRepository,
    ContentStatus, CurrentUser, EditConflict, EventBus, NewContent, Period, PluginError,
    PluginResult, SettingsStore, Showing, Trash, DEFAULT_CONTENT_PAGE_SIZE,
};

use crate::{
    audit::PopupMoved,
    models::popups,
    popup::{all_popups, end, options_edit, period, repository, showing, Popup, PopupFields},
    response::PopupResponse,
    trash::unreadable,
    visibility::only,
    PopupsSettings, PLUGIN_NAME,
};

/// As many entries as [`ContentRepository::list`] answers at once.
const MAX_PAGE_SIZE: u64 = 100;

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListPopupsQuery {
    pub showing: Option<Showing>,
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListPopupsResponse {
    /// In the order in which visitors see them.
    pub popups: Vec<PopupResponse>,
    /// How the site shows them. Only administrators change it, in the settings.
    pub display: PopupsSettings,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePopupRequest {
    /// In the default language, like the fields.
    pub title: String,
    pub fields: PopupFields,
    /// Such as `2026-10-20`. Today when left out or empty.
    pub starts_on: Option<String>,
    /// Last day on the site. It stays when this is left out or empty.
    pub ends_on: Option<String>,
}

/// Revisions that were on screen. A part left out is not checked.
#[derive(Clone, Copy, Debug, Default, Deserialize, Schema)]
#[serde(default)]
pub struct PopupBase {
    pub content: Option<i32>,
    pub options: Option<i32>,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePopupRequest {
    /// In the default language, like the fields.
    pub title: Option<String>,
    pub fields: Option<PopupFields>,
    /// Empty for today.
    pub starts_on: Option<String>,
    /// Empty if it stays.
    pub ends_on: Option<String>,
    /// Saving fails with `EDIT_CONFLICT` if a part that it changes has a newer revision.
    pub base: Option<PopupBase>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct MovePopupRequest {
    /// Before the popup above it, or else behind the one below it.
    pub up: bool,
}

#[derive(Debug, Serialize, Schema)]
pub struct MovePopupResponse {
    /// False if it was at the end already.
    pub moved: bool,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeletePopupResponse {
    pub deleted_id: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PopupTranslationResponse {
    pub locale: String,
    pub state: LanguageState,
    /// Empty until someone writes the translation. The fields begin with the kind of the
    /// default language, and with its image and link if it has them.
    pub title: String,
    pub fields: PopupFields,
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

impl From<ContentTranslation<PopupFields>> for PopupTranslationResponse {
    fn from(translation: ContentTranslation<PopupFields>) -> Self {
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
pub struct SavePopupTranslationRequest {
    pub title: String,
    pub fields: PopupFields,
    /// Needs a title and a text. With an image instead of the text, it needs the
    /// description of the image if the site asks for one.
    pub complete: bool,
    /// `sourceRevision` of the translation that was on screen.
    pub source_revision: Option<i32>,
    /// `revision` of the translation that was on screen.
    pub revision: Option<i32>,
}

/// List the popups.
#[vespera::route(get, tags = ["popups"])]
pub async fn list_popups(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListPopupsQuery>,
) -> Result<Json<ListPopupsResponse>, PluginError> {
    current.require_staff()?;
    let display = SettingsStore::read_persisted(&db, PLUGIN_NAME).await?;
    let clock = Clock::read(&db).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(DEFAULT_CONTENT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let mut found = popups::Entity::find();
    if let Some(showing) = query.showing {
        found = found.filter(only(showing, clock.today()));
    }
    let found = found
        .order_by(popups::Column::Place, Order::Asc)
        .order_by(popups::Column::EntryId, Order::Asc)
        .paginate(&db, page_size);
    let total = found.num_items().await?;
    let found = found.fetch_page(page - 1).await?;
    let mut records = read_all(&repository(db.clone(), images), &found).await?;
    Ok(Json(ListPopupsResponse {
        popups: found
            .into_iter()
            // Nothing if someone has just deleted it.
            .filter_map(|own| {
                let record = records.remove(&own.entry_id)?;
                Some(PopupResponse::new(own, record, &clock))
            })
            .collect(),
        display,
        total,
        page,
        page_size,
    }))
}

/// The content of popups, by its ID.
async fn read_all(
    repository: &ContentRepository<PopupFields>,
    popups: &[popups::Model],
) -> PluginResult<HashMap<String, ContentRecord<PopupFields>>> {
    let mut records = HashMap::new();
    for some in popups.chunks(MAX_PAGE_SIZE as usize) {
        let ids = popups::Entity::find()
            .select_only()
            .column(popups::Column::EntryId)
            .filter(popups::Column::EntryId.is_in(some.iter().map(|own| &own.entry_id)))
            .into_query();
        let found = repository
            .list(ContentQuery {
                page: 1,
                page_size: MAX_PAGE_SIZE,
                only: vec![entry_in(ids)],
                ..ContentQuery::default()
            })
            .await?;
        records.extend(found.entries.into_iter().map(|record| (record.id.clone(), record)));
    }
    Ok(records)
}

/// Make a popup, for the top of the list. Visitors see it from its first day.
#[vespera::route(post, tags = ["popups"])]
pub async fn create_popup(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreatePopupRequest>,
) -> Result<Json<PopupResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    transaction.expect_new("popups", &actor).await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (starts_on, ends_on) = (request.starts_on.as_deref(), request.ends_on.as_deref());
    let Period { starts_on, ends_on } = Period::change(None, starts_on, ends_on, clock.today())?;
    let input = NewContent {
        title: request.title,
        // Nobody sees it. Sites ask for all popups at once.
        slug: random_id(),
        fields: request.fields.tidy(),
    };
    let record = repository.create_in(db, &actor, input).await?;
    let own = popups::ActiveModel {
        entry_id: Set(record.id.clone()),
        place: Set(end(db, true).await?),
        starts_on: Set(starts_on),
        ends_on: Set(ends_on),
        seen: Set(false),
        options_edit: Set(0),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let mut popup = Popup { own };
    let record = popup.publish(db, &repository, &clock, &actor).await?;
    let content = popup.tell(repository.snapshot(&record)?, false);
    transaction.made("popups", &actor, &record.id).await?;
    transaction.emit(&ContentCreated { actor, content }).await?;
    if showing(&popup.own, &clock) == Showing::Shown {
        let content = popup.tell(repository.snapshot(&record)?, true);
        popup.save(transaction.connection()).await?;
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(Json(PopupResponse::new(popup.own, record, &clock)))
}

/// Read a popup.
#[vespera::route(get, path = "/{id}", tags = ["popups"])]
pub async fn get_popup(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PopupResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db.clone(), images);
    let transaction = db.begin().await?;
    let clock = Clock::read(&transaction).await?;
    let (popup, record) = Popup::open(&transaction, &repository, &id).await?;
    Ok(Json(PopupResponse::new(popup.own, record, &clock)))
}

/// Change a popup in the default language, and the days that every language shares.
///
/// Visitors see it at once if it is on the site. One that someone has stopped stays away
/// from it.
#[vespera::route(put, path = "/{id}", tags = ["popups"])]
pub async fn update_popup(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdatePopupRequest>,
) -> Result<Json<PopupResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut popup, before) = Popup::open(db, &repository, &id).await?;
    let base = request.base.unwrap_or_default();
    let days = period(&popup.own);
    let wanted = Period::change(
        Some(days),
        request.starts_on.as_deref(),
        request.ends_on.as_deref(),
        clock.today(),
    )?;
    let chosen = wanted != days;
    let mut unseen = vec![];
    if chosen && base.options.is_some_and(|seen| seen != popup.own.options_edit) {
        unseen.push(EditConflict {
            part: "options".to_string(),
            edit: options_edit(&popup.own),
        });
    }
    let patch = ContentPatch {
        // Also there if only the days change, so that the entry is as new as they are.
        title: Some(request.title.unwrap_or(before.title)),
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: request.fields.map(PopupFields::tidy),
        fields_to_save: Default::default(),
        base: ContentBase {
            content: base.content,
            slug: None,
            media: None,
        },
    };
    let record = match repository.update_in(db, &actor, &id, patch).await {
        Ok(update) => Some(update.record),
        Err(ContentError::Conflict(others)) => {
            unseen.extend(others.into_iter().map(EditConflict::from));
            None
        }
        Err(error) => return Err(error.into()),
    };
    let Some(mut record) = record.filter(|_| unseen.is_empty()) else {
        return Err(PluginError::edit_conflict(unseen));
    };
    // Also while it is stopped. Popups have no drafts.
    repository.check_complete(db, &id).await?;

    let was = showing(&popup.own, &clock);
    if chosen {
        popup.own.starts_on = wanted.starts_on;
        popup.own.ends_on = wanted.ends_on;
        popup.own.options_edit += 1;
        popup.own.options_edited_at = Some(clock.now.into());
        popup.own.options_edited_by = Some(actor.clone());
    }
    let is = showing(&popup.own, &clock);
    let starts_elsewhere = wanted.starts_on != days.starts_on;
    if starts_elsewhere && (was == Showing::Planned || is == Showing::Planned) {
        record = popup.publish(db, &repository, &clock, &actor).await?;
    }
    let content = popup.tell(repository.snapshot(&record)?, is == Showing::Shown);
    popup.save(db).await?;
    transaction.emit(&ContentUpdated { actor, content }).await?;
    transaction.commit().await?;
    Ok(Json(PopupResponse::new(popup.own, record, &clock)))
}

/// Read a popup in one of the other languages.
#[vespera::route(get, path = "/{id}/translations/{locale}", tags = ["popups"])]
pub async fn get_popup_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
) -> Result<Json<PopupTranslationResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut translation = repository.translation(&id, &locale).await?;
    if translation.revision == 0 {
        translation.fields = repository.get(&id).await?.fields.into_translation();
    }
    Ok(Json(translation.into()))
}

/// Write a popup in one of the other languages.
#[vespera::route(put, path = "/{id}/translations/{locale}", tags = ["popups"])]
pub async fn save_popup_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
    Json(request): Json<SavePopupTranslationRequest>,
) -> Result<Json<PopupTranslationResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut popup, _) = Popup::open(db, &repository, &id).await?;
    let input = TranslationInput {
        title: request.title,
        fields: request.fields.tidy(),
        complete: request.complete,
        source_revision: request.source_revision,
        revision: request.revision,
    };
    let (translation, mut saved) =
        repository.save_translation_in(db, &current.sub, &id, &locale, input).await?;
    let is_shown = showing(&popup.own, &clock) == Showing::Shown;
    saved.published = saved
        .published
        .filter(|_| is_shown)
        .map(|content| popup.tell(content, true));
    popup.save(db).await?;
    transaction.emit(&saved).await?;
    transaction.commit().await?;
    Ok(Json(translation.into()))
}

/// Take a popup off the site at once. It keeps its days, and stays away until someone
/// shows it again.
#[vespera::route(post, path = "/{id}/stop", tags = ["popups"])]
pub async fn stop_popup(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PopupResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut popup, record) = Popup::open(db, &repository, &id).await?;
    if popup.own.stopped_at.is_some() {
        return Ok(Json(PopupResponse::new(popup.own, record, &clock)));
    }
    if showing(&popup.own, &clock) != Showing::Shown {
        return Err(PluginError::conflict("The popup is not on the site").with_code("NOT_SHOWN"));
    }
    popup.own.stopped_at = Some(clock.now.into());
    popup.own.stopped_by = Some(actor.clone());
    let (record, _) = repository.transition_in(db, &actor, &id, ContentStatus::Draft).await?;
    let content = popup.tell(repository.snapshot(&record)?, false);
    popup.save(db).await?;
    transaction.emit(&ContentUnpublished { actor, content }).await?;
    transaction.commit().await?;
    Ok(Json(PopupResponse::new(popup.own, record, &clock)))
}

/// Show a popup again that someone has stopped, on the days that it has.
#[vespera::route(post, path = "/{id}/show", tags = ["popups"])]
pub async fn show_popup(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PopupResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut popup, record) = Popup::open(db, &repository, &id).await?;
    if popup.own.stopped_at.is_none() {
        return Ok(Json(PopupResponse::new(popup.own, record, &clock)));
    }
    if period(&popup.own).is_over(clock.today()) {
        return Err(PluginError::conflict("The last day of the popup is over")
            .with_code("PERIOD_OVER"));
    }
    popup.own.stopped_at = None;
    popup.own.stopped_by = None;
    popup.own.restored = false;
    let record = popup.publish(db, &repository, &clock, &actor).await?;
    let seen = showing(&popup.own, &clock) == Showing::Shown;
    let content = popup.tell(repository.snapshot(&record)?, seen);
    popup.save(db).await?;
    transaction.emit(&ContentPublished { actor, content }).await?;
    transaction.commit().await?;
    Ok(Json(PopupResponse::new(popup.own, record, &clock)))
}

/// Move a popup one place up or down.
#[vespera::route(post, path = "/{id}/move", tags = ["popups"])]
pub async fn move_popup(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<MovePopupRequest>,
) -> Result<Json<MovePopupResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut popup, record) = Popup::open(db, &repository, &id).await?;
    let mut popups = all_popups(db).await?;
    let from = popups.iter().position(|own| own.entry_id == id).unwrap_or_default();
    let Some(to) = neighbor(from, request.up, popups.len()) else {
        return Ok(Json(MovePopupResponse { moved: false }));
    };
    popups.swap(from, to);
    for (place, own) in (0..).zip(popups) {
        if own.entry_id == id {
            popup.own.place = place;
        }
        if own.place != place {
            let mut stored = own.into_active_model();
            stored.place = Set(place);
            stored.update(db).await?;
        }
    }
    let event = PopupMoved {
        actor: current.sub,
        id,
        name: record.title.clone(),
        changes: moved(from, to),
    };
    transaction.emit(&event).await?;
    if showing(&popup.own, &clock) == Showing::Shown {
        // Visitors see the order as well.
        let content = popup.tell(repository.snapshot(&record)?, true);
        popup.save(transaction.connection()).await?;
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(Json(MovePopupResponse { moved: true }))
}

/// Delete a popup. It can come back from the trash, but not on the site by itself.
#[vespera::route(delete, path = "/{id}", tags = ["popups"])]
pub async fn delete_popup(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeletePopupResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (mut popup, _) = Popup::open(db, &repository, &id).await?;
    let own = serde_json::to_value(&popup.own).map_err(unreadable)?;
    let record = repository.delete_in(db, trash, &current.sub, &id, own).await?;
    popup.own.clone().delete(db).await?;
    let content = popup.tell(repository.snapshot(&record)?, false);
    transaction.emit(&ContentDeleted { actor: current.sub, content }).await?;
    transaction.commit().await?;
    Ok(Json(DeletePopupResponse { deleted_id: id }))
}
