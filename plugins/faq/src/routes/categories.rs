//! Categories, mounted at `/api/faq/categories`. Only administrators change them.

use std::collections::{BTreeMap, HashMap};

use axum::{extract::Path, Extension, Json};
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, EntityTrait, IntoActiveModel,
    ModelTrait, Set,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use vespera::Schema;
use yeollin_plugin::{
    moved,
    names::{self, unreadable, Names},
    neighbor,
    yeollin_core::{random_id, ContentLanguages},
    Authorize, CurrentUser, EventBus, PluginError, PluginResult, SettingChange,
};

use crate::{
    audit::{CategoryChanged, CategoryCreated, CategoryDeleted},
    category::{all_categories, called, find_category},
    models::{question_categories, questions},
    question::{bottom, questions_in},
};

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListFaqCategoriesResponse {
    /// In the order in which visitors see them.
    pub categories: Vec<FaqCategoryResponse>,
    /// How many questions have no category.
    pub uncategorized: u64,
}

impl ListFaqCategoriesResponse {
    async fn load(db: &impl ConnectionTrait) -> PluginResult<Self> {
        let mut counts: HashMap<Option<String>, u64> = HashMap::new();
        for question in questions::Entity::find().all(db).await? {
            *counts.entry(question.category_id).or_default() += 1;
        }
        let categories = all_categories(db).await?.into_iter().map(|category| {
            let questions = counts.get(&Some(category.id.clone())).copied();
            FaqCategoryResponse::new(category, questions.unwrap_or_default())
        });
        Ok(Self {
            categories: categories.collect::<PluginResult<_>>()?,
            uncategorized: counts.get(&None::<String>).copied().unwrap_or_default(),
        })
    }
}

#[derive(Debug, Serialize, Schema)]
pub struct FaqCategoryResponse {
    pub id: String,
    /// By language. Visitors get the one of the default language if theirs is missing.
    pub names: BTreeMap<String, String>,
    /// How many questions it has, public or not.
    pub questions: u64,
}

impl FaqCategoryResponse {
    pub(crate) fn new(
        category: question_categories::Model,
        questions: u64,
    ) -> PluginResult<Self> {
        Ok(Self {
            names: names::read(&category.names)?,
            id: category.id,
            questions,
        })
    }
}

#[derive(Debug, Deserialize, Schema)]
pub struct SaveFaqCategoryRequest {
    /// By language. A language that is left out stays as it is, and an empty name is
    /// removed. The default language needs one.
    pub names: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct MoveFaqCategoryRequest {
    /// Before the category above it, or else behind the one below it.
    pub up: bool,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteFaqCategoryResponse {
    pub deleted_id: String,
    /// How many questions have no category since then.
    pub questions: usize,
}

/// Refuse a name in the default language that another category has.
async fn check_unused(
    db: &impl ConnectionTrait,
    id: &str,
    names: &Names,
    languages: &ContentLanguages,
) -> PluginResult<()> {
    let name = names::shown(names, languages);
    for other in all_categories(db).await? {
        if other.id != id && called(&other, languages)?.to_lowercase() == name.to_lowercase() {
            return Err(PluginError::conflict("Two categories have the same name")
                .with_code("DUPLICATE_CATEGORY")
                .with_used_by(name));
        }
    }
    Ok(())
}

/// List the categories.
#[vespera::route(get, tags = ["faq"])]
pub async fn list_faq_categories(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListFaqCategoriesResponse>, PluginError> {
    current.require_staff()?;
    Ok(Json(ListFaqCategoriesResponse::load(&db).await?))
}

/// Add a category, behind the others.
#[vespera::route(post, tags = ["faq"])]
pub async fn create_faq_category(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SaveFaqCategoryRequest>,
) -> Result<Json<FaqCategoryResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    transaction.expect_new("faq/categories", &current.sub).await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let names = names::change(Names::new(), request.names, &languages)?;
    let id = random_id();
    check_unused(db, &id, &names, &languages).await?;
    let last = all_categories(db).await?.last().map(|category| category.place);
    let category = question_categories::ActiveModel {
        id: Set(id.clone()),
        names: Set(serde_json::to_value(names).map_err(unreadable)?),
        place: Set(last.map_or(0, |place| place + 1)),
    }
    .insert(db)
    .await?;
    let name = called(&category, &languages)?;
    transaction.made("faq/categories", &current.sub, &id).await?;
    transaction.emit(&CategoryCreated { actor: current.sub, id, name }).await?;
    transaction.commit().await?;
    Ok(Json(FaqCategoryResponse::new(category, 0)?))
}

/// Call a category something else.
#[vespera::route(patch, path = "/{id}", tags = ["faq"])]
pub async fn rename_faq_category(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<SaveFaqCategoryRequest>,
) -> Result<Json<FaqCategoryResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let before = find_category(db, &id).await?;
    let questions = questions_in(db, Some(&id)).await?.len() as u64;
    let names = names::change(names::read(&before.names)?, request.names, &languages)?;
    check_unused(db, &id, &names, &languages).await?;
    let names = serde_json::to_value(names).map_err(unreadable)?;
    let changes =
        SettingChange::all(&json!({ "names": before.names }), &json!({ "names": names }));
    if changes.is_empty() {
        return Ok(Json(FaqCategoryResponse::new(before, questions)?));
    }
    let mut stored = before.into_active_model();
    stored.names = Set(names);
    let category = stored.update(db).await?;
    let name = called(&category, &languages)?;
    transaction.emit(&CategoryChanged { actor: current.sub, id, name, changes }).await?;
    transaction.commit().await?;
    Ok(Json(FaqCategoryResponse::new(category, questions)?))
}

/// Move a category one place up or down, with its questions.
#[vespera::route(post, path = "/{id}/move", tags = ["faq"])]
pub async fn move_faq_category(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<MoveFaqCategoryRequest>,
) -> Result<Json<ListFaqCategoriesResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let name = called(&find_category(db, &id).await?, &languages)?;
    let mut categories = all_categories(db).await?;
    let from = categories.iter().position(|category| category.id == id).unwrap_or_default();
    let Some(to) = neighbor(from, request.up, categories.len()) else {
        return Ok(Json(ListFaqCategoriesResponse::load(db).await?));
    };
    categories.swap(from, to);
    for (place, category) in (0..).zip(categories) {
        if category.place != place {
            let mut stored = category.into_active_model();
            stored.place = Set(place);
            stored.update(db).await?;
        }
    }
    let answer = ListFaqCategoriesResponse::load(db).await?;
    let changes = moved(from, to);
    transaction.emit(&CategoryChanged { actor: current.sub, id, name, changes }).await?;
    transaction.commit().await?;
    Ok(Json(answer))
}

/// Delete a category. Its questions stay, behind the others that have none.
#[vespera::route(delete, path = "/{id}", tags = ["faq"])]
pub async fn delete_faq_category(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeleteFaqCategoryResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let category = find_category(db, &id).await?;
    let name = called(&category, &languages)?;
    let left = questions_in(db, Some(&id)).await?;
    let questions = left.len();
    for (place, question) in (bottom(db, None).await?..).zip(left) {
        let mut stored = question.into_active_model();
        stored.category_id = Set(None);
        stored.place = Set(place);
        stored.update(db).await?;
    }
    category.delete(db).await?;
    let event = CategoryDeleted {
        actor: current.sub,
        id: id.clone(),
        name,
        questions,
    };
    transaction.emit(&event).await?;
    transaction.commit().await?;
    Ok(Json(DeleteFaqCategoryResponse { deleted_id: id, questions }))
}
