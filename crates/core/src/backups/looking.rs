//! Finding backups that are not what they were, long before someone needs them.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

use super::{
    describe, in_background, inside, link_or_copy, room::identity, Backup, BackupError,
    BackupKind, BackupRecord, Backups, LastBackup, UNFINISHED,
};

impl Backups {
    /// Compare all earlier backups with what they were. `latest` has just been made, and gives
    /// its files to those whose own ones are damaged.
    pub async fn look_over(&self, latest: &Backup) -> Result<BackupRecord, BackupError> {
        let all = self.list().await?;
        let (own, latest) = (self.clone(), latest.clone());
        let checked = all.clone();
        let damaged = in_background(move || own.look_over_now(&checked, &latest)).await?;
        for id in &damaged {
            tracing::error!(backup = id, "A backup is damaged");
        }
        self.note(move |record| {
            record.damaged = damaged;
            record.without_damaged(&all);
        })
        .await
    }

    /// Someone wanted to use one that is damaged.
    pub async fn note_damaged(&self, id: &str) -> Result<BackupRecord, BackupError> {
        let (all, id) = (self.list().await?, id.to_string());
        self.note(move |record| {
            record.damaged.insert(id);
            record.without_damaged(&all);
        })
        .await
    }

    fn look_over_now(
        &self,
        all: &[Backup],
        latest: &Backup,
    ) -> Result<BTreeSet<String>, BackupError> {
        let newest = self.folder.join(&latest.id);
        let fresh: BTreeMap<_, _> =
            latest.files.iter().map(|file| (file.path.as_str(), &file.sha256)).collect();
        // Backups share most files, so each has to be read only once.
        let mut known = BTreeMap::new();
        for file in &latest.files {
            let path = newest.join(&file.path);
            if let Ok(found) = fs::metadata(&path) {
                known.insert(identity(&found, &path).0, file.sha256.clone());
            }
        }
        let mut damaged = BTreeSet::new();
        for backup in all.iter().filter(|backup| backup.id != latest.id) {
            let folder = self.folder.join(&backup.id);
            for file in std::iter::once(&backup.database).chain(&backup.files) {
                let path = folder.join(inside(&file.path)?);
                let shared = fs::metadata(&path)
                    .ok()
                    .and_then(|found| known.get(&identity(&found, &path).0).cloned());
                let found = match shared {
                    Some(sha256) => Some(sha256),
                    None => describe(&folder, &path, &|_| {}).ok().map(|found| {
                        if let Ok(own) = fs::metadata(&path) {
                            known.insert(identity(&own, &path).0, found.sha256.clone());
                        }
                        found.sha256
                    }),
                };
                if found.as_ref() == Some(&file.sha256) {
                    continue;
                }
                if !folder.exists() {
                    // Someone has deleted it just now.
                    break;
                }
                let whole = fresh.get(file.path.as_str()) == Some(&&file.sha256);
                if whole && replace(&newest.join(&file.path), &path).is_ok() {
                    tracing::warn!(backup = backup.id, file = file.path, "Repaired a backup");
                    continue;
                }
                damaged.insert(backup.id.clone());
                break;
            }
        }
        Ok(damaged)
    }
}

/// Never leaves half a file, even if the server stops in the middle.
fn replace(whole: &Path, damaged: &Path) -> io::Result<()> {
    let name = damaged.file_name().unwrap_or_default().to_string_lossy();
    let own = damaged.with_file_name(format!("{UNFINISHED}{name}"));
    if let Some(folder) = damaged.parent() {
        fs::create_dir_all(folder)?;
    }
    match fs::remove_file(&own) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    link_or_copy(whole, &own, None)?;
    fs::rename(own, damaged)
}

impl BackupRecord {
    /// What is damaged does not count as a backup.
    fn without_damaged(&mut self, all: &[Backup]) {
        self.damaged.retain(|id| all.iter().any(|backup| backup.id == *id));
        if self.succeeded.as_ref().is_some_and(|last| self.damaged.contains(&last.id)) {
            let whole = all.iter().find(|backup| {
                backup.kind == BackupKind::Automatic && !self.damaged.contains(&backup.id)
            });
            self.succeeded =
                whole.map(|backup| LastBackup { id: backup.id.clone(), at: backup.made_at });
        }
    }
}
