//! Boards, mounted at `/api/boards`. Everyone who works in the admin reads them,
//! because the menu and the editor of posts need them. Administrators change them.

pub mod attachments;
pub mod posts;
pub mod public;
pub mod reviews;

use std::{
    collections::{BTreeMap, HashMap},
    ops::RangeInclusive,
};

use axum::{extract::Path, Extension, Json};
use sea_orm::{ActiveModelTrait, DatabaseConnection, IntoActiveModel, Set};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{normalize_slug, random_id, ContentLanguages, Images},
    Authorize, CurrentUser, EventBus, PluginError, PluginResult, RuntimeStorage, SettingChange,
    Trash,
};

use crate::{
    attachments::remove_files,
    audit::{configured, BoardChanged, BoardCreated, BoardDeleted},
    board::{last_position, Board},
    models::{boards, categories},
    names::{self, unreadable},
    post::{copies, forget_categories, repository, Counts},
    review,
    trash::{discard_posts, discarded},
    visibility::tell_changes,
};

/// Megabytes. The most is what the media library takes at most.
const ATTACHMENT_LIMITS: RangeInclusive<i32> = 1..=50;

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct BoardResponse {
    pub id: String,
    pub slug: String,
    /// Slugs that it had before, the latest first.
    pub old_slugs: Vec<OldBoardSlug>,
    /// By language. Those that nobody has written yet are missing.
    pub names: BTreeMap<String, String>,
    pub in_menu: bool,
    /// Whether the public API has it.
    pub public: bool,
    pub categories_enabled: bool,
    pub categories: Vec<CategoryResponse>,
    pub attachments_enabled: bool,
    /// Largest file in megabytes, from 1 to 50.
    pub attachment_max_mb: i32,
    pub pinning_enabled: bool,
    pub periods_enabled: bool,
    pub approval_enabled: bool,
    pub posts: u64,
    /// Those that visitors can see.
    pub published_posts: u64,
    /// Those that wait for an approval, or were rejected.
    pub review_posts: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct OldBoardSlug {
    pub slug: String,
    pub used_until: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
pub struct CategoryResponse {
    pub id: String,
    /// By language.
    pub names: BTreeMap<String, String>,
    /// How many posts have it.
    pub posts: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Schema)]
#[serde(default)]
pub struct NewCategory {
    /// What `categoryOrder` calls it, as it has no ID yet.
    pub key: String,
    /// By language. It needs one in the default language.
    pub names: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct ListBoardsResponse {
    /// In the order of the menu.
    pub boards: Vec<BoardResponse>,
}

/// What someone chose for a board. What is left out stays as it is, or as new boards
/// have it.
#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default)]
pub struct SaveBoardRequest {
    /// A new board needs one.
    pub slug: Option<String>,
    /// Let the public API tell who asks for the slug before where the board went.
    pub remember_old_slug: bool,
    pub remove_old_slugs: Vec<String>,
    /// Only the languages that changed. An empty name is removed. A new board needs
    /// one in the default language.
    pub names: BTreeMap<String, String>,
    pub in_menu: Option<bool>,
    pub public: Option<bool>,
    pub categories_enabled: Option<bool>,
    /// For the end of the list, unless `categoryOrder` has them.
    pub add_categories: Vec<NewCategory>,
    /// Changed names by language, by the ID of the category.
    pub rename_categories: BTreeMap<String, BTreeMap<String, String>>,
    /// IDs.
    pub remove_categories: Vec<String>,
    /// IDs, and keys of new ones, if someone moved any. Categories that it does not
    /// have stay behind the others.
    pub category_order: Vec<String>,
    pub attachments_enabled: Option<bool>,
    /// From 1 to 50.
    pub attachment_max_mb: Option<i32>,
    pub pinning_enabled: Option<bool>,
    pub periods_enabled: Option<bool>,
    pub approval_enabled: Option<bool>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct MoveBoardRequest {
    /// ID of the board that is right above it from now on. Nothing for the top.
    pub after: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteBoardResponse {
    pub deleted_id: String,
}

/// List every board.
#[vespera::route(get, tags = ["boards"])]
pub async fn list_boards(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListBoardsResponse>, PluginError> {
    current.require_staff()?;
    let counts = Counts::load(&db, &Clock::read(&db).await?).await?;
    Ok(Json(ListBoardsResponse::new(Board::all(&db).await?, &counts)?))
}

/// Make a board, for the end of the menu.
#[vespera::route(post, tags = ["boards"])]
pub async fn create_board(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SaveBoardRequest>,
) -> Result<Json<BoardResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    transaction.expect_new("boards", &current.sub).await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let slug = normalize_slug(request.slug.as_deref().unwrap_or_default())?;
    let mut board = blank(current.sub.clone(), last_position(db).await?);
    board.board.names = named(&board.board.names, request.names.clone(), &languages)?;
    board.move_to(db, slug, false, &languages).await?;
    let request = SaveBoardRequest { slug: None, ..request };
    change(db, &mut board, request, &languages).await?;
    board.insert(db).await?;
    transaction.made("boards", &current.sub, &board.board.id).await?;
    transaction
        .emit(&BoardCreated {
            actor: current.sub,
            board_id: board.board.id.clone(),
            name: called(&board, &languages)?,
            slug: board.board.slug.clone(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(BoardResponse::new(board, &HashMap::new())?))
}

/// Read a board.
#[vespera::route(get, path = "/{id}", tags = ["boards"])]
pub async fn get_board(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<BoardResponse>, PluginError> {
    current.require_staff()?;
    let board = Board::find(&db, &id).await?;
    let counts = Counts::load(&db, &Clock::read(&db).await?).await?;
    Ok(Json(BoardResponse::new(board, &counts)?))
}

/// Change a board.
#[vespera::route(patch, path = "/{id}", tags = ["boards"])]
pub async fn change_board(
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<SaveBoardRequest>,
) -> Result<Json<BoardResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let mut board = Board::find(db, &id).await?;
    let before = configured(&board)?;
    forget_categories(db, &id, request.remove_categories.clone()).await?;
    let needed_approval = board.board.approval_enabled;
    change(db, &mut board, request, &languages).await?;
    if needed_approval && !board.board.approval_enabled {
        review::clear_board(db, &id).await?;
    }
    let clock = Clock::read(db).await?;
    let changes = SettingChange::all(&before, &configured(&board)?);
    if changes.is_empty() {
        let counts = Counts::load(db, &clock).await?;
        return Ok(Json(BoardResponse::new(board, &counts)?));
    }
    board.board.updated_at = chrono::Utc::now().into();
    board.update(db).await?;
    transaction
        .emit(&BoardChanged {
            actor: current.sub,
            board_id: id,
            name: called(&board, &languages)?,
            changes,
        })
        .await?;
    // All of its posts, if visitors can see the board now, or no longer.
    let repository = repository(events.database().clone(), images);
    tell_changes(&mut transaction, &repository, &clock).await?;
    let counts = Counts::load(transaction.connection(), &clock).await?;
    transaction.commit().await?;
    Ok(Json(BoardResponse::new(board, &counts)?))
}

/// Move a board to another place in the menu.
#[vespera::route(put, path = "/{id}/position", tags = ["boards"])]
pub async fn move_board(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<MoveBoardRequest>,
) -> Result<Json<ListBoardsResponse>, PluginError> {
    current.require_role("admin")?;
    let missing = || PluginError::not_found("Board not found");
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let mut boards = Board::all(db).await?;
    let place = |boards: &[Board], id: &str| boards.iter().position(|board| board.board.id == id);
    let from = place(&boards, &id).ok_or_else(missing)?;
    let moved = boards.remove(from);
    let to = match &request.after {
        Some(after) => place(&boards, after).ok_or_else(missing)? + 1,
        None => 0,
    };
    let name = called(&moved, &ContentLanguages::load(db).await?)?;
    boards.insert(to, moved);
    for (position, board) in (0..).zip(&mut boards) {
        if board.board.position != position {
            board.board.position = position;
            let mut stored = board.board.clone().into_active_model();
            stored.position = Set(position);
            stored.update(db).await?;
        }
    }
    if from != to {
        transaction
            .emit(&BoardChanged {
                actor: current.sub,
                board_id: id,
                name,
                changes: vec![SettingChange {
                    key: "position".to_string(),
                    before: (from + 1).into(),
                    after: (to + 1).into(),
                }],
            })
            .await?;
    }
    let db = transaction.connection();
    let counts = Counts::load(db, &Clock::read(db).await?).await?;
    transaction.commit().await?;
    Ok(Json(ListBoardsResponse::new(boards, &counts)?))
}

/// Delete a board with its posts and their files. All of it can come back from the
/// trash.
#[vespera::route(delete, path = "/{id}", tags = ["boards"])]
pub async fn delete_board(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeleteBoardResponse>, PluginError> {
    current.require_role("admin")?;
    let (repository, copies) = (repository(db.clone(), images), copies(db, images));
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let board = Board::find(db, &id).await?;
    let languages = ContentLanguages::load(db).await?;
    let name = called(&board, &languages)?;
    let (posts, removed) =
        discard_posts(&mut transaction, &repository, &copies, trash, &current.sub, &board)
            .await?;
    let db = transaction.connection();
    board.delete(db).await?;
    trash.discard(db, &current.sub, discarded(&board, &name, &languages)?).await?;
    transaction
        .emit(&BoardDeleted {
            actor: current.sub,
            board_id: id.clone(),
            name,
            slug: board.board.slug,
            posts,
        })
        .await?;
    transaction.commit().await?;
    remove_files(&storage, removed).await;
    Ok(Json(DeleteBoardResponse { deleted_id: id }))
}

/// A board as it is before someone chooses anything.
fn blank(created_by: String, position: i32) -> Board {
    let now = chrono::Utc::now().into();
    Board {
        board: boards::Model {
            id: random_id(),
            slug: String::new(),
            names: serde_json::json!({}),
            position,
            in_menu: true,
            public: true,
            categories_enabled: false,
            attachments_enabled: true,
            attachment_max_mb: 20,
            pinning_enabled: true,
            periods_enabled: false,
            approval_enabled: false,
            created_by,
            created_at: now,
            updated_at: now,
        },
        categories: vec![],
        old_slugs: vec![],
    }
}

async fn change(
    db: &impl sea_orm::ConnectionTrait,
    board: &mut Board,
    request: SaveBoardRequest,
    languages: &ContentLanguages,
) -> PluginResult<()> {
    if let Some(slug) = &request.slug {
        let slug = normalize_slug(slug)?;
        board.move_to(db, slug, request.remember_old_slug, languages).await?;
    }
    board.old_slugs.retain(|old| !request.remove_old_slugs.contains(&old.slug));
    change_categories(board, &request, languages)?;

    let model = &mut board.board;
    if !request.names.is_empty() {
        model.names = named(&model.names, request.names, languages)?;
    }
    if let Some(most) = request.attachment_max_mb {
        if !ATTACHMENT_LIMITS.contains(&most) {
            return Err(PluginError::bad_request(format!(
                "attachmentMaxMb must be between {} and {}",
                ATTACHMENT_LIMITS.start(),
                ATTACHMENT_LIMITS.end()
            )));
        }
        model.attachment_max_mb = most;
    }
    for (setting, wanted) in [
        (&mut model.in_menu, request.in_menu),
        (&mut model.public, request.public),
        (&mut model.categories_enabled, request.categories_enabled),
        (&mut model.attachments_enabled, request.attachments_enabled),
        (&mut model.pinning_enabled, request.pinning_enabled),
        (&mut model.periods_enabled, request.periods_enabled),
        (&mut model.approval_enabled, request.approval_enabled),
    ] {
        *setting = wanted.unwrap_or(*setting);
    }
    Ok(())
}

/// Categories that someone else has removed in the meantime stay removed.
fn change_categories(
    board: &mut Board,
    request: &SaveBoardRequest,
    languages: &ContentLanguages,
) -> PluginResult<()> {
    let place = |name: &str| {
        let order = &request.category_order;
        order.iter().position(|other| other == name).unwrap_or(order.len())
    };
    let mut placed = vec![];
    for mut category in std::mem::take(&mut board.categories) {
        if request.remove_categories.contains(&category.id) {
            continue;
        }
        if let Some(changes) = request.rename_categories.get(&category.id) {
            category.names = named(&category.names, changes.clone(), languages)?;
        }
        placed.push((place(&category.id), category));
    }
    for new in &request.add_categories {
        let category = categories::Model {
            id: random_id(),
            board_id: board.board.id.clone(),
            names: named(&serde_json::json!({}), new.names.clone(), languages)?,
            position: 0,
        };
        placed.push((place(&new.key), category));
    }
    // Without an order, everything has the same place and stays as it was.
    placed.sort_by_key(|(place, _)| *place);

    let mut seen = vec![];
    for (position, (_, mut category)) in (0..).zip(placed) {
        let name = names::shown(&names::read(&category.names)?, languages).to_lowercase();
        if seen.contains(&name) {
            return Err(PluginError::conflict("Two categories have the same name")
                .with_code("DUPLICATE_CATEGORY")
                .with_used_by(name));
        }
        seen.push(name);
        category.position = position;
        board.categories.push(category);
    }
    Ok(())
}

/// The stored names with what someone wrote.
fn named(
    stored: &serde_json::Value,
    changes: names::Names,
    languages: &ContentLanguages,
) -> PluginResult<serde_json::Value> {
    let names = names::change(names::read(stored)?, changes, languages)?;
    serde_json::to_value(names).map_err(unreadable)
}

fn called(board: &Board, languages: &ContentLanguages) -> PluginResult<String> {
    Ok(names::shown(&names::read(&board.board.names)?, languages).to_string())
}

impl ListBoardsResponse {
    fn new(boards: Vec<Board>, counts: &HashMap<String, Counts>) -> PluginResult<Self> {
        let boards = boards.into_iter().map(|board| BoardResponse::new(board, counts));
        Ok(Self {
            boards: boards.collect::<PluginResult<_>>()?,
        })
    }
}

impl BoardResponse {
    /// `counts` are those of every board.
    fn new(board: Board, counts: &HashMap<String, Counts>) -> PluginResult<Self> {
        let Board {
            board,
            categories,
            old_slugs,
        } = board;
        let counts = counts.get(&board.id).cloned().unwrap_or_default();
        Ok(Self {
            posts: counts.all,
            published_posts: counts.seen,
            review_posts: counts.reviews,
            id: board.id,
            slug: board.slug,
            old_slugs: old_slugs
                .into_iter()
                .map(|old| OldBoardSlug {
                    slug: old.slug,
                    used_until: old.created_at.to_rfc3339(),
                })
                .collect(),
            names: names::read(&board.names)?,
            in_menu: board.in_menu,
            public: board.public,
            categories_enabled: board.categories_enabled,
            categories: categories
                .into_iter()
                .map(|category| {
                    Ok(CategoryResponse {
                        names: names::read(&category.names)?,
                        posts: counts.categories.get(&category.id).copied().unwrap_or(0),
                        id: category.id,
                    })
                })
                .collect::<PluginResult<_>>()?,
            attachments_enabled: board.attachments_enabled,
            attachment_max_mb: board.attachment_max_mb,
            pinning_enabled: board.pinning_enabled,
            periods_enabled: board.periods_enabled,
            approval_enabled: board.approval_enabled,
            created_at: board.created_at.to_rfc3339(),
            updated_at: board.updated_at.to_rfc3339(),
        })
    }
}
