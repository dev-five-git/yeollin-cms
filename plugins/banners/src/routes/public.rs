//! What the site of a customer reads, mounted at `/api/banners/public`. Nobody signs in
//! for it, so it only has what visitors may see now.

use axum::{extract::Query, Extension, Json};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, Order, QueryFilter, QueryOrder};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{ContentLanguages, Images, MissingTranslation, PublishedContent},
    PluginError, Showing,
};

use super::read_all;
use crate::{
    banner::repository,
    models::{banners, positions},
    visibility::only,
};

#[derive(Debug, Deserialize, Schema)]
pub struct PublicBannersQuery {
    /// Slug of the position, such as `main-top`.
    pub position: String,
    /// Language code. The default language when left out.
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PublicBannersResponse {
    /// In the order that administrators chose.
    pub banners: Vec<PublicBanner>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicBanner {
    pub id: String,
    /// For wide screens. At least one of the two images is there. Show it on every screen
    /// if it is the only one, cut around its middle.
    pub image: Option<String>,
    /// For phones.
    pub mobile_image: Option<String>,
    /// Describes the images. Empty if the site allows banners without it.
    pub alt: String,
    /// Empty if it leads nowhere.
    pub link: String,
    pub new_window: bool,
    /// Language of the banner.
    pub locale: String,
    /// False when the default language stands in for the one asked for.
    pub translated: bool,
}

/// List the banners that a position shows today.
///
/// Banners without a translation are left out if the site leaves them empty.
#[vespera::route(get, tags = ["banners"])]
pub async fn public_banners(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Query(query): Query<PublicBannersQuery>,
) -> Result<Json<PublicBannersResponse>, PluginError> {
    let position = positions::Entity::find()
        .filter(positions::Column::Slug.eq(&query.position))
        .one(&db)
        .await?
        .ok_or_else(|| PluginError::not_found("Position not found"))?;
    let clock = Clock::read(&db).await?;
    let shown = banners::Entity::find()
        .filter(banners::Column::PositionId.eq(position.id))
        .filter(only(Showing::Shown, clock.today()))
        .order_by(banners::Column::Place, Order::Asc)
        .order_by(banners::Column::EntryId, Order::Asc)
        .all(&db)
        .await?;
    let languages = ContentLanguages::load(&db).await?;
    let repository = repository(db, images);
    let mut records = read_all(&repository, &shown).await?;
    let records = shown.iter().filter_map(|own| records.remove(&own.entry_id)).collect();
    let shown = repository.shown_in(records, query.locale.as_deref()).await?;
    let needs_translation = languages.missing_translation == MissingTranslation::Empty;
    Ok(Json(PublicBannersResponse {
        banners: shown
            .into_iter()
            .filter(|banner| banner.translated || !needs_translation)
            .map(|PublishedContent { record, locale, translated }| PublicBanner {
                id: record.id,
                image: record.fields.image,
                mobile_image: record.fields.mobile_image,
                alt: record.fields.alt,
                link: record.fields.link,
                new_window: record.fields.new_window,
                locale,
                translated,
            })
            .collect(),
    }))
}
