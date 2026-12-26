//! What people do with backups, for the activity log. A backup is known by when it was made.

use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{AuditKind, Event, SettingChange};

macro_rules! about_a_backup {
    ($event:ident, $name:literal, $kind:ident) => {
        impl Event for $event {
            const NAME: &'static str = $name;
            const AUDIT: bool = true;
            const AUDIT_KIND: AuditKind = AuditKind::$kind;

            fn actor(&self) -> Option<String> {
                self.actor.clone().into()
            }
        }
    };
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupMade {
    pub(crate) actor: String,
    pub(crate) made_at: String,
}

about_a_backup!(BackupMade, "backup.made", Change);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupDeleted {
    pub(crate) actor: String,
    pub(crate) made_at: String,
}

about_a_backup!(BackupDeleted, "backup.deleted", Change);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupRestored {
    /// Nobody for a command on the server.
    pub(crate) actor: Option<String>,
    pub(crate) made_at: String,
}

about_a_backup!(BackupRestored, "backup.restored", Change);

/// Why a backup, and with it everyone's personal data, leaves the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum DownloadReason {
    /// The site moves to another server
    Move,
    /// To keep it somewhere else
    Keep,
    /// Needs `reasonDetail`
    Other,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupDownloaded {
    pub(crate) actor: String,
    pub(crate) made_at: String,
    pub(crate) reason: DownloadReason,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reason_detail: Option<String>,
}

about_a_backup!(BackupDownloaded, "backup.downloaded", Personal);

#[derive(Serialize)]
pub(crate) struct ScheduleChanged {
    pub(crate) actor: String,
    pub(crate) changes: Vec<SettingChange>,
}

about_a_backup!(ScheduleChanged, "backup.schedule_changed", Change);
