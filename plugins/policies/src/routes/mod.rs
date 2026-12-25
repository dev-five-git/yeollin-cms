//! Kinds of policies, mounted at `/api/policies`. Only administrators have to do with them,
//! because a version that has taken effect cannot be taken back.

pub mod public;
pub mod versions;

use std::collections::BTreeMap;

use axum::{extract::Path, Extension, Json};
use sea_orm::{
    ActiveModelTrait, DatabaseConnection, DatabaseTransaction, IntoActiveModel, ModelTrait, Set,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use vespera::Schema;
use yeollin_plugin::{
    names::{self, unreadable, Names},
    yeollin_core::{normalize_slug, random_id, rename_entry, ContentLanguages, Images},
    Authorize, CurrentUser, EventBus, PluginError, PluginResult, SettingChange, Trash,
};

use crate::{
    audit::{KindChanged, KindCreated, KindDeleted},
    kind::{all_kinds, called, ensure_slug_free, find_kind, last_place, Versions},
    models::kinds,
    policy::{title, Texts},
    response::PolicyKindResponse,
    start::catch_up,
    trash::{discarded_kind, own_part},
};

#[derive(Debug, Serialize, Schema)]
pub struct ListPoliciesResponse {
    pub policies: Vec<PolicyKindResponse>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct CreatePolicyRequest {
    /// By language. The default language needs one.
    pub names: BTreeMap<String, String>,
    /// What sites ask for.
    pub slug: String,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
pub struct UpdatePolicyRequest {
    /// By language. A language that is left out stays as it is, and an empty name is
    /// removed.
    pub names: Option<BTreeMap<String, String>>,
    /// It cannot change once a version has taken effect, because sites ask for it.
    pub slug: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeletePolicyResponse {
    pub deleted_id: String,
}

/// List the kinds of policies with the versions that count.
#[vespera::route(get, tags = ["policies"])]
pub async fn list_policies(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListPoliciesResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let texts = Texts::new(db.clone(), images);
    let transaction = db.begin().await?;
    let mut policies = vec![];
    for kind in all_kinds(&transaction).await? {
        policies.push(PolicyKindResponse::load(&transaction, &texts, kind).await?);
    }
    Ok(Json(ListPoliciesResponse { policies }))
}

/// Add a kind of policy, behind the others.
#[vespera::route(post, tags = ["policies"])]
pub async fn create_policy(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreatePolicyRequest>,
) -> Result<Json<PolicyKindResponse>, PluginError> {
    current.require_role("admin")?;
    let texts = Texts::new(db, images);
    let mut transaction = events.begin().await?;
    transaction.expect_new("policies", &current.sub).await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let names = names::change(Names::new(), request.names, &languages)?;
    let slug = normalize_slug(&request.slug)?;
    let id = random_id();
    ensure_slug_free(db, &slug, &id).await?;
    let kind = kinds::ActiveModel {
        id: Set(id.clone()),
        slug: Set(slug),
        names: Set(serde_json::to_value(names).map_err(unreadable)?),
        place: Set(last_place(db).await?),
    }
    .insert(db)
    .await?;
    let name = called(&kind, &languages)?;
    let response = PolicyKindResponse::load(db, &texts, kind).await?;
    transaction.made("policies", &current.sub, &id).await?;
    transaction.emit(&KindCreated { actor: current.sub, id, name }).await?;
    transaction.commit().await?;
    Ok(Json(response))
}

/// Call a kind something else, or give it another slug.
#[vespera::route(patch, path = "/{id}", tags = ["policies"])]
pub async fn update_policy(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdatePolicyRequest>,
) -> Result<Json<PolicyKindResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let texts = Texts::new(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let before = find_kind(db, &id).await?;
    let mut kind = before.clone();
    if let Some(changes) = request.names {
        let names = names::change(names::read(&kind.names)?, changes, &languages)?;
        kind.names = serde_json::to_value(names).map_err(unreadable)?;
    }
    if let Some(slug) = request.slug {
        kind.slug = normalize_slug(&slug)?;
    }
    if kind.slug != before.slug {
        if Versions::load(db, &id).await?.started().next().is_some() {
            return Err(PluginError::conflict("Sites ask for this policy by its slug")
                .with_code("SLUG_LOCKED"));
        }
        ensure_slug_free(db, &kind.slug, &id).await?;
    }
    let part = |kind: &kinds::Model| json!({ "names": kind.names, "slug": kind.slug });
    let changes = SettingChange::all(&part(&before), &part(&kind));
    if changes.is_empty() {
        return Ok(Json(PolicyKindResponse::load(db, &texts, kind).await?));
    }
    kind.clone().into_active_model().reset_all().update(db).await?;
    let name = called(&kind, &languages)?;
    if name != called(&before, &languages)? {
        rename_versions(db, &id, &name).await?;
    }
    let response = PolicyKindResponse::load(db, &texts, kind).await?;
    transaction.emit(&KindChanged { actor: current.sub, id, name, changes }).await?;
    transaction.commit().await?;
    Ok(Json(response))
}

/// The search and the trash have the name in the title of a version.
async fn rename_versions(db: &DatabaseTransaction, kind: &str, name: &str) -> PluginResult<()> {
    let versions = Versions::load(db, kind).await?;
    for own in versions.next.iter().chain(versions.started()) {
        rename_entry(db, &own.entry_id, &title(name, own.number)).await?;
    }
    Ok(())
}

/// Delete a kind without a version that has taken effect, and the one that someone is
/// writing. Both can come back from the trash.
#[vespera::route(delete, path = "/{id}", tags = ["policies"])]
pub async fn delete_policy(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeletePolicyResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let texts = Texts::new(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let kind = find_kind(db, &id).await?;
    let versions = Versions::load(db, &id).await?;
    if versions.started().next().is_some() {
        return Err(PluginError::conflict("A version of this policy has taken effect")
            .with_code("HAS_VERSIONS"));
    }
    let languages = ContentLanguages::load(db).await?;
    let name = called(&kind, &languages)?;
    let mut deleted = None;
    if let Some(own) = versions.next {
        let kept = own_part(&own)?;
        let record =
            texts.live.delete_part_in(db, trash, &current.sub, &own.entry_id, kept, &id).await?;
        deleted = versions::gone(&texts, &kind, &own, &record)?;
        own.delete(db).await?;
    }
    trash.discard(db, &current.sub, discarded_kind(&kind, &name, &languages)?).await?;
    kind.delete(db).await?;
    if let Some(gone) = deleted {
        transaction.emit(&gone).await?;
    }
    transaction.emit(&KindDeleted { actor: current.sub, id: id.clone(), name }).await?;
    transaction.commit().await?;
    Ok(Json(DeletePolicyResponse { deleted_id: id }))
}
