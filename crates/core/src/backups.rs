//! Copies of the database and of every stored file, to go back to.
//!
//! A backup is a folder with the database, the files, and `backup.json`, which says what
//! belongs to it and what each file has to contain. It gets its name last, so a folder with a
//! name is always whole.
//!
//! The server goes on while it makes one. Stored files are never written again, so a backup
//! only links to them, and takes up little more room than the database. On another disk it
//! needs a copy, but all backups there share it. The last one that goes takes it along.

mod folder;
mod looking;
mod packing;
mod record;
mod restoring;
mod room;
mod work;

pub use packing::*;
pub use record::*;
pub use restoring::*;
pub use room::*;
pub use work::*;

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, DbErr, Statement};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    newer_migrations, random_id, ErasureError, RuntimeStorage, Seal, SealError, StorageError,
};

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
    #[error(transparent)]
    Erasure(#[from] ErasureError),
    #[error("the backup is damaged: {0}")]
    Damaged(String),
    #[error("there is no such backup")]
    Unknown,
    /// Such as when its disk is not there. The server must not write to the wrong one then.
    #[error("the folder for backups is not the one that was there before")]
    FolderMissing,
    #[error("the folder has the backups of another server")]
    FolderOfAnother,
    /// Such as one that someone else has made on the server, or one on a disk that is read-only.
    #[error("the account of the server may not read or write the folder for backups")]
    FolderRefused,
    #[error("a newer version of the application has made the backup")]
    Newer,
    /// A restore would delete it. With the room that it takes, if there is not enough.
    #[error("what was there before the last restore has no backup yet")]
    PreviousWaits(Option<Room>),
    #[error("there is not enough room: {} bytes are free, and {} are needed", .0.free, .0.needed)]
    NoRoom(Room),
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

/// A plugin of the server that has made a backup. Another server may not have it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPlugin {
    pub name: String,
    pub title: String,
    pub title_ko: String,
    /// Whether it handles personal data of visitors.
    pub personal_data: bool,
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
    /// The one that has made it. Only that one knows what was erased since.
    pub server: String,
    /// The latest migration of the framework and of each plugin, by the name of their table.
    pub versions: BTreeMap<String, i64>,
    pub plugins: Vec<BackupPlugin>,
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
        seal.open(PROBE_PLACE, &self.probe)
            .is_ok_and(|text| text == PROBE)
    }

}

/// The latest migration of the framework and of each plugin.
pub async fn migration_versions(db: &impl ConnectionTrait) -> Result<BTreeMap<String, i64>, DbErr> {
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
        if let Some(version) = latest
            .map(|row| row.try_get_by_index(0))
            .transpose()?
            .flatten()
        {
            versions.insert(table, version);
        }
    }
    Ok(versions)
}

/// The files of a site, and where its backups are.
#[derive(Clone, Debug)]
pub struct Backups {
    storage: RuntimeStorage,
    folder: PathBuf,
    /// Whether someone has chosen the folder.
    is_chosen: bool,
    /// Whether it only reads, also what another server has made.
    reads_any: bool,
    plugins: Arc<Vec<BackupPlugin>>,
    known: Arc<BTreeMap<String, i64>>,
    work: Arc<Work>,
}

impl Backups {
    /// Beside the files, unless there is a `folder` for them, such as one on another disk.
    pub fn new(storage: RuntimeStorage, folder: Option<PathBuf>) -> Self {
        let is_chosen = folder.is_some();
        let folder = folder.unwrap_or_else(|| storage.root().join(FOLDER));
        Self {
            storage,
            folder,
            is_chosen,
            reads_any: false,
            plugins: Arc::default(),
            known: Arc::default(),
            work: Arc::default(),
        }
    }

    /// What the server consists of, for those who open a backup elsewhere.
    #[must_use]
    pub fn with_plugins(self, plugins: Vec<BackupPlugin>) -> Self {
        Self { plugins: Arc::new(plugins), ..self }
    }

    /// The latest migration of the framework and of each plugin that the application has, by
    /// the name of their table.
    #[must_use]
    pub fn with_migrations(self, known: BTreeMap<String, i64>) -> Self {
        Self { known: Arc::new(known), ..self }
    }

    /// Whether a newer version of the application has made a backup. What the database says
    /// does not matter, as that version may have changed it as well.
    pub fn is_newer(&self, backup: &Backup) -> bool {
        !newer_migrations(&backup.versions, &self.known).is_empty()
    }

    /// To look at the backups of another server, and to go back to one, without taking over its
    /// folder. Do not make or delete any with this.
    #[must_use]
    pub fn of_any_server(self) -> Self {
        Self { reads_any: true, ..self }
    }

    /// Those that a backup has data of and this server does not have.
    pub fn missing_plugins<'a>(&self, backup: &'a Backup) -> Vec<&'a BackupPlugin> {
        let is_here = |name: &str| self.plugins.iter().any(|own| own.name == name);
        backup.plugins.iter().filter(|plugin| !is_here(&plugin.name)).collect()
    }

    /// Whether this server has made a backup. If not, nobody here knows what was erased since.
    pub async fn is_from_here(&self, backup: &Backup) -> Result<bool, BackupError> {
        let (own, server) = (self.clone(), backup.server.clone());
        in_background(move || Ok(own.server_id()? == Some(server))).await
    }

    /// What the site has now.
    pub fn storage(&self) -> &RuntimeStorage {
        &self.storage
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Make a backup while others go on working.
    pub async fn make(
        &self,
        db: &DatabaseConnection,
        seal: &Seal,
        kind: BackupKind,
    ) -> Result<Backup, BackupError> {
        let own = Unnamed {
            id: random_id(),
            kind,
            made_at: chrono::Utc::now(),
            probe: seal.seal(PROBE_PLACE, PROBE)?,
        };
        self.claim_to_write().await?;
        let files = self.storage.root().to_path_buf();
        // Once before the database, as someone may delete a file in the meantime, and once
        // after it, as someone may add one. So it has whatever the database speaks of.
        let made = async {
            self.bring_files(&files, &own).await?;
            let copy = self.unfinished(&own).join(DATABASE);
            copy_database(db, &copy).await?;
            check_database(&copy).await?;
            self.bring_files(&files, &own).await?;
            self.complete(&own, migration_versions(db).await?, &files).await
        };
        self.or_nothing(&own, made.await).await
    }

    /// Leave nothing behind of a backup that failed. If the folder is why, that is what people
    /// have to know, whatever the database or the disk calls it.
    async fn or_nothing(
        &self,
        own: &Unnamed,
        made: Result<Backup, BackupError>,
    ) -> Result<Backup, BackupError> {
        let Err(error) = made else { return made };
        if let Err(error) = remove_folder(self.unfinished(own)).await {
            tracing::warn!(%error, "Could not remove an unfinished backup");
        }
        if let Err(refused @ BackupError::FolderRefused) = self.claim_to_write().await {
            tracing::warn!(%error, "The folder for backups cannot be written to anymore");
            return Err(refused);
        }
        Err(error)
    }

    fn unfinished(&self, own: &Unnamed) -> PathBuf {
        self.folder.join(format!("{UNFINISHED}{}", own.id))
    }

    /// Bring every file below `root` into a backup that it does not have yet.
    async fn bring_files(&self, root: &Path, own: &Unnamed) -> Result<(), BackupError> {
        let latest = self
            .list()
            .await?
            .first()
            .map(|latest| self.folder.join(&latest.id));
        let (root, folder) = (root.to_path_buf(), self.unfinished(own));
        in_background(move || {
            folder::make_private(&folder)?;
            let to = folder.join(FILES);
            fs::create_dir_all(&to)?;
            for plugin in entries(&root)? {
                for file in files_below(&plugin.path().join(OBJECTS))? {
                    let below = file.strip_prefix(&root).expect("it is below the root");
                    let copy = to.join(below);
                    if copy.exists() {
                        continue;
                    }
                    fs::create_dir_all(copy.parent().expect("it is in a folder"))?;
                    let shared = latest.as_ref().map(|latest| latest.join(FILES).join(below));
                    match link_or_copy(&file, &copy, shared.as_deref()) {
                        // Someone has deleted it just now.
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                        brought => brought?,
                    }
                }
            }
            Ok(())
        })
        .await
    }

    /// Describe what is there of a backup, and give it its name. Its files are from `root`.
    async fn complete(
        &self,
        own: &Unnamed,
        versions: BTreeMap<String, i64>,
        root: &Path,
    ) -> Result<Backup, BackupError> {
        let (from, last) = (self.unfinished(own), self.folder.join(&own.id));
        let latest = self.list().await?.into_iter().next();
        let (own, root, plugins) = (own.clone(), root.to_path_buf(), self.plugins.to_vec());
        let site = self.clone();
        in_background(move || {
            let known = latest.map(|latest| latest.files).unwrap_or_default();
            let known = known.into_iter().map(|file| (file.path.clone(), file));
            let known: BTreeMap<_, _> = known.collect();
            let files = files_below(&from.join(FILES))?;
            let files = files.iter().map(|file| {
                let found = describe(&from, file, &|_| {})?;
                match known.get(&found.path) {
                    Some(before) if *before != found => take_original(&from, file, &root, before),
                    _ => Ok(found),
                }
            });
            let backup = Backup {
                format: FORMAT,
                id: own.id,
                kind: own.kind,
                made_at: own.made_at,
                server: site.server_id()?.unwrap_or_default(),
                versions,
                plugins,
                probe: own.probe,
                database: describe(&from, &from.join(DATABASE), &|_| {})?,
                files: files.collect::<Result<_, _>>()?,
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
    pub async fn list(&self) -> Result<Vec<Backup>, BackupError> {
        self.claim().await?;
        let folder = self.folder.clone();
        in_background(move || {
            let mut backups = vec![];
            for entry in entries(&folder)? {
                let name = entry.file_name().to_string_lossy().into_owned();
                // Such as one that is not whole yet, or `lost+found` of a disk.
                if !is_id(&name) || !entry.path().is_dir() {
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

    /// What is known of a backup, without looking at its files.
    pub async fn find(&self, id: &str) -> Result<Backup, BackupError> {
        self.claim().await?;
        let folder = self.folder_of(id)?;
        in_background(move || read(&folder)).await
    }

    /// Compare everything in a backup with what it was. Nobody should go back to a damaged one.
    pub async fn check(&self, id: &str) -> Result<Backup, BackupError> {
        self.claim().await?;
        let (own, folder) = (self.clone(), self.folder_of(id)?);
        in_background(move || check_now(&folder, &|bytes| own.advance(bytes))).await
    }

    /// Delete a backup. Files that the site or another backup has stay there.
    pub async fn delete(&self, id: &str) -> Result<(), BackupError> {
        self.claim_to_write().await?;
        let last = self.folder_of(id)?;
        // It is not a backup anymore from now on, even if the server stops in the middle.
        let going = self.folder.join(format!("{UNFINISHED}{id}"));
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
    pub async fn remove_unfinished(&self) -> Result<(), BackupError> {
        if !self.is_in_use() {
            return Ok(());
        }
        self.claim().await?;
        let folder = self.folder.clone();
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

    /// Remove backups that nobody can read anymore, as nobody could delete them otherwise and
    /// they still have everyone's data. Nothing says when they were made, only their folder.
    pub async fn remove_unreadable(
        &self,
        until: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), BackupError> {
        self.claim().await?;
        let folder = self.folder.clone();
        in_background(move || {
            for entry in entries(&folder)? {
                let name = entry.file_name().to_string_lossy().into_owned();
                // Someone may have put something else there.
                let is_ours = name.len() == random_id().len() && is_id(&name);
                if !is_ours || read(&entry.path()).is_ok_and(|backup| backup.id == name) {
                    continue;
                }
                if chrono::DateTime::<chrono::Utc>::from(entry.metadata()?.modified()?) <= until {
                    tracing::warn!(name, "Removed a backup that nobody can read");
                    fs::remove_dir_all(entry.path())?;
                }
            }
            Ok(())
        })
        .await
    }

    /// IDs come from people, so they must not lead anywhere else.
    fn folder_of(&self, id: &str) -> Result<PathBuf, BackupError> {
        let folder = self.folder.join(id);
        if is_id(id) && folder.is_dir() {
            Ok(folder)
        } else {
            Err(BackupError::Unknown)
        }
    }
}

/// What is known of a backup before its files are.
#[derive(Clone)]
struct Unnamed {
    id: String,
    kind: BackupKind,
    made_at: chrono::DateTime<chrono::Utc>,
    probe: String,
}

fn is_id(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// `seen` hears of every byte that it has read.
fn check_now(folder: &Path, seen: &dyn Fn(u64)) -> Result<Backup, BackupError> {
    let backup = read(folder)?;
    for file in std::iter::once(&backup.database).chain(&backup.files) {
        let path = folder.join(inside(&file.path)?);
        let found = describe(folder, &path, seen)
            .map_err(|_| BackupError::Damaged(format!("{} is missing", file.path)))?;
        if found != *file {
            return Err(BackupError::Damaged(format!("{} has changed", file.path)));
        }
    }
    Ok(backup)
}

/// Stored files never change, so a copy that differs from the one of the latest backup is
/// damaged. The site may still have the original. If it does not, the backup has what the site
/// has, as nothing better is left.
fn take_original(
    folder: &Path,
    copy: &Path,
    root: &Path,
    before: &BackupFile,
) -> io::Result<BackupFile> {
    let below = copy.strip_prefix(folder.join(FILES)).expect("it is in the backup");
    let original = root.join(below);
    if describe(root, &original, &|_| {}).is_ok_and(|found| found.sha256 == before.sha256) {
        fs::remove_file(copy)?;
        fs::copy(original, copy)?;
        fs::File::open(copy)?.sync_all()?;
    } else {
        tracing::error!(file = before.path, "A stored file is not what it was");
    }
    describe(folder, copy, &|_| {})
}

/// Whether SQLite can work with a copy that it has just made.
async fn check_database(copy: &Path) -> Result<(), BackupError> {
    let db = Database::connect(format!("sqlite://{}?mode=ro", copy.display())).await?;
    let checked = check_open(&db).await;
    db.close().await?;
    checked
}

async fn check_open(db: &DatabaseConnection) -> Result<(), BackupError> {
    let check = Statement::from_string(DbBackend::Sqlite, "PRAGMA integrity_check(1)");
    let answer: String = match db.query_one_raw(check).await? {
        Some(row) => row.try_get_by_index(0)?,
        None => String::new(),
    };
    if answer == "ok" {
        Ok(())
    } else {
        Err(BackupError::Damaged(format!("the database: {answer}")))
    }
}

/// The whole database as of now, also what is not in its file yet.
async fn copy_database(db: &DatabaseConnection, to: &Path) -> Result<(), DbErr> {
    let path = to.to_string_lossy().into_owned();
    let copy = Statement::from_sql_and_values(DbBackend::Sqlite, "VACUUM INTO ?", [path.into()]);
    db.execute_raw(copy).await?;
    Ok(())
}

/// A path of a manifest, which may come from another server.
fn inside(path: &str) -> Result<&Path, BackupError> {
    let path = Path::new(path);
    if path
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        Ok(path)
    } else {
        Err(BackupError::Damaged(format!(
            "{} leads out of it",
            path.display()
        )))
    }
}

fn read(folder: &Path) -> Result<Backup, BackupError> {
    let backup: Backup = serde_json::from_slice(&fs::read(folder.join(MANIFEST))?)?;
    if backup.format != FORMAT {
        return Err(BackupError::Damaged(format!(
            "its format is {}",
            backup.format
        )));
    }
    Ok(backup)
}

/// The same file in another place. Links do not lead to another disk, and not every file
/// system has them. `shared` is where an earlier copy may be.
fn link_or_copy(from: &Path, to: &Path, shared: Option<&Path>) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {}
        linked => return linked,
    }
    if let Some(shared) = shared {
        let same = fs::metadata(shared)
            .is_ok_and(|own| fs::metadata(from).is_ok_and(|other| own.len() == other.len()));
        if same && fs::hard_link(shared, to).is_ok() {
            return Ok(());
        }
    }
    fs::copy(from, to)?;
    fs::File::open(to)?.sync_all()
}

/// Everything in a folder, or nothing if it is not there.
fn entries(folder: &Path) -> io::Result<Vec<fs::DirEntry>> {
    match fs::read_dir(folder) {
        Ok(found) => found.collect(),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(vec![])
        }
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

fn describe(folder: &Path, file: &Path, seen: &dyn Fn(u64)) -> io::Result<BackupFile> {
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
        seen(count as u64);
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
    tokio::task::spawn_blocking(work)
        .await
        .map_err(io::Error::other)?
}
