//! Positions, mounted at `/api/banners/positions`. Only administrators change them.

use std::collections::HashSet;

use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, ModelTrait,
    PaginatorTrait, QueryFilter, Set,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    moved, neighbor,
    yeollin_core::{normalize_slug, random_id, ContentQuery, Images},
    Authorize, ContentError, ContentRepository, CurrentUser, EventBus, PluginError, PluginResult,
    SettingChange,
};

use super::MAX_PAGE_SIZE;
use crate::{
    audit::{PositionChanged, PositionCreated, PositionDeleted},
    banner::{repository, BannerFields},
    models::{banners, positions},
    position::{all_positions, find_position, Counts},
};

const MAX_NAME_LETTERS: usize = 100;

#[derive(Debug, Deserialize, Schema)]
pub struct ListPositionsQuery {
    /// Language. Only positions with a banner that is not finished in it, or no longer up
    /// to date.
    pub incomplete: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct ListPositionsResponse {
    /// In the order of the tabs.
    pub positions: Vec<PositionResponse>,
}

impl ListPositionsResponse {
    fn new(positions: Vec<positions::Model>, counts: &Counts) -> Self {
        Self {
            positions: positions
                .into_iter()
                .map(|position| PositionResponse::new(position, counts))
                .collect(),
        }
    }
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PositionResponse {
    pub id: String,
    /// What sites ask for. It never changes.
    pub slug: String,
    pub name: String,
    pub banners: u64,
    /// Banners in the trash, which come back to this position.
    pub in_trash: u64,
}

impl PositionResponse {
    fn new(position: positions::Model, counts: &Counts) -> Self {
        Self {
            banners: counts.banners.get(&position.id).copied().unwrap_or_default(),
            in_trash: counts.in_trash.get(&position.id).copied().unwrap_or_default(),
            id: position.id,
            slug: position.slug,
            name: position.name,
        }
    }
}

#[derive(Debug, Deserialize, Schema)]
pub struct CreatePositionRequest {
    pub name: String,
    /// What sites ask for, such as `main-top`.
    pub slug: String,
}

#[derive(Debug, Deserialize, Schema)]
pub struct RenamePositionRequest {
    pub name: String,
}

#[derive(Debug, Deserialize, Schema)]
pub struct MovePositionRequest {
    /// Before the position above it, or else behind the one below it.
    pub up: bool,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeletePositionResponse {
    pub deleted_id: String,
}

fn read_name(name: &str) -> PluginResult<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(PluginError::bad_request("A position needs a name").with_code("NAME_REQUIRED"));
    }
    if name.chars().count() > MAX_NAME_LETTERS {
        return Err(PluginError::bad_request(format!(
            "A name has at most {MAX_NAME_LETTERS} letters"
        ))
        .with_code("NAME_TOO_LONG"));
    }
    Ok(name)
}

/// List the positions.
#[vespera::route(get, tags = ["banners"])]
pub async fn list_positions(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListPositionsQuery>,
) -> Result<Json<ListPositionsResponse>, PluginError> {
    current.require_staff()?;
    let counts = Counts::load(&db).await?;
    let mut positions = all_positions(&db).await?;
    if let Some(language) = query.incomplete {
        let unfinished = unfinished(&db, &repository(db.clone(), images), &language).await?;
        positions.retain(|position| unfinished.contains(&position.id));
    }
    Ok(Json(ListPositionsResponse::new(positions, &counts)))
}

/// IDs of the positions with a banner that is not finished in the language.
async fn unfinished(
    db: &DatabaseConnection,
    repository: &ContentRepository<BannerFields>,
    language: &str,
) -> PluginResult<HashSet<String>> {
    let mut entries = HashSet::new();
    for page in 1.. {
        let found = repository
            .list(ContentQuery {
                page,
                page_size: MAX_PAGE_SIZE,
                incomplete: Some(language.to_string()),
                ..ContentQuery::default()
            })
            .await?;
        entries.extend(found.entries.into_iter().map(|entry| entry.id));
        if page * MAX_PAGE_SIZE >= found.total {
            break;
        }
    }
    let banners = banners::Entity::find().all(db).await?.into_iter();
    Ok(banners
        .filter(|own| entries.contains(&own.entry_id))
        .map(|own| own.position_id)
        .collect())
}

/// Make a position, behind the others.
#[vespera::route(post, tags = ["banners"])]
pub async fn create_position(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreatePositionRequest>,
) -> Result<Json<PositionResponse>, PluginError> {
    current.require_role("admin")?;
    let name = read_name(&request.name)?;
    let slug = normalize_slug(&request.slug)?;
    let mut transaction = events.begin().await?;
    transaction.expect_new("banners/positions", &current.sub).await?;
    let db = transaction.connection();
    let taken = positions::Entity::find().filter(positions::Column::Slug.eq(&slug));
    if taken.count(db).await? > 0 {
        return Err(ContentError::DuplicateSlug(slug).into());
    }
    let last = all_positions(db).await?.last().map(|position| position.place);
    let position = positions::ActiveModel {
        id: Set(random_id()),
        slug: Set(slug.clone()),
        name: Set(name.clone()),
        place: Set(last.map_or(0, |place| place + 1)),
    }
    .insert(db)
    .await?;
    let id = position.id.clone();
    transaction.made("banners/positions", &current.sub, &id).await?;
    transaction.emit(&PositionCreated { actor: current.sub, id, name, slug }).await?;
    transaction.commit().await?;
    Ok(Json(PositionResponse::new(position, &Counts::default())))
}

/// Call a position something else. Sites go on to ask for the same slug.
#[vespera::route(patch, path = "/{id}", tags = ["banners"])]
pub async fn rename_position(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<RenamePositionRequest>,
) -> Result<Json<PositionResponse>, PluginError> {
    current.require_role("admin")?;
    let name = read_name(&request.name)?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let counts = Counts::load(db).await?;
    let before = find_position(db, &id).await?;
    if before.name == name {
        return Ok(Json(PositionResponse::new(before, &counts)));
    }
    let mut stored = before.clone().into_active_model();
    stored.name = Set(name.clone());
    let position = stored.update(db).await?;
    let changes = vec![SettingChange {
        key: "name".to_string(),
        before: before.name.into(),
        after: name.clone().into(),
    }];
    transaction.emit(&PositionChanged { actor: current.sub, id, name, changes }).await?;
    transaction.commit().await?;
    Ok(Json(PositionResponse::new(position, &counts)))
}

/// Move a position one place up or down.
#[vespera::route(post, path = "/{id}/move", tags = ["banners"])]
pub async fn move_position(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<MovePositionRequest>,
) -> Result<Json<ListPositionsResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let counts = Counts::load(db).await?;
    let name = find_position(db, &id).await?.name;
    let mut positions = all_positions(db).await?;
    let from = positions.iter().position(|position| position.id == id).unwrap_or_default();
    let Some(to) = neighbor(from, request.up, positions.len()) else {
        return Ok(Json(ListPositionsResponse::new(positions, &counts)));
    };
    positions.swap(from, to);
    for (place, position) in (0..).zip(&mut positions) {
        if position.place != place {
            position.place = place;
            let mut stored = position.clone().into_active_model();
            stored.place = Set(place);
            stored.update(db).await?;
        }
    }
    let changes = moved(from, to);
    transaction.emit(&PositionChanged { actor: current.sub, id, name, changes }).await?;
    transaction.commit().await?;
    Ok(Json(ListPositionsResponse::new(positions, &counts)))
}

/// Delete a position without a banner, also in the trash. One position always stays.
#[vespera::route(delete, path = "/{id}", tags = ["banners"])]
pub async fn delete_position(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeletePositionResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let position = find_position(db, &id).await?;
    let counts = Counts::load(db).await?;
    if counts.banners.contains_key(&id) || counts.in_trash.contains_key(&id) {
        return Err(PluginError::conflict("The position has banners, or the trash has some of it")
            .with_code("POSITION_IN_USE"));
    }
    if positions::Entity::find().count(db).await? == 1 {
        return Err(PluginError::conflict("Banners need at least one position")
            .with_code("LAST_POSITION"));
    }
    let positions::Model { name, slug, .. } = position.clone();
    position.delete(db).await?;
    transaction
        .emit(&PositionDeleted { actor: current.sub, id: id.clone(), name, slug })
        .await?;
    transaction.commit().await?;
    Ok(Json(DeletePositionResponse { deleted_id: id }))
}
