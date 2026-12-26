//! Whether there is room for a backup, and for going back to one.
//!
//! A disk that is full stops the site as well, so nothing begins that would fill it.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use super::{
    entries, files_below, in_background, Backup, BackupError, Backups, Disk, FILES, OBJECTS,
};

/// What a site needs to go on, on the disk that it works on.
pub const LEFT_FOR_SITE: u64 = 1024 * 1024 * 1024;

/// Of one disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub disk: Disk,
    /// What has to be free, together with what stays free for the site.
    pub needed: u64,
    pub free: u64,
}

impl Room {
    pub fn is_enough(&self) -> bool {
        self.free >= self.needed
    }
}

/// What going back to a backup takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestoreRoom {
    pub site: Room,
    /// For what was there before, if the backups are on another disk.
    pub backups: Option<Room>,
}

impl RestoreRoom {
    /// The disk that is too small, if there is one.
    pub fn lacking(&self) -> Option<Room> {
        [Some(self.site), self.backups].into_iter().flatten().find(|room| !room.is_enough())
    }
}

impl Backups {
    /// For the next backup of a database in this file.
    pub async fn room_to_make(&self, database: &Path) -> Result<Room, BackupError> {
        self.claim_to_write().await?;
        let latest = self.list().await?.into_iter().next();
        let (own, database) = (self.clone(), database.to_path_buf());
        in_background(move || {
            let files = own.new_files(own.storage.root(), latest.as_ref())?;
            own.room_for(size_of(&database)? + files)
        })
        .await
    }

    /// For a backup of what is not the site anymore, but still on its disk.
    pub(super) async fn room_to_keep(
        &self,
        database: &Path,
        files: &Path,
    ) -> Result<Room, BackupError> {
        self.claim_to_write().await?;
        let latest = self.list().await?.into_iter().next();
        let (own, database, files) = (self.clone(), database.to_path_buf(), files.to_path_buf());
        in_background(move || {
            let files = own.new_files(&files, latest.as_ref())?;
            own.room_for(size_of(&database)? + files)
        })
        .await
    }

    /// For the site to go back to a backup, and for keeping what was there before.
    pub async fn room_to_restore(
        &self,
        database: &Path,
        backup: &Backup,
    ) -> Result<RestoreRoom, BackupError> {
        let latest = self.list().await?.into_iter().next();
        let (own, backup, database) = (self.clone(), backup.clone(), database.to_path_buf());
        in_background(move || {
            let before = size_of(&database)?;
            let site = |size: u64| -> io::Result<Room> {
                let free = free_on(own.storage.root())?;
                Ok(Room { disk: Disk::Site, needed: size + LEFT_FOR_SITE, free })
            };
            if own.is_on_the_same_disk() {
                // Files are only linked. Both databases need a place.
                let site = site(backup.database.size + before)?;
                return Ok(RestoreRoom { site, backups: None });
            }
            let site = site(backup.size())?;
            let kept = before + own.new_files(own.storage.root(), latest.as_ref())?;
            Ok(RestoreRoom {
                site,
                backups: Some(own.room_for(kept)?),
            })
        })
        .await
    }

    /// What becomes free if someone deletes these backups. Files that the site or another
    /// backup has as well stay where they are.
    pub async fn frees(&self, backups: Vec<Backup>) -> Result<u64, BackupError> {
        let own = self.clone();
        in_background(move || {
            let mut links = BTreeMap::new();
            let mut freed = 0;
            for backup in &backups {
                let folder = own.folder.join(&backup.id);
                freed += backup.database.size;
                for file in files_below(&folder.join(FILES))? {
                    let (id, names, size) = identity(&fs::metadata(&file)?, &file);
                    let seen = links.entry(id).or_insert((0, names, size));
                    seen.0 += 1;
                }
            }
            let last = links.into_values().filter(|(seen, names, _)| seen == names);
            Ok(freed + last.map(|(_, _, size)| size).sum::<u64>())
        })
        .await
    }

    /// Only the disk that the site works on has to have something left.
    pub(super) fn room_for(&self, size: u64) -> Result<Room, BackupError> {
        let (disk, left) = if self.is_on_the_same_disk() {
            (Disk::Site, LEFT_FOR_SITE)
        } else {
            (Disk::Backups, 0)
        };
        Ok(Room { disk, needed: size + left, free: free_on(&self.folder)? })
    }

    /// Size of what a backup cannot share, neither with the site nor with the latest one.
    fn new_files(&self, root: &Path, latest: Option<&Backup>) -> io::Result<u64> {
        if self.is_on_the_same_disk() {
            return Ok(0);
        }
        let shared = latest.map(|latest| self.folder.join(&latest.id).join(FILES));
        let mut size = 0;
        for plugin in entries(root)? {
            for file in files_below(&plugin.path().join(OBJECTS))? {
                let below = file.strip_prefix(root).expect("it is below the root");
                if !shared
                    .as_ref()
                    .is_some_and(|shared| shared.join(below).exists())
                {
                    size += size_of(&file)?;
                }
            }
        }
        Ok(size)
    }
}

/// Someone may have deleted it just now.
fn size_of(file: &Path) -> io::Result<u64> {
    match fs::metadata(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
        found => Ok(found?.len()),
    }
}

/// What tells a file apart from others, how many names it has, and its size.
#[cfg(unix)]
pub(super) fn identity(file: &fs::Metadata, _path: &Path) -> ((u64, u64, PathBuf), u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (
        (file.dev(), file.ino(), PathBuf::new()),
        file.nlink(),
        file.len(),
    )
}

#[cfg(not(unix))]
pub(super) fn identity(file: &fs::Metadata, path: &Path) -> ((u64, u64, PathBuf), u64, u64) {
    ((0, 0, path.to_path_buf()), 1, file.len())
}

/// What the server may still use there.
#[cfg(unix)]
fn free_on(folder: &Path) -> io::Result<u64> {
    let disk = rustix::fs::statvfs(folder)?;
    Ok(disk.f_bavail * disk.f_frsize)
}

/// Going back to a backup only works on Linux, and a backup that fails leaves nothing.
#[cfg(not(unix))]
fn free_on(_folder: &Path) -> io::Result<u64> {
    Ok(u64::MAX)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::{ConnectionTrait, Database};

    use super::*;
    use crate::{random_id, BackupKind, RuntimeStorage, Seal};

    const KEY: &str = "0123456789abcdef0123456789abcdef";
    const PHOTO: u64 = 300_000;

    #[rstest]
    #[case::enough(10, 10, true)]
    #[case::one_byte_short(10, 9, false)]
    fn nothing_begins_that_does_not_fit(
        #[case] needed: u64,
        #[case] free: u64,
        #[case] expected: bool,
    ) {
        let room = |disk| Room { disk, needed, free };
        assert_eq!(room(Disk::Site).is_enough(), expected);
        let plenty = Room { disk: Disk::Site, needed: 0, free: 1 };
        let lacking = RestoreRoom { site: plenty, backups: Some(room(Disk::Backups)) }.lacking();
        assert_eq!(lacking.map(|room| room.disk), (!expected).then_some(Disk::Backups));
    }

    /// YEOLLIN_OTHER_DISK is a folder on another disk, if there is any.
    #[tokio::test]
    async fn shared_files_only_count_once() {
        let folder = tempfile::tempdir().unwrap();
        let database = folder.path().join("db.sqlite");
        let db = Database::connect(format!("sqlite://{}?mode=rwc", database.display()));
        let db = db.await.unwrap();
        db.execute_unprepared("CREATE TABLE notes (text TEXT)")
            .await
            .unwrap();
        let storage = RuntimeStorage::new(folder.path().join("storage"));
        storage.initialize().await.unwrap();
        let store = async |key: &str| {
            let source = folder.path().join("source");
            fs::write(&source, vec![7; PHOTO as usize]).unwrap();
            storage.store_file("media", key, source).await.unwrap();
        };
        store("photo1").await;
        let other = std::env::var_os("YEOLLIN_OTHER_DISK").map(PathBuf::from);
        let apart = other.is_some();
        let own = Backups::new(storage.clone(), other.map(|disk| disk.join(random_id())));
        let left = if apart { 0 } else { LEFT_FOR_SITE };
        let size = size_of(&database).unwrap();
        let copied = |photos: u64| if apart { photos * PHOTO } else { 0 };

        let room = own.room_to_make(&database).await.unwrap();
        assert_eq!(room.needed, left + size + copied(1));
        assert!(room.free > 0);
        let make = async || {
            own.make(&db, &Seal::new(KEY), BackupKind::Manual)
                .await
                .unwrap()
        };
        let first = make().await;
        assert_eq!(
            own.room_to_make(&database).await.unwrap().needed,
            left + size,
            "one is there"
        );
        store("photo2").await;
        assert_eq!(
            own.room_to_make(&database).await.unwrap().needed,
            left + size + copied(1)
        );
        let second = make().await;

        let room = own.room_to_restore(&database, &second).await.unwrap();
        if apart {
            assert_eq!(room.site.needed, LEFT_FOR_SITE + second.size());
            assert_eq!(room.backups.unwrap().needed, size);
        } else {
            assert_eq!(
                room.site.needed,
                LEFT_FOR_SITE + second.database.size + size
            );
            assert_eq!(room.backups, None);
        }

        let frees = async |backups: &[&Backup]| {
            own.frees(backups.iter().map(|own| (*own).clone()).collect())
                .await
                .unwrap()
        };
        let databases = first.database.size + second.database.size;
        assert_eq!(
            frees(&[&first]).await,
            first.database.size,
            "the other one has its photo"
        );
        assert_eq!(frees(&[&second]).await, second.database.size + copied(1));
        assert_eq!(frees(&[&first, &second]).await, databases + copied(2));
        // The site has deleted one, so only the backups have it.
        storage.remove_file("media", "photo1").await.unwrap();
        assert_eq!(frees(&[&first]).await, first.database.size);
        assert_eq!(
            frees(&[&first, &second]).await,
            databases + copied(2).max(PHOTO)
        );
        own.delete(&first.id).await.unwrap();
        own.delete(&second.id).await.unwrap();
    }
}
