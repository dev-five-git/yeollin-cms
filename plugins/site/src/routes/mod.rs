//! site plugin routes, mounted under the plugin API namespace.

use axum::{Extension, Json};
use yeollin_plugin::{
    sea_orm::DatabaseConnection, yeollin_core::ContentLanguages, Authorize, CurrentUser, PluginError,
    SettingsStore,
};

use crate::{SiteSettings, PLUGIN_NAME};

/// Site identity for anyone, including the sign-in page
#[vespera::route(get, path = "/public", tags = ["site"])]
pub async fn public_site(
    Extension(settings): Extension<SettingsStore>,
) -> Result<Json<SiteSettings>, PluginError> {
    let mut site = settings.get::<SiteSettings>(PLUGIN_NAME).await?;
    site.languages.retain(|language| language.public);
    Ok(Json(site))
}

/// Codes of every content language, the default one first. Unlike the public
/// answer, it has those that visitors cannot see yet.
#[vespera::route(get, path = "/languages", tags = ["site"])]
pub async fn site_languages(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<Vec<String>>, PluginError> {
    current.require_staff()?;
    Ok(Json(ContentLanguages::load(&db).await?.codes()))
}
