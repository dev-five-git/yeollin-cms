//! How often the server makes a backup by itself, and how many of these stay.

use sea_orm::ConnectionTrait;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{PluginError, PluginResult, SettingsStore};

use crate::PLUGIN_NAME;

/// There is one every night, and nothing stays for more than 30 days.
const COUNTS: [u32; 3] = [7, 14, 30];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupSettings {
    /// Every night at four
    pub automatic: bool,
    /// How many automatic backups stay: 7, 14, or 30
    pub keep: u32,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self { automatic: true, keep: 14 }
    }
}

impl BackupSettings {
    pub(crate) async fn read(db: &impl ConnectionTrait) -> PluginResult<Self> {
        Ok(SettingsStore::read_persisted(db, PLUGIN_NAME).await?)
    }

    pub(crate) async fn save(self, db: &impl ConnectionTrait) -> PluginResult<()> {
        Ok(SettingsStore::write_persisted(db, PLUGIN_NAME, &self).await?)
    }

    pub(crate) fn checked(self) -> PluginResult<Self> {
        if COUNTS.contains(&self.keep) {
            return Ok(self);
        }
        Err(PluginError::bad_request("`keep` must be 7, 14, or 30").with_code("UNKNOWN_COUNT"))
    }
}
