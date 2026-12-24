//! Which plugins the menu leaves out.
//!
//! Hiding only tidies up the menu. The pages open by their address as before, and
//! data, public APIs, and widgets stay as they are.

use axum::{extract::Path, Extension, Json};
use sea_orm::{ConnectionTrait, DatabaseConnection};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    Authorize, CurrentUser, EventBus, PluginError, SettingChange, SettingsChanged, SettingsError,
    SettingsStore,
};

use crate::app::SharedPlugins;

/// Next to the settings of plugins, whose names have no dot.
const SETTINGS_KEY: &str = "core.menu";

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct HiddenMenus {
    /// Names of the plugins.
    hidden: Vec<String>,
}

impl HiddenMenus {
    async fn load(db: &impl ConnectionTrait) -> Result<Self, SettingsError> {
        SettingsStore::read_persisted(db, SETTINGS_KEY).await
    }

    /// Whether this changed anything.
    fn show(&mut self, plugin: &str, shown: bool) -> bool {
        let hidden = self.hidden.iter().any(|name| name == plugin);
        if hidden != shown {
            return false;
        }
        if shown {
            self.hidden.retain(|name| name != plugin);
        } else {
            self.hidden.push(plugin.to_string());
            self.hidden.sort();
        }
        true
    }
}

#[derive(Debug, Deserialize, Schema)]
pub struct ShowInMenuRequest {
    pub shown: bool,
}

/// Names of the plugins that the menu leaves out
#[vespera::route(get, path = "/api/menus/hidden", tags = ["system"])]
pub async fn get_hidden_menus(
    Extension(db): Extension<DatabaseConnection>,
) -> Result<Json<Vec<String>>, PluginError> {
    Ok(Json(HiddenMenus::load(&db).await?.hidden))
}

/// Show a plugin in the menu of every administrator, or leave it out
#[vespera::route(put, path = "/api/plugins/{name}/menu", tags = ["system"])]
pub async fn show_in_menu(
    Extension(events): Extension<EventBus>,
    Extension(plugins): Extension<SharedPlugins>,
    Extension(current): Extension<CurrentUser>,
    Path(name): Path<String>,
    Json(request): Json<ShowInMenuRequest>,
) -> Result<Json<Vec<String>>, PluginError> {
    current.require_role("admin")?;
    let Some(plugin) = plugins.0.iter().find(|plugin| plugin.name == name && plugin.in_menu) else {
        return Err(PluginError::not_found("No such plugin in the menu"));
    };
    if plugin.always_in_menu {
        return Err(PluginError::conflict("This plugin always stays in the menu")
            .with_code("ALWAYS_IN_MENU"));
    }

    let mut transaction = events.begin().await?;
    let mut menus = HiddenMenus::load(transaction.connection()).await?;
    if menus.show(&name, request.shown) {
        SettingsStore::write_persisted(transaction.connection(), SETTINGS_KEY, &menus).await?;
        transaction
            .emit(&SettingsChanged {
                titles: titles(plugin.title.as_deref(), plugin.title_ko.as_deref()),
                plugin: name,
                by: current.sub,
                changes: vec![SettingChange {
                    key: "menu".to_string(),
                    before: (!request.shown).into(),
                    after: request.shown.into(),
                }],
            })
            .await?;
    }
    transaction.commit().await?;
    Ok(Json(menus.hidden))
}

fn titles(en: Option<&str>, ko: Option<&str>) -> Vec<String> {
    [en, ko].into_iter().flatten().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_change_counts() {
        let mut menus = HiddenMenus::default();
        assert!(!menus.show("media", true));
        assert!(menus.show("media", false));
        assert!(!menus.show("media", false));
        assert!(menus.show("forms", false));
        assert_eq!(menus.hidden, ["forms", "media"]);
        assert!(menus.show("media", true));
        assert_eq!(menus.hidden, ["forms"]);
    }
}
