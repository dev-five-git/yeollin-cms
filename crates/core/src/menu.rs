//! Menu configuration types

use serde::{Deserialize, Serialize};
use vespera::Schema;

/// Section of the admin menu an entry belongs to.
///
/// The set is closed on purpose: the shell owns the order, the icon, and the
/// name of every section, so a misspelled one must fail the build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum MenuGroup {
    Boards,
    Content,
    Members,
    Engagement,
    Commerce,
    Site,
    Security,
    System,
}

impl MenuGroup {
    /// Whether the shell shows the whole section only to the role `admin`. The same as in
    /// `packages/app/src/lib/menu.ts`.
    pub fn is_admin_only(self) -> bool {
        matches!(self, Self::Site | Self::Security | Self::System)
    }
}

/// Menu item for CMS navigation
#[derive(Debug, Clone, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MenuItem {
    /// Unique identifier for the menu item
    pub id: String,
    /// Display label
    pub label: String,
    /// Display label in Korean. The shell falls back to `label` without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_ko: Option<String>,
    /// Menu section. Entries without one are listed on their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<MenuGroup>,
    /// Hidden from standard users, who are refused on this page and the ones below it.
    #[serde(default)]
    pub admin_only: bool,
    /// Icon name (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Route path
    pub path: String,
    /// Sort order
    #[serde(default)]
    pub order: i32,
    /// Child menu items
    // vespera 0.3 cannot infer an OpenAPI default for `Vec`, so state it explicitly.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(default = "[]")]
    pub children: Vec<MenuItem>,
}

/// Menu configuration from plugin
#[derive(Debug, Clone, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MenuConfig {
    /// Plugin name that owns this menu
    pub plugin: String,
    /// Menu items
    pub items: Vec<MenuItem>,
}
