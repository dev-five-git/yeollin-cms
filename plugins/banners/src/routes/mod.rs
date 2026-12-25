//! Banners, mounted at `/api/banners`. Everyone who works in the admin makes them.

pub mod positions;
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
    PluginResult, Showing, Trash, DEFAULT_CONTENT_PAGE_SIZE,
};

use crate::{
    audit::BannerMoved,
    banner::{options_edit, period, repository, showing, Banner, BannerFields},
    models::banners,
    position::{banners_in, find_position, top},
    response::BannerResponse,
    trash::unreadable,
    visibility::only,
};

/// As many entries as [`ContentRepository::list`] answers at once.
const MAX_PAGE_SIZE: u64 = 100;

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListBannersQuery {
    /// ID of the position.
    pub position: String,
    pub showing: Option<Showing>,
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListBannersResponse {
    /// In the order in which visitors see them.
    pub banners: Vec<BannerResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreateBannerRequest {
    pub name: String,
    /// ID of the position.
    pub position_id: String,
    /// In the default language.
    pub fields: BannerFields,
    /// Such as `2026-10-20`. Today when left out or empty.
    pub starts_on: Option<String>,
    /// Last day on the site. It stays when this is left out or empty.
    pub ends_on: Option<String>,
}

/// Revisions that were on screen. A part left out is not checked.
#[derive(Clone, Copy, Debug, Default, Deserialize, Schema)]
#[serde(default)]
pub struct BannerBase {
    pub content: Option<i32>,
    pub options: Option<i32>,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBannerRequest {
    pub name: Option<String>,
    /// In the default language.
    pub fields: Option<BannerFields>,
    /// It goes to the top of another position.
    pub position_id: Option<String>,
    /// Empty for today.
    pub starts_on: Option<String>,
    /// Empty if it stays.
    pub ends_on: Option<String>,
    /// Saving fails with `EDIT_CONFLICT` if a part that it changes has a newer revision.
    pub base: Option<BannerBase>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct MoveBannerRequest {
    /// Before the banner above it, or else behind the one below it.
    pub up: bool,
}

#[derive(Debug, Serialize, Schema)]
pub struct MoveBannerResponse {
    /// False if it was at the end already.
    pub moved: bool,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteBannerResponse {
    pub deleted_id: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct BannerTranslationResponse {
    pub locale: String,
    pub state: LanguageState,
    /// Those of the default language without their description until someone writes the
    /// translation.
    pub fields: BannerFields,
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

impl From<ContentTranslation<BannerFields>> for BannerTranslationResponse {
    fn from(translation: ContentTranslation<BannerFields>) -> Self {
        Self {
            locale: translation.locale,
            state: translation.state,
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
pub struct SaveBannerTranslationRequest {
    pub fields: BannerFields,
    /// Needs an image, and its description if the site asks for one.
    pub complete: bool,
    /// `sourceRevision` of the translation that was on screen.
    pub source_revision: Option<i32>,
    /// `revision` of the translation that was on screen.
    pub revision: Option<i32>,
}

/// List the banners of a position.
#[vespera::route(get, tags = ["banners"])]
pub async fn list_banners(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListBannersQuery>,
) -> Result<Json<ListBannersResponse>, PluginError> {
    current.require_staff()?;
    let position = find_position(&db, &query.position).await?;
    let clock = Clock::read(&db).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(DEFAULT_CONTENT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let mut found = banners::Entity::find().filter(banners::Column::PositionId.eq(position.id));
    if let Some(showing) = query.showing {
        found = found.filter(only(showing, clock.today()));
    }
    let found = found
        .order_by(banners::Column::Place, Order::Asc)
        .order_by(banners::Column::EntryId, Order::Asc)
        .paginate(&db, page_size);
    let total = found.num_items().await?;
    let found = found.fetch_page(page - 1).await?;
    let mut records = read_all(&repository(db.clone(), images), &found).await?;
    Ok(Json(ListBannersResponse {
        banners: found
            .into_iter()
            // Nothing if someone has just deleted it.
            .filter_map(|own| {
                let record = records.remove(&own.entry_id)?;
                Some(BannerResponse::new(own, record, &clock))
            })
            .collect(),
        total,
        page,
        page_size,
    }))
}

/// The content of banners, by its ID.
async fn read_all(
    repository: &ContentRepository<BannerFields>,
    banners: &[banners::Model],
) -> PluginResult<HashMap<String, ContentRecord<BannerFields>>> {
    let mut records = HashMap::new();
    for some in banners.chunks(MAX_PAGE_SIZE as usize) {
        let ids = banners::Entity::find()
            .select_only()
            .column(banners::Column::EntryId)
            .filter(banners::Column::EntryId.is_in(some.iter().map(|own| &own.entry_id)))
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

/// Make a banner, for the top of its position. Visitors see it from its first day.
#[vespera::route(post, tags = ["banners"])]
pub async fn create_banner(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreateBannerRequest>,
) -> Result<Json<BannerResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    transaction.expect_new("banners", &actor).await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let position = find_position(db, &request.position_id).await?;
    let (starts_on, ends_on) = (request.starts_on.as_deref(), request.ends_on.as_deref());
    let Period { starts_on, ends_on } = Period::change(None, starts_on, ends_on, clock.today())?;
    let input = NewContent {
        title: request.name,
        // Nobody sees it. Sites ask for the position.
        slug: random_id(),
        fields: request.fields,
    };
    let record = repository.create_in(db, &actor, input).await?;
    let own = banners::ActiveModel {
        entry_id: Set(record.id.clone()),
        position_id: Set(position.id.clone()),
        place: Set(top(db, &position.id).await?),
        starts_on: Set(starts_on),
        ends_on: Set(ends_on),
        seen: Set(false),
        options_edit: Set(0),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let mut banner = Banner { own, position };
    let record = banner.publish(db, &repository, &clock, &actor).await?;
    let content = banner.tell(repository.snapshot(&record)?, false);
    transaction.made("banners", &actor, &record.id).await?;
    transaction.emit(&ContentCreated { actor, content }).await?;
    if showing(&banner.own, &clock) == Showing::Shown {
        let content = banner.tell(repository.snapshot(&record)?, true);
        banner.save(transaction.connection()).await?;
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(Json(BannerResponse::new(banner.own, record, &clock)))
}

/// Read a banner.
#[vespera::route(get, path = "/{id}", tags = ["banners"])]
pub async fn get_banner(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<BannerResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db.clone(), images);
    let transaction = db.begin().await?;
    let clock = Clock::read(&transaction).await?;
    let (banner, record) = Banner::open(&transaction, &repository, &id).await?;
    Ok(Json(BannerResponse::new(banner.own, record, &clock)))
}

/// Change a banner in the default language, and what every language shares.
///
/// Visitors see it at once if it is on the site. One that someone has stopped stays away
/// from it.
#[vespera::route(put, path = "/{id}", tags = ["banners"])]
pub async fn update_banner(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdateBannerRequest>,
) -> Result<Json<BannerResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut banner, before) = Banner::open(db, &repository, &id).await?;
    let base = request.base.unwrap_or_default();
    let days = period(&banner.own);
    let wanted = Period::change(
        Some(days),
        request.starts_on.as_deref(),
        request.ends_on.as_deref(),
        clock.today(),
    )?;
    let position = match &request.position_id {
        Some(id) if *id != banner.position.id => Some(find_position(db, id).await?),
        _ => None,
    };
    let chosen = wanted != days || position.is_some();
    let mut unseen = vec![];
    if chosen && base.options.is_some_and(|seen| seen != banner.own.options_edit) {
        unseen.push(EditConflict {
            part: "options".to_string(),
            edit: options_edit(&banner.own),
        });
    }
    let patch = ContentPatch {
        // Also there if only the days change, so that the entry is as new as they are.
        title: Some(request.name.unwrap_or(before.title)),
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
    // Also while it is stopped. Banners have no drafts.
    repository.check_complete(db, &id).await?;

    let was = showing(&banner.own, &clock);
    let mut left = None;
    if chosen {
        if let Some(position) = position {
            banner.own.place = top(db, &position.id).await?;
            banner.own.position_id.clone_from(&position.id);
            left = Some(std::mem::replace(&mut banner.position, position).slug);
        }
        banner.own.starts_on = wanted.starts_on;
        banner.own.ends_on = wanted.ends_on;
        banner.own.options_edit += 1;
        banner.own.options_edited_at = Some(clock.now.into());
        banner.own.options_edited_by = Some(actor.clone());
    }
    let is = showing(&banner.own, &clock);
    let starts_elsewhere = wanted.starts_on != days.starts_on;
    if starts_elsewhere && (was == Showing::Planned || is == Showing::Planned) {
        record = banner.publish(db, &repository, &clock, &actor).await?;
    }
    let mut content = banner.tell(repository.snapshot(&record)?, is == Showing::Shown);
    // A site that only reads the new position again would go on to show it in the other.
    if let (Some(left), Some(own)) = (left, content.own.as_mut().filter(|own| own.seen_before)) {
        own.address.insert("previousPosition".to_string(), left.into());
    }
    banner.save(db).await?;
    transaction.emit(&ContentUpdated { actor, content }).await?;
    transaction.commit().await?;
    Ok(Json(BannerResponse::new(banner.own, record, &clock)))
}

/// Read a banner in one of the other languages.
#[vespera::route(get, path = "/{id}/translations/{locale}", tags = ["banners"])]
pub async fn get_banner_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
) -> Result<Json<BannerTranslationResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut translation = repository.translation(&id, &locale).await?;
    if translation.revision == 0 {
        // Most languages share the images and the link. Their description needs words.
        translation.fields = BannerFields {
            alt: String::new(),
            ..repository.get(&id).await?.fields
        };
    }
    Ok(Json(translation.into()))
}

/// Write a banner in one of the other languages.
#[vespera::route(put, path = "/{id}/translations/{locale}", tags = ["banners"])]
pub async fn save_banner_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
    Json(request): Json<SaveBannerTranslationRequest>,
) -> Result<Json<BannerTranslationResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut banner, _) = Banner::open(db, &repository, &id).await?;
    let input = TranslationInput {
        // Every language has the name of the banner.
        title: String::new(),
        fields: request.fields,
        complete: request.complete,
        source_revision: request.source_revision,
        revision: request.revision,
    };
    let (translation, mut saved) =
        repository.save_translation_in(db, &current.sub, &id, &locale, input).await?;
    let is_shown = showing(&banner.own, &clock) == Showing::Shown;
    saved.published = saved
        .published
        .filter(|_| is_shown)
        .map(|content| banner.tell(content, true));
    banner.save(db).await?;
    transaction.emit(&saved).await?;
    transaction.commit().await?;
    Ok(Json(translation.into()))
}

/// Take a banner off the site at once. It keeps its days, and stays away until someone
/// shows it again.
#[vespera::route(post, path = "/{id}/stop", tags = ["banners"])]
pub async fn stop_banner(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<BannerResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut banner, record) = Banner::open(db, &repository, &id).await?;
    if banner.own.stopped_at.is_some() {
        return Ok(Json(BannerResponse::new(banner.own, record, &clock)));
    }
    if showing(&banner.own, &clock) != Showing::Shown {
        return Err(PluginError::conflict("The banner is not on the site").with_code("NOT_SHOWN"));
    }
    banner.own.stopped_at = Some(clock.now.into());
    banner.own.stopped_by = Some(actor.clone());
    let (record, _) = repository.transition_in(db, &actor, &id, ContentStatus::Draft).await?;
    let content = banner.tell(repository.snapshot(&record)?, false);
    banner.save(db).await?;
    transaction.emit(&ContentUnpublished { actor, content }).await?;
    transaction.commit().await?;
    Ok(Json(BannerResponse::new(banner.own, record, &clock)))
}

/// Show a banner again that someone has stopped, on the days that it has.
#[vespera::route(post, path = "/{id}/show", tags = ["banners"])]
pub async fn show_banner(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<BannerResponse>, PluginError> {
    current.require_staff()?;
    let actor = current.sub;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut banner, record) = Banner::open(db, &repository, &id).await?;
    if banner.own.stopped_at.is_none() {
        return Ok(Json(BannerResponse::new(banner.own, record, &clock)));
    }
    if period(&banner.own).is_over(clock.today()) {
        return Err(PluginError::conflict("The last day of the banner is over")
            .with_code("PERIOD_OVER"));
    }
    banner.own.stopped_at = None;
    banner.own.stopped_by = None;
    banner.own.restored = false;
    let record = banner.publish(db, &repository, &clock, &actor).await?;
    let seen = showing(&banner.own, &clock) == Showing::Shown;
    let content = banner.tell(repository.snapshot(&record)?, seen);
    banner.save(db).await?;
    transaction.emit(&ContentPublished { actor, content }).await?;
    transaction.commit().await?;
    Ok(Json(BannerResponse::new(banner.own, record, &clock)))
}

/// Move a banner one place up or down in its position.
#[vespera::route(post, path = "/{id}/move", tags = ["banners"])]
pub async fn move_banner(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<MoveBannerRequest>,
) -> Result<Json<MoveBannerResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let (mut banner, record) = Banner::open(db, &repository, &id).await?;
    let mut banners = banners_in(db, &banner.position.id).await?;
    let from = banners.iter().position(|own| own.entry_id == id).unwrap_or_default();
    let Some(to) = neighbor(from, request.up, banners.len()) else {
        return Ok(Json(MoveBannerResponse { moved: false }));
    };
    banners.swap(from, to);
    for (place, own) in (0..).zip(banners) {
        if own.entry_id == id {
            banner.own.place = place;
        }
        if own.place != place {
            let mut stored = own.into_active_model();
            stored.place = Set(place);
            stored.update(db).await?;
        }
    }
    let event = BannerMoved {
        actor: current.sub,
        id,
        name: record.title.clone(),
        position: banner.position.name.clone(),
        changes: moved(from, to),
    };
    transaction.emit(&event).await?;
    if showing(&banner.own, &clock) == Showing::Shown {
        // Visitors see the order as well.
        let content = banner.tell(repository.snapshot(&record)?, true);
        banner.save(transaction.connection()).await?;
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(Json(MoveBannerResponse { moved: true }))
}

/// Delete a banner. It can come back from the trash, but not on the site by itself.
#[vespera::route(delete, path = "/{id}", tags = ["banners"])]
pub async fn delete_banner(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeleteBannerResponse>, PluginError> {
    current.require_staff()?;
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (mut banner, _) = Banner::open(db, &repository, &id).await?;
    let own = serde_json::to_value(&banner.own).map_err(unreadable)?;
    let record = repository.delete_in(db, trash, &current.sub, &id, own).await?;
    banner.own.clone().delete(db).await?;
    let content = banner.tell(repository.snapshot(&record)?, false);
    transaction.emit(&ContentDeleted { actor: current.sub, content }).await?;
    transaction.commit().await?;
    Ok(Json(DeleteBannerResponse { deleted_id: id }))
}
