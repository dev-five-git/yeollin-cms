//! What the server remembers of its backups.
//!
//! It is with the files of the site and not in the database, which goes back with a restore.
//! It is not with the backups either, whose disk may not be there.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::PoisonError,
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{folder, in_background, Backup, BackupError, Backups, Room};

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

/// What became of the data that a site had before a restore.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "as", content = "id")]
pub enum PreviousState {
    /// The server is about to make a backup of it.
    New,
    /// That did not work, and the server tries again.
    Waits,
    /// Nobody can read it, so there will be no backup.
    Unreadable,
    Backup(String),
}

/// What people should know after a restore.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Aftermath {
    pub at: DateTime<Utc>,
    pub previous: PreviousState,
    /// Plugins whose newer records could not be brought over.
    pub lost: Vec<String>,
}

impl Aftermath {
    /// Whether there can still be a backup of what was there before.
    pub fn is_open(&self) -> bool {
        matches!(self.previous, PreviousState::New | PreviousState::Waits)
    }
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
    /// When the automatic backup began that is not over. If nobody makes one, the server has
    /// stopped in the middle.
    pub began: Option<DateTime<Utc>>,
    /// Whether the backups were on another disk when someone could look last.
    pub is_apart: bool,
    /// The latest restore, if it did not work.
    pub restore: Option<(DateTime<Utc>, RestoreFailure)>,
    /// Of restores, the latest last.
    pub aftermaths: Vec<Aftermath>,
    /// The migrations that the application has had when it last started.
    pub versions: BTreeMap<String, i64>,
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

    /// The site has gone back to a backup. If someone has changed their mind that way, it has
    /// everything again that was lost then.
    pub fn has_restored(&mut self, backup: &str, lost: Vec<String>) {
        self.aftermaths.retain(|own| match &own.previous {
            PreviousState::New | PreviousState::Waits => false,
            PreviousState::Unreadable => true,
            PreviousState::Backup(id) => id != backup,
        });
        self.aftermaths.push(Aftermath { at: Utc::now(), previous: PreviousState::New, lost });
    }

    /// What has become of the data from before the latest restore.
    pub(super) fn previous_is(&mut self, previous: PreviousState) {
        if let Some(own) = self.aftermaths.iter_mut().find(|own| own.is_open()) {
            own.previous = previous;
        }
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

    /// Whether the backups are on another disk than the site, as far as anyone knows. An empty
    /// folder where a disk was does not say.
    pub async fn is_apart(&self) -> Result<bool, BackupError> {
        let known = self.record().await?.is_apart;
        if self.claim().await.is_err() {
            return Ok(known);
        }
        let is_apart = !self.is_on_the_same_disk();
        if is_apart != known {
            self.note(move |record| record.is_apart = is_apart).await?;
        }
        Ok(is_apart)
    }

    /// Whether a newer version of the application has made a backup.
    pub async fn is_newer(&self, backup: &Backup) -> Result<bool, BackupError> {
        Ok(!backup.newer_than(&self.record().await?.versions).is_empty())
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
