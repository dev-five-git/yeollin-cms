//! Categories of the questions. Each question has one or none.

use sea_orm::{ConnectionTrait, EntityTrait, Order, QueryOrder};
use yeollin_plugin::{
    names::{read, shown},
    yeollin_core::ContentLanguages,
    PluginError, PluginResult,
};

use crate::models::question_categories;

/// In the order in which visitors see them.
pub(crate) async fn all_categories(
    db: &impl ConnectionTrait,
) -> PluginResult<Vec<question_categories::Model>> {
    Ok(question_categories::Entity::find()
        .order_by(question_categories::Column::Place, Order::Asc)
        .order_by(question_categories::Column::Id, Order::Asc)
        .all(db)
        .await?)
}

pub(crate) async fn find_category(
    db: &impl ConnectionTrait,
    id: &str,
) -> PluginResult<question_categories::Model> {
    question_categories::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Category not found").with_code("UNKNOWN_CATEGORY"))
}

/// The category that someone has chosen by its ID. Empty for none.
pub(crate) async fn choose(db: &impl ConnectionTrait, id: &str) -> PluginResult<Option<String>> {
    Ok(match id {
        "" => None,
        id => Some(find_category(db, id).await?.id),
    })
}

/// What administrators call it.
pub(crate) fn called(
    category: &question_categories::Model,
    languages: &ContentLanguages,
) -> PluginResult<String> {
    Ok(shown(&read(&category.names)?, languages).to_string())
}
