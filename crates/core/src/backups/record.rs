//! What the server remembers of its backups.
//!
//! It is with the files of the site and not in the database, which goes back with a restore.
//! It is not with the backups either, whose disk may not be there.

use std::{collections::BTreeSet, sync::PoisonError};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{folder, in_background, BackupError, Backups, Room};

const RECORD: &str = "backup-record.json";

/// An automatic backup that can be used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastBackup {
    pub id: String,
    pub at: DateTime<Utc>,
}

/// Which disk is too small.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Disk {
    /// Where the site works.
    Site,
    /// Another one that only has the backups.
    Backups,
}

/// Why there is no backup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "reason")]
pub enum BackupFailure {
    NoRoom { disk: Disk, needed: u64, free: u64 },
    FolderMissing,
    FolderOfAnother,
    /// The log says more.
    Other,
}

/// Why the site still has what it had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RestoreFailure {
    /// Reading the backup, or putting it in its place.
    Reading,
    /// The server did not start with it.
    Starting,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupRecord {
    /// The latest automatic backup that worked and is not damaged.
    pub succeeded: Option<LastBackup>,
    /// How many automatic ones have failed since.
    pub failures: u32,
    /// Why the latest of them did.
    pub failure: Option<BackupFailure>,
    /// Backups that are not what they were.
    pub damaged: BTreeSet<String>,
    /// Automatic backups that were due before that are over, whether they worked or not.
    pub looked_at: Option<DateTime<Utc>>,
    /// The latest restore, if it did not work.
    pub restore: Option<(DateTime<Utc>, RestoreFailure)>,
}

impl BackupRecord {
    pub fn has_worked(&mut self, id: &str, at: DateTime<Utc>) {
        self.succeeded = Some(LastBackup { id: id.to_string(), at });
        self.failures = 0;
        self.failure = None;
    }

    pub fn has_failed(&mut self, failure: BackupFailure) {
        self.failures = self.failures.saturating_add(1);
        self.failure = Some(failure);
    }
}

impl BackupFailure {
    pub fn of(error: &BackupError) -> Self {
        match error {
            BackupError::FolderMissing => Self::FolderMissing,
            BackupError::FolderOfAnother => Self::FolderOfAnother,
            BackupError::NoRoom(Room { disk, needed, free }) => {
                Self::NoRoom { disk: *disk, needed: *needed, free: *free }
            }
            _ => Self::Other,
        }
    }
}

impl Backups {
    /// Also while the folder of the backups is not there.
    pub async fn record(&self) -> Result<BackupRecord, BackupError> {
        let own = self.clone();
        in_background(move || own.read_record()).await
    }

    /// Change the record, and answer what it is then.
    pub async fn note(
        &self,
        change: impl FnOnce(&mut BackupRecord) + Send + 'static,
    ) -> Result<BackupRecord, BackupError> {
        let own = self.clone();
        in_background(move || {
            let _alone = own.work.record.lock().unwrap_or_else(PoisonError::into_inner);
            let before = own.read_record()?;
            let mut record = before.clone();
            change(&mut record);
            if record != before {
                folder::write(&own.storage.root().join(RECORD), &record)?;
            }
            Ok(record)
        })
        .await
    }

    /// Someone may have changed it by hand. That must not keep the site from having backups.
    fn read_record(&self) -> Result<BackupRecord, BackupError> {
        match folder::read(&self.storage.root().join(RECORD)) {
            Err(BackupError::Format(error)) => {
                tracing::warn!(%error, "Nobody can read what the server knew of its backups");
                Ok(BackupRecord::default())
            }
            found => Ok(found?.unwrap_or_default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RuntimeStorage;

    #[tokio::test]
    async fn the_server_remembers_without_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("disk");
        let own = Backups::new(RuntimeStorage::new(folder.path()), Some(missing));
        assert_eq!(own.record().await.unwrap(), BackupRecord::default());
        let at = Utc::now();
        own.note(move |record| record.has_worked("first", at)).await.unwrap();
        let failure = || BackupFailure::of(&BackupError::FolderMissing);
        for _ in 0..2 {
            own.note(move |record| record.has_failed(failure())).await.unwrap();
        }
        let record = own.record().await.unwrap();
        assert_eq!(record.succeeded.as_ref().map(|last| last.at), Some(at));
        assert_eq!((record.failures, record.failure), (2, Some(BackupFailure::FolderMissing)));
        let record = own.note(move |record| record.has_worked("second", at)).await.unwrap();
        assert_eq!((record.failures, record.failure), (0, None));

        std::fs::write(folder.path().join(RECORD), "{").unwrap();
        assert_eq!(own.record().await.unwrap(), BackupRecord::default());
    }
}
