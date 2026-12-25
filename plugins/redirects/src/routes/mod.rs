//! Administration of the rules, and the lookup for visits.

use std::{collections::HashSet, fmt::Write};

use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    IntoActiveModel, Order, PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::contains, AdminPages, Authorize, CurrentUser, EventBus, PluginError,
    PluginResult, RedirectTarget,
};

use crate::{
    address,
    audit::{RedirectChanged, RedirectCreated, RedirectDeleted},
    models::rule,
};

const ID_BYTES: usize = 16;
const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListRedirectsQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    /// Part of the old or the new address.
    pub search: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreateRedirectRequest {
    pub source_path: String,
    pub destination_path: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRedirectRequest {
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub destination_path: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct RedirectResponse {
    pub id: String,
    pub source_path: String,
    pub destination_path: String,
    pub enabled: bool,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListRedirectsResponse {
    pub redirects: Vec<RedirectResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRedirectResponse {
    pub success: bool,
    pub deleted_id: String,
}

/// List the rules by their old address.
#[vespera::route(get, tags = ["redirects"])]
pub async fn list_redirects(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListRedirectsQuery>,
) -> Result<Json<ListRedirectsResponse>, PluginError> {
    current.require_role("admin")?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let mut found = rule::Entity::find();
    let search = address::readable(query.search.unwrap_or_default().trim());
    if !search.is_empty() {
        found = found.filter(
            Condition::any()
                .add(contains(rule::Column::SourcePath, &search))
                .add(contains(rule::Column::DestinationPath, &search)),
        );
    }
    let pages = found
        .order_by(rule::Column::SourcePath, Order::Asc)
        .paginate(&db, page_size);
    Ok(Json(ListRedirectsResponse {
        total: pages.num_items().await?,
        redirects: pages
            .fetch_page(page - 1)
            .await?
            .into_iter()
            .map(RedirectResponse::from)
            .collect(),
        page,
        page_size,
    }))
}

/// Send visits of an old address to a new one from now on.
#[vespera::route(post, tags = ["redirects"])]
pub async fn create_redirect(
    Extension(events): Extension<EventBus>,
    Extension(admin_pages): Extension<AdminPages>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreateRedirectRequest>,
) -> Result<Json<RedirectResponse>, PluginError> {
    current.require_role("admin")?;
    let now = chrono::Utc::now().into();
    let mut wanted = rule::Model {
        id: random_id(),
        source_path: request.source_path,
        destination_path: request.destination_path,
        enabled: request.enabled,
        created_by: current.sub.clone(),
        created_at: now,
        updated_at: now,
    };
    let mut transaction = events.begin().await?;
    transaction.expect_new("redirects", &current.sub).await?;
    check(transaction.connection(), &admin_pages, &mut wanted).await?;
    let created = wanted
        .into_active_model()
        .reset_all()
        .insert(transaction.connection())
        .await?;
    transaction.made("redirects", &current.sub, &created.id).await?;
    transaction
        .emit(&RedirectCreated {
            actor: current.sub,
            redirect: (&created).into(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(created.into()))
}

/// Read a rule.
#[vespera::route(get, path = "/{id}", tags = ["redirects"])]
pub async fn get_redirect(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<RedirectResponse>, PluginError> {
    current.require_role("admin")?;
    Ok(Json(find_rule(&db, &id).await?.into()))
}

/// Change a rule, or turn it off and on.
#[vespera::route(patch, path = "/{id}", tags = ["redirects"])]
pub async fn change_redirect(
    Extension(events): Extension<EventBus>,
    Extension(admin_pages): Extension<AdminPages>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<ChangeRedirectRequest>,
) -> Result<Json<RedirectResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let before = find_rule(transaction.connection(), &id).await?;
    let moves = request.source_path.is_some() || request.destination_path.is_some();
    let mut wanted = before.clone();
    wanted.source_path = request.source_path.unwrap_or(wanted.source_path);
    wanted.destination_path = request.destination_path.unwrap_or(wanted.destination_path);
    wanted.enabled = request.enabled.unwrap_or(wanted.enabled);
    // Whatever is wrong with a rule, it can be turned off.
    if moves || wanted.enabled {
        check(transaction.connection(), &admin_pages, &mut wanted).await?;
    }
    let changed = RedirectChanged::between(current.sub, &before, &wanted).map_err(|error| {
        tracing::error!(%error, "changes of a redirect could not be compared");
        PluginError::internal()
    })?;
    let Some(changed) = changed else {
        return Ok(Json(before.into()));
    };
    let after = rule::ActiveModel {
        source_path: Set(wanted.source_path),
        destination_path: Set(wanted.destination_path),
        enabled: Set(wanted.enabled),
        updated_at: Set(chrono::Utc::now().into()),
        ..before.into()
    }
    .update(transaction.connection())
    .await?;
    transaction.emit(&changed).await?;
    transaction.commit().await?;
    Ok(Json(after.into()))
}

/// Remove a rule.
#[vespera::route(delete, path = "/{id}", tags = ["redirects"])]
pub async fn delete_redirect(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeleteRedirectResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let existing = find_rule(transaction.connection(), &id).await?;
    rule::Entity::delete_by_id(&existing.id)
        .exec(transaction.connection())
        .await?;
    transaction
        .emit(&RedirectDeleted {
            actor: current.sub,
            redirect: (&existing).into(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(DeleteRedirectResponse {
        success: true,
        deleted_id: existing.id,
    }))
}

/// Where the framework sends a visit of `path`, if a rule is on for it.
pub async fn resolve_redirect(
    db: DatabaseConnection,
    path: String,
) -> anyhow::Result<Option<RedirectTarget>> {
    Ok(rule_for(&db, &path)
        .await?
        .map(|rule| RedirectTarget::permanent(address::encoded(&rule.destination_path))))
}

/// The rule that is on for a path.
async fn rule_for(
    db: &impl ConnectionTrait,
    path: &str,
) -> Result<Option<rule::Model>, DbErr> {
    let Some(kept) = address::own_path(path) else {
        return Ok(None);
    };
    rule::Entity::find()
        .filter(rule::Column::SourcePath.eq(kept))
        .filter(rule::Column::Enabled.eq(true))
        .one(db)
        .await
}

/// Checks a rule before it is saved, and brings its old address into the form to
/// keep it in. Problems with the old address come first.
async fn check(
    db: &impl ConnectionTrait,
    admin_pages: &AdminPages,
    wanted: &mut rule::Model,
) -> PluginResult<()> {
    wanted.source_path = address::source(admin_pages, &wanted.source_path)?;
    let taken = rule::Entity::find()
        .filter(rule::Column::SourcePath.eq(&wanted.source_path))
        .filter(rule::Column::Id.ne(&wanted.id))
        .one(db)
        .await?;
    if let Some(taken) = taken {
        return Err(PluginError::conflict("Another redirect has this old address")
            .with_code("SOURCE_TAKEN")
            .with_used_by(taken.source_path));
    }
    wanted.destination_path = address::destination(&wanted.destination_path)?;
    let next = address::own_path(&wanted.destination_path);
    if next.as_ref() == Some(&wanted.source_path) {
        return Err(PluginError::bad_request("Both addresses are the same")
            .with_code("SAME_ADDRESS"));
    }
    if wanted.enabled && leads_back(db, admin_pages, next, &wanted.source_path).await? {
        return Err(PluginError::conflict("Other redirects lead back to the old address")
            .with_code("REDIRECT_LOOP"));
    }
    Ok(())
}

/// Whether the rules that are on send someone from `next` to `source` in the end.
async fn leads_back(
    db: &impl ConnectionTrait,
    admin_pages: &AdminPages,
    mut next: Option<String>,
    source: &str,
) -> Result<bool, DbErr> {
    let mut seen = HashSet::new();
    while let Some(path) = next {
        if path == source {
            return Ok(true);
        }
        // Whatever a rule for it says, the admin answers with its page.
        if admin_pages.contains(&path) {
            break;
        }
        next = rule_for(db, &path)
            .await?
            .and_then(|rule| address::own_path(&rule.destination_path));
        if !seen.insert(path) {
            break;
        }
    }
    Ok(false)
}

async fn find_rule(db: &impl ConnectionTrait, id: &str) -> PluginResult<rule::Model> {
    rule::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Redirect not found"))
}

impl From<rule::Model> for RedirectResponse {
    fn from(model: rule::Model) -> Self {
        Self {
            id: model.id,
            source_path: model.source_path,
            destination_path: model.destination_path,
            enabled: model.enabled,
            created_by: model.created_by,
            created_at: model.created_at.to_rfc3339(),
            updated_at: model.updated_at.to_rfc3339(),
        }
    }
}

fn random_id() -> String {
    rand::random::<[u8; ID_BYTES]>().iter().fold(
        String::with_capacity(ID_BYTES * 2),
        |mut output, byte| {
            let _ = write!(output, "{byte:02x}");
            output
        },
    )
}

fn default_enabled() -> bool {
    true
}
