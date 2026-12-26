//! Copies of the database and of every stored file, to go back to.
//!
//! A backup is a folder in the runtime storage with the database, the files, and
//! `backup.json`, which says what belongs to it and what each file has to contain. It gets
//! its name last, so a folder with a name is always whole.
//!
//! The server goes on while it makes one. Stored files are never written again, so a backup
//! only links to them where it can, and takes up little more room than the database.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, DbErr, Statement};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{random_id, RuntimeStorage, Seal, SealError, StorageError};

const FOLDER: &str = "backups";
const MANIFEST: &str = "backup.json";
const DATABASE: &str = "db.sqlite";
const FILES: &str = "files";
/// Begins the name of a folder that is not whole yet.
const UNFINISHED: &str = "unfinished-";
/// Every plugin keeps its files below this. See [`RuntimeStorage::object_path`].
const OBJECTS: &str = "objects";
/// The end of the name of a table that has the migrations of a plugin.
const VERSIONS: &str = "vespertide_version";
/// Only says whether the secrets of a backup can be read here.
const PROBE: &str = "yeollin";
const PROBE_PLACE: &str = "backup";
const FORMAT: u32 = 1;
const READ_AT_ONCE: usize = 128 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error(transparent)]
    Database(#[from] DbErr),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("a backup could not be described: {0}")]
    Format(#[from] serde_json::Error),
    #[error(transparent)]
    Seal(#[from] SealError),
    #[error("the backup is damaged: {0}")]
    Damaged(String),
    #[error("there is no such backup")]
    Unknown,
}

/// What led to a backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackupKind {
    Automatic,
    Manual,
    /// What was there until someone went back to another one.
    BeforeRestore,
}

/// One file of a backup, below its folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub format: u32,
    pub id: String,
    pub kind: BackupKind,
    pub made_at: chrono::DateTime<chrono::Utc>,
    /// The latest migration of the framework and of each plugin, by the name of their table.
    pub versions: BTreeMap<String, i64>,
    /// Can only be opened by a server with the same signing key.
    pub probe: String,
    pub database: BackupFile,
    pub files: Vec<BackupFile>,
}

impl Backup {
    /// Of everything in it, whether it takes up room of its own or not.
    pub fn size(&self) -> u64 {
        self.database.size + self.files.iter().map(|file| file.size).sum::<u64>()
    }

    /// Whether this server can read the secrets in it.
    pub fn has_key_of(&self, seal: &Seal) -> bool {
        seal.open(PROBE_PLACE, &self.probe).is_ok_and(|text| text == PROBE)
    }

    /// Tables of those whose migrations this database does not know yet. A newer version of
    /// the application has made the backup then.
    pub fn newer_than(&self, versions: &BTreeMap<String, i64>) -> Vec<&str> {
        let newer = self.versions.iter().filter(|(table, version)| {
            versions.get(*table).is_some_and(|known| known < *version)
        });
        newer.map(|(table, _)| table.as_str()).collect()
    }
}

/// The latest migration of the framework and of each plugin.
pub async fn migration_versions(
    db: &impl ConnectionTrait,
) -> Result<BTreeMap<String, i64>, DbErr> {
    let run = |sql: String| Statement::from_string(DbBackend::Sqlite, sql);
    let tables = "SELECT name FROM sqlite_master WHERE type = 'table'";
    let mut versions = BTreeMap::new();
    for row in db.query_all_raw(run(tables.to_string())).await? {
        let table: String = row.try_get_by_index(0)?;
        if !table.ends_with(VERSIONS) {
            continue;
        }
        let latest = format!(r#"SELECT MAX(version) FROM "{table}""#);
        let latest = db.query_one_raw(run(latest)).await?;
        if let Some(version) = latest.map(|row| row.try_get_by_index(0)).transpose()?.flatten() {
            versions.insert(table, version);
        }
    }
    Ok(versions)
}

/// Make a backup while others go on working.
pub async fn make_backup(
    db: &DatabaseConnection,
    storage: &RuntimeStorage,
    seal: &Seal,
    kind: BackupKind,
) -> Result<Backup, BackupError> {
    let id = random_id();
    let unfinished = folder(storage).join(format!("{UNFINISHED}{id}"));
    let made = fill(db, storage, seal, kind, &id, &unfinished).await;
    if made.is_err() {
        if let Err(error) = remove_folder(unfinished).await {
            tracing::warn!(%error, "Could not remove an unfinished backup");
        }
    }
    made
}

async fn fill(
    db: &DatabaseConnection,
    storage: &RuntimeStorage,
    seal: &Seal,
    kind: BackupKind,
    id: &str,
    to: &Path,
) -> Result<Backup, BackupError> {
    let made_at = chrono::Utc::now();
    let probe = seal.seal(PROBE_PLACE, PROBE)?;
    // Once before the database, as someone may delete a file in the meantime, and once after
    // it, as someone may add one. So it has whatever the database speaks of.
    link_files(storage, to).await?;
    let database = to.join(DATABASE);
    let copy = Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "VACUUM INTO ?",
        [database.to_string_lossy().into_owned().into()],
    );
    db.execute_raw(copy).await?;
    link_files(storage, to).await?;
    let versions = migration_versions(db).await?;

    let (id, from) = (id.to_string(), to.to_path_buf());
    let last = folder(storage).join(&id);
    in_background(move || {
        let backup = Backup {
            format: FORMAT,
            kind,
            made_at,
            versions,
            probe,
            database: describe(&from, &from.join(DATABASE))?,
            files: files_below(&from.join(FILES))?
                .iter()
                .map(|file| describe(&from, file))
                .collect::<Result<_, _>>()?,
            id,
        };
        let manifest = fs::File::create(from.join(MANIFEST))?;
        serde_json::to_writer(&manifest, &backup)?;
        manifest.sync_all()?;
        fs::File::open(from.join(DATABASE))?.sync_all()?;
        fs::rename(&from, &last)?;
        Ok(backup)
    })
    .await
}

/// Every whole backup, the latest first. One that cannot be read is left out, and logged.
pub async fn list_backups(storage: &RuntimeStorage) -> Result<Vec<Backup>, BackupError> {
    let folder = folder(storage);
    in_background(move || {
        let mut backups = vec![];
        for entry in entries(&folder)? {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(UNFINISHED) {
                continue;
            }
            match read(&entry.path()) {
                Ok(backup) if backup.id == name => backups.push(backup),
                Ok(_) => tracing::warn!(name, "A backup is in the folder of another one"),
                Err(error) => tracing::warn!(name, %error, "Could not read a backup"),
            }
        }
        backups.sort_by(|a, b| (b.made_at, &b.id).cmp(&(a.made_at, &a.id)));
        Ok(backups)
    })
    .await
}

/// Compare everything in a backup with what it was. Nobody should go back to a damaged one.
pub async fn check_backup(storage: &RuntimeStorage, id: &str) -> Result<Backup, BackupError> {
    let folder = folder_of(storage, id)?;
    in_background(move || {
        let backup = read(&folder)?;
        for file in std::iter::once(&backup.database).chain(&backup.files) {
            let path = folder.join(inside(&file.path)?);
            let found = describe(&folder, &path)
                .map_err(|_| BackupError::Damaged(format!("{} is missing", file.path)))?;
            if found != *file {
                return Err(BackupError::Damaged(format!("{} has changed", file.path)));
            }
        }
        Ok(backup)
    })
    .await
}

/// Delete a backup. Files that the site or another backup has stay there.
pub async fn delete_backup(storage: &RuntimeStorage, id: &str) -> Result<(), BackupError> {
    let last = folder_of(storage, id)?;
    // It is not a backup anymore from now on, even if the server stops in the middle.
    let going = folder(storage).join(format!("{UNFINISHED}{id}"));
    in_background({
        let going = going.clone();
        move || match fs::rename(last, going) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Err(BackupError::Unknown),
            moved => Ok(moved?),
        }
    })
    .await?;
    remove_folder(going).await
}

/// Remove what is left of backups that the server has not finished. Call it before it makes
/// any.
pub async fn remove_unfinished_backups(storage: &RuntimeStorage) -> Result<(), BackupError> {
    let folder = folder(storage);
    in_background(move || {
        for entry in entries(&folder)? {
            if entry.file_name().to_string_lossy().starts_with(UNFINISHED) {
                fs::remove_dir_all(entry.path())?;
            }
        }
        Ok(())
    })
    .await
}

fn folder(storage: &RuntimeStorage) -> PathBuf {
    storage.root().join(FOLDER)
}

/// IDs come from people, so they must not lead anywhere else.
fn folder_of(storage: &RuntimeStorage, id: &str) -> Result<PathBuf, BackupError> {
    let is_id = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let folder = folder(storage).join(id);
    if is_id && folder.is_dir() {
        Ok(folder)
    } else {
        Err(BackupError::Unknown)
    }
}

/// A path of a manifest, which may come from another server.
fn inside(path: &str) -> Result<&Path, BackupError> {
    let path = Path::new(path);
    if path.components().all(|part| matches!(part, Component::Normal(_))) {
        Ok(path)
    } else {
        Err(BackupError::Damaged(format!("{} leads out of it", path.display())))
    }
}

fn read(folder: &Path) -> Result<Backup, BackupError> {
    let backup: Backup = serde_json::from_slice(&fs::read(folder.join(MANIFEST))?)?;
    if backup.format != FORMAT {
        return Err(BackupError::Damaged(format!("its format is {}", backup.format)));
    }
    Ok(backup)
}

/// Bring every stored file that a backup does not have yet into it.
async fn link_files(storage: &RuntimeStorage, to: &Path) -> Result<(), BackupError> {
    let (root, to) = (storage.root().to_path_buf(), to.join(FILES));
    in_background(move || {
        fs::create_dir_all(&to)?;
        for plugin in entries(&root)? {
            let objects = plugin.path().join(OBJECTS);
            for file in files_below(&objects)? {
                let below = file.strip_prefix(&root).expect("it is below the root");
                let copy = to.join(below);
                if copy.exists() {
                    continue;
                }
                fs::create_dir_all(copy.parent().expect("it is in a folder"))?;
                match link_or_copy(&file, &copy) {
                    // Someone has deleted it just now.
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    linked => linked?,
                }
            }
        }
        Ok(())
    })
    .await
}

/// Not every file system has links.
fn link_or_copy(from: &Path, to: &Path) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => fs::copy(from, to).map(drop),
        linked => linked,
    }
}

/// Everything in a folder, or nothing if it is not there.
fn entries(folder: &Path) -> io::Result<Vec<fs::DirEntry>> {
    match fs::read_dir(folder) {
        Ok(found) => found.collect(),
        Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => Ok(vec![]),
        Err(error) => Err(error),
    }
}

/// Every file below a folder, in a fixed order.
fn files_below(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = vec![];
    for entry in entries(folder)? {
        if entry.file_type()?.is_dir() {
            files.extend(files_below(&entry.path())?);
        } else {
            files.push(entry.path());
        }
    }
    files.sort();
    Ok(files)
}

fn describe(folder: &Path, file: &Path) -> io::Result<BackupFile> {
    let mut hash = Sha256::new();
    let mut open = fs::File::open(file)?;
    let mut buffer = vec![0; READ_AT_ONCE];
    let mut size = 0;
    loop {
        let count = open.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
        size += count as u64;
    }
    let below = file.strip_prefix(folder).expect("it is in the backup");
    let names = below.iter().map(|name| name.to_string_lossy());
    Ok(BackupFile {
        path: names.collect::<Vec<_>>().join("/"),
        size,
        sha256: data_encoding::HEXLOWER.encode(&hash.finalize()),
    })
}

async fn remove_folder(folder: PathBuf) -> Result<(), BackupError> {
    in_background(move || match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    })
    .await
}

/// Files can be large, and others wait for the server.
async fn in_background<Output: Send + 'static>(
    work: impl FnOnce() -> Result<Output, BackupError> + Send + 'static,
) -> Result<Output, BackupError> {
    tokio::task::spawn_blocking(work).await.map_err(io::Error::other)?
}
