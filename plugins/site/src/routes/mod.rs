//! site plugin routes, mounted under the plugin API namespace.

use axum::{Extension, Json};
use yeollin_plugin::{PluginError, SettingsStore};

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
