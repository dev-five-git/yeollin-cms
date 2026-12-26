//! The metadata contract between a built application binary and `yeollin-cli`.
//!
//! Prebuild learns what a binary contains by running it in export mode. Keeping
//! the envelope here means the producer and the consumer are type-checked
//! against one definition instead of against a hand-written mirror.

use serde::{Deserialize, Serialize};
use vespera::Schema;

use crate::menu::MenuConfig;
use crate::route::RouteEntry;

/// Setting this environment variable makes the binary print an
/// [`ExportEnvelope`] and exit without serving, connecting to a database, or
/// running plugin initialisation.
pub const EXPORT_ENV_VAR: &str = "YEOLLIN_EXPORT";

/// Version of the [`ExportEnvelope`] contract.
pub const EXPORT_SCHEMA_VERSION: u32 = 3;

/// Build-time contract for one compile-time typed content collection.
#[derive(Debug, Clone, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ContentCollectionInfo {
    /// Stable lowercase kebab-case identifier used in URLs and persistence.
    pub name: String,
    /// Human-readable navigation label.
    pub label: String,
    /// The label in Korean, if the collection has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_ko: Option<String>,
    /// Menu ordering weight within the owning plugin.
    pub order: i32,
    /// Exact Vespera-generated schema for the collection-specific fields.
    pub schema: serde_json::Value,
    /// Serialized `Default` value used by the generated editor.
    pub default_value: serde_json::Value,
    /// Authenticated CRUD API root.
    pub api_path: String,
    /// Authenticated frontend route generated during prebuild.
    pub page_path: String,
    /// Exact public endpoint that returns published content by slug query.
    pub public_api_path: String,
}

/// Content that a plugin has its own screens and API for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct OwnContentInfo {
    pub name: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_ko: Option<String>,
    /// Whether only administrators find it in the search.
    pub admin_only: bool,
    /// Whether the search finds it.
    pub searched: bool,
    /// Address of the list.
    pub page_path: String,
}

/// Build-time information used to expose a plugin's settings screen.
#[derive(Debug, Clone, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PluginSettingsInfo {
    /// Exact Vespera-generated JSON schema for the plugin's settings type.
    pub schema: serde_json::Value,
    /// Serialized `Default` value for a newly installed plugin.
    pub default_value: serde_json::Value,
    /// Typed API endpoint generated for this plugin.
    pub api_path: String,
    /// Frontend route where the settings form is assembled.
    pub page_path: String,
    /// Whether the plugin supplies `app/settings/page.tsx` instead of the generated form.
    pub custom_page: bool,
}

/// Something to do before a plugin works, or before it does all that it can.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Schema)]
pub struct SetUpStep {
    /// Whether the plugin does not work without it, or the site must not open without it.
    pub required: bool,
    pub text: String,
    pub text_ko: String,
    /// Page of the admin where people do it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

impl SetUpStep {
    /// The plugin does not work before someone has done it, or the site must not open before.
    pub fn required(en: &str, ko: &str) -> Self {
        Self { required: true, text: en.to_string(), text_ko: ko.to_string(), page: None }
    }

    /// The site can open without it.
    pub fn optional(en: &str, ko: &str) -> Self {
        Self { required: false, ..Self::required(en, ko) }
    }

    #[must_use]
    pub fn at(mut self, page: &str) -> Self {
        self.page = Some(page.to_string());
        self
    }
}

/// Plugin information exposed to the CLI and the plugins API.
#[derive(Debug, Clone, Serialize, Deserialize, Schema)]
pub struct PluginInfo {
    pub name: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Name for people. `name` stands in without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_ko: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_ko: Option<String>,
    /// Whether nobody can hide the plugin from the menu.
    #[serde(default)]
    pub always_in_menu: bool,
    /// Whether people can bring deleted things back with the plugin.
    #[serde(default)]
    pub restores_trash: bool,
    /// Whether administrators choose with it for how long personal data stays.
    #[serde(default)]
    pub chooses_periods: bool,
    /// Whether it sends the mails of all plugins.
    #[serde(default)]
    pub sends_mail: bool,
    /// Whether it handles personal data of visitors.
    #[serde(default)]
    pub personal_data: bool,
    /// Whether it shows who did what with personal data.
    #[serde(default)]
    pub shows_activity: bool,
    /// Names of plugins that it cannot do without.
    #[serde(default)]
    #[schema(default = "[]")]
    pub needs: Vec<String>,
    /// What to do before it works, in this order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(default = "[]")]
    pub set_up: Vec<SetUpStep>,
    /// Whether it serves the images that content refers to.
    #[serde(default)]
    pub serves_images: bool,
    /// Whether it cannot do without a plugin that serves images.
    #[serde(default)]
    pub needs_images: bool,
    /// Whether it adds anything to the menu.
    #[serde(default)]
    pub in_menu: bool,
    /// Whether it brings `app/settings/page.tsx` without having typed settings.
    #[serde(default)]
    pub own_settings_page: bool,
    /// What the site calls without signing in to the admin. A few other paths answer without
    /// that too, such as the one that makes the first administrator.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(default = "[]")]
    pub public_api_routes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frontend_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<PluginSettingsInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(default = "[]")]
    pub collections: Vec<ContentCollectionInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(default = "[]")]
    pub own_content: Vec<OwnContentInfo>,
}

impl PluginInfo {
    /// Address of the page where the plugin is configured. A plugin without settings
    /// of its own has one as well if it can be hidden from the menu there.
    pub fn settings_page(&self) -> Option<String> {
        match &self.settings {
            Some(settings) => Some(settings.page_path.clone()),
            None => (self.own_settings_page || self.in_menu && !self.always_in_menu)
                .then(|| format!("/{}/settings", self.name)),
        }
    }
}

/// Everything prebuild needs from a built binary, in one document.
///
/// Emitted alone on stdout so the reader parses the entire stream rather than
/// scanning it for something that looks like JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportEnvelope {
    pub schema_version: u32,
    pub plugins: Vec<PluginInfo>,
    pub menus: Vec<MenuConfig>,
    pub routes: Vec<RouteEntry>,
}
