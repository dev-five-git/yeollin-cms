//! Going back to a backup.
//!
//! Nothing can take the place of a database that is open. So the server only gets everything
//! ready while it runs, and writes a plan. It starts again then, and follows the plan before
//! it opens the database: what is there steps aside, and the backup takes its place, by
//! renaming alone. The plan says how far it is, so that a server which stops in between goes
//! on where it was. If it cannot start with the backup, everything steps back.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

use sea_orm::{DatabaseConnection, DbErr};
use serde::{Deserialize, Serialize};

use super::{
    check_open, copy_database, entries, in_background, link_or_copy, migration_versions, Backup,
    BackupError, BackupKind, Backups, PreviousState, RestoreStep, Unnamed, DATABASE, FILES, OBJECTS,
    PROBE, PROBE_PLACE,
};
use crate::{random_id, Seal};

const PLAN: &str = "restore.json";
const LOCK: &str = "restore.lock";
const FOLDER: &str = "restore";
const NEXT: &str = "next";
const PREVIOUS: &str = "previous";
/// What SQLite keeps beside a database. They only fit the one that they were made for.
const COMPANIONS: [&str; 3] = ["-journal", "-wal", "-shm"];
/// How long the server may take to start again. Whoever forgets about it for longer would lose
/// everything since then on some day.
const READY_FOR: chrono::Duration = chrono::Duration::days(1);
/// How often the server tries to start with a backup. The first time may have been cut off.
const TRIES: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Stage {
    /// Everything is ready, and nothing has changed yet.
    Ready,
    /// The backup may have taken its place.
    Trying,
    /// The server works with the backup. What was there before is not a backup yet.
    Done,
    /// The same, but nobody can read what was there before.
    Lost,
    /// Not ready yet, or over. Nobody follows it, and what is there for it has to go.
    Void,
}

/// What someone has asked for, for as long as it is not over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Restore {
    pub backup: String,
    /// When the backup was made.
    pub since: chrono::DateTime<chrono::Utc>,
    /// Username of the administrator, or nobody for a command on the server.
    pub asked_by: Option<String>,
    pub asked_at: chrono::DateTime<chrono::Utc>,
    /// Whether this server has made the backup.
    #[serde(default)]
    pub is_from_here: bool,
    stage: Stage,
    tries: u32,
}

impl Restore {
    fn is_over(&self) -> bool {
        self.stage == Stage::Void || self.is_forgotten()
    }

    fn is_forgotten(&self) -> bool {
        self.stage == Stage::Ready && chrono::Utc::now() - self.asked_at > READY_FOR
    }
}

/// What the server finds when it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Begun {
    Nothing,
    /// It starts with the backup. Call [`SiteBackups::settle`] once it works, or
    /// [`SiteBackups::undo`] and start again if it does not.
    Restored(Restore),
    /// It could not start with the backup, so everything is as it was.
    Undone(Restore),
    /// It works with the backup already. Call [`SiteBackups::keep_previous`].
    Settled,
}

/// What a site has, and the backups that can take its place.
#[derive(Clone, Debug)]
pub struct SiteBackups {
    pub database: PathBuf,
    pub backups: Backups,
}

/// Something that a backup replaces.
struct Part {
    live: PathBuf,
    next: PathBuf,
    previous: PathBuf,
}

impl SiteBackups {
    /// Make a backup, unless that would fill the disk.
    pub async fn make(
        &self,
        db: &DatabaseConnection,
        seal: &Seal,
        kind: BackupKind,
    ) -> Result<Backup, BackupError> {
        let room = self.backups.room_to_make(&self.database).await?;
        if !room.is_enough() {
            return Err(BackupError::NoRoom(room));
        }
        self.backups.make(db, seal, kind).await
    }

    /// Get everything ready. The backup is used once the server starts again. The seal is of no
    /// use unless something of the last restore still has to become a backup.
    pub async fn plan(
        &self,
        id: &str,
        asked_by: Option<String>,
        seal: Option<&Seal>,
    ) -> Result<Restore, BackupError> {
        self.backups.reach(RestoreStep::Checking);
        self.make_way(seal).await?;
        // It reads everything once, and puts everything somewhere else after that.
        self.backups.expect_work(self.backups.find(id).await?.size() * 2);
        let backup = self.backups.check(id).await?;
        if self.backups.is_newer(&backup) {
            return Err(BackupError::Newer);
        }
        let room = self.backups.room_to_restore(&self.database, &backup).await?;
        if let Some(room) = room.lacking() {
            return Err(BackupError::NoRoom(room));
        }
        let restore = Restore {
            backup: backup.id.clone(),
            since: backup.made_at,
            asked_by,
            asked_at: chrono::Utc::now(),
            is_from_here: self.backups.is_from_here(&backup).await?,
            stage: Stage::Ready,
            tries: 0,
        };
        let alone = self.lock().await?;
        let (own, planned) = (self.clone(), restore.clone());
        in_background(move || {
            let _alone = alone;
            own.clear()?;
            // Whoever finds that knows that something is there, if this stops in the middle.
            own.write(&Restore { stage: Stage::Void, ..planned.clone() })?;
            if let Err(error) = own.lay_out(&backup) {
                // It takes up room that the site may need.
                own.clear()?;
                return Err(error);
            }
            own.write(&planned)
        })
        .await?;
        self.backups.reach(RestoreStep::Starting);
        Ok(restore)
    }

    /// Follow the plan, if there is one. Call it before anything opens the database.
    pub async fn begin(&self) -> Result<Begun, BackupError> {
        let own = self.clone();
        in_background(move || {
            own.forget_old_plan_now()?;
            let Some(mut restore) = own.read()?.filter(|own| !own.is_over()) else {
                return Ok(Begun::Nothing);
            };
            if matches!(restore.stage, Stage::Done | Stage::Lost) {
                return Ok(Begun::Settled);
            }
            if restore.tries >= TRIES {
                own.step_back()?;
                return Ok(Begun::Undone(restore));
            }
            restore.stage = Stage::Trying;
            restore.tries += 1;
            // Before anything moves, so that whoever comes next knows that it may have.
            own.write(&restore)?;
            for part in own.parts()? {
                part.swap()?;
            }
            Ok(Begun::Restored(restore))
        })
        .await
    }

    /// Someone got everything ready, and nobody has started the server again. Or the server has
    /// stopped while it got ready, or while it deleted what is left. What is there for that has
    /// everyone's data, so it does not stay either.
    pub async fn forget_old_plan(&self) -> Result<(), BackupError> {
        let own = self.clone();
        in_background(move || own.forget_old_plan_now()).await
    }

    fn forget_old_plan_now(&self) -> Result<(), BackupError> {
        if !self.read()?.is_some_and(|own| own.is_over()) {
            return Ok(());
        }
        // A command may be getting ready right now.
        let lock = self.lock_file()?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Ok(()),
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
        // It may also be done since.
        let Some(restore) = self.read()?.filter(Restore::is_over) else {
            return Ok(());
        };
        if restore.stage != Stage::Void {
            tracing::warn!(
                backup = restore.backup,
                "Nobody has started the server within a day, so it does not go back to the backup"
            );
        }
        self.clear()?;
        tracing::info!(backup = restore.backup, "Deleted what was left of a restore");
        Ok(())
    }

    /// The database that was there before. Close it before anything else happens to it.
    pub async fn open_previous(&self) -> Result<DatabaseConnection, DbErr> {
        let previous = format!("sqlite://{}?mode=rw", self.beside(PREVIOUS).display());
        crate::open_database(&previous).await
    }

    /// The server works with the backup, so there is no way back from now on.
    pub async fn settle(&self, mut restore: Restore) -> Result<Restore, BackupError> {
        restore.stage = Stage::Done;
        let (own, settled) = (self.clone(), restore.clone());
        in_background(move || own.write(&settled)).await?;
        Ok(restore)
    }

    /// Bring back what was there before. Nothing may have the database open.
    pub async fn undo(&self) -> Result<(), BackupError> {
        let own = self.clone();
        in_background(move || own.step_back()).await
    }

    /// Make a backup of what was there before the last restore, in case someone has chosen the
    /// wrong one. Nothing if there is nothing left to do. If it fails, try again later: the disk
    /// for backups may come back, or someone may make room.
    pub async fn keep_previous(&self, seal: &Seal) -> Result<Option<Backup>, BackupError> {
        let _alone = self.lock().await?;
        let kept = self.try_to_keep(seal).await;
        if kept.is_err() {
            self.backups.note(|record| record.previous_is(PreviousState::Waits)).await?;
        }
        kept
    }

    async fn try_to_keep(&self, seal: &Seal) -> Result<Option<Backup>, BackupError> {
        let Some(restore) = self.waiting().await? else { return Ok(None) };
        let room = self.backups.room_to_keep(&self.beside(PREVIOUS), &self.files(PREVIOUS)).await?;
        if !room.is_enough() {
            return Err(BackupError::NoRoom(room));
        }
        match self.keep(&restore, seal).await {
            Ok(backup) => {
                let id = backup.id.clone();
                // The server may stop while it deletes, and would say that there is no backup yet.
                let noted = self
                    .backups
                    .note(|record| record.previous_is(PreviousState::Backup(id)))
                    .await;
                let own = self.clone();
                in_background(move || own.clear()).await?;
                noted?;
                Ok(Some(backup))
            }
            Err(error) if self.can_read_previous().await => Err(error),
            Err(error) => {
                tracing::error!(%error, "Nobody can read what was there before the restore");
                let lost = Restore { stage: Stage::Lost, ..restore };
                let own = self.clone();
                in_background(move || own.write(&lost)).await?;
                self.backups.note(|record| record.previous_is(PreviousState::Unreadable)).await?;
                Ok(None)
            }
        }
    }

    /// Whether what was there before the last restore still has to become a backup.
    pub async fn has_waiting(&self) -> Result<bool, BackupError> {
        Ok(self.waiting().await?.is_some())
    }

    /// Delete what was there before the last restore. It has everyone's data, so it must not
    /// stay longer than a backup does.
    pub async fn forget_previous(&self) -> Result<(), BackupError> {
        let _alone = self.lock().await?;
        let own = self.clone();
        let forgot = in_background(move || {
            let is_over = |own: &Restore| matches!(own.stage, Stage::Done | Stage::Lost);
            let found = own.read()?.is_some_and(|restore| is_over(&restore));
            if found {
                own.clear()?;
            }
            Ok(found)
        });
        if forgot.await? {
            self.backups
                .note(|record| record.aftermaths.retain(|own| !own.is_open()))
                .await?;
        }
        Ok(())
    }

    async fn waiting(&self) -> Result<Option<Restore>, BackupError> {
        let own = self.clone();
        in_background(move || Ok(own.read()?.filter(|own| own.stage == Stage::Done))).await
    }

    /// Another restore puts what is there now where that of the last one still is.
    pub async fn make_way(&self, seal: Option<&Seal>) -> Result<(), BackupError> {
        if !self.has_waiting().await? {
            return Ok(());
        }
        let Some(seal) = seal else { return Err(BackupError::PreviousWaits(None)) };
        match self.keep_previous(seal).await {
            Ok(_) => Ok(()),
            // Someone sets this server up instead of one that broke, and may choose again.
            Err(BackupError::FolderOfAnother) => Ok(()),
            Err(BackupError::NoRoom(room)) => Err(BackupError::PreviousWaits(Some(room))),
            Err(error) => {
                tracing::error!(%error, "Could not keep what was there before the last restore");
                Err(BackupError::PreviousWaits(None))
            }
        }
    }

    /// A command may work at the same time as the server.
    async fn lock(&self) -> Result<fs::File, BackupError> {
        let own = self.clone();
        in_background(move || {
            let file = own.lock_file()?;
            file.lock()?;
            Ok(file)
        })
        .await
    }

    fn lock_file(&self) -> io::Result<fs::File> {
        let path = self.backups.storage.root().join(LOCK);
        fs::File::options().create(true).append(true).open(path)
    }

    /// Whether another try can work. A disk that is full or gone says nothing about the data.
    async fn can_read_previous(&self) -> bool {
        let checked = async {
            // Not only for reading, as it may have been cut off in the middle of a change.
            let db = self.open_previous().await?;
            let checked = check_open(&db).await;
            db.close().await?;
            checked
        };
        match checked.await {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(%error, "The database from before the restore is damaged");
                false
            }
        }
    }

    async fn keep(&self, restore: &Restore, seal: &Seal) -> Result<Backup, BackupError> {
        let own = Unnamed {
            id: random_id(),
            kind: BackupKind::BeforeRestore,
            made_at: restore.asked_at,
            probe: seal.seal(PROBE_PLACE, PROBE)?,
        };
        let made = self.bring_previous(&own).await;
        self.backups.or_nothing(&own, made).await
    }

    async fn bring_previous(&self, own: &Unnamed) -> Result<Backup, BackupError> {
        let files = self.files(PREVIOUS);
        self.backups.bring_files(&files, own).await?;
        // It may have been cut off in the middle of a change, which only SQLite can tell.
        let db = self.open_previous().await?;
        let copied = copy_database(&db, &self.backups.unfinished(own).join(DATABASE)).await;
        let versions = migration_versions(&db).await;
        db.close().await?;
        copied?;
        self.backups.complete(own, versions?, &files).await
    }

    fn lay_out(&self, backup: &Backup) -> Result<(), BackupError> {
        self.backups.reach(RestoreStep::Files);
        let (from, next) = (self.backups.folder_of(&backup.id)?, self.files(NEXT));
        // Also for those that the backup does not have, as their files have to go.
        let mut plugins: BTreeSet<_> = entries(self.backups.storage.root())?
            .iter()
            .filter(|entry| entry.path().join(OBJECTS).is_dir())
            .map(fs::DirEntry::file_name)
            .collect();
        plugins.extend(
            entries(&from.join(FILES))?
                .iter()
                .map(fs::DirEntry::file_name),
        );
        for plugin in plugins {
            fs::create_dir_all(next.join(plugin).join(OBJECTS))?;
        }
        for file in &backup.files {
            let below = Path::new(&file.path).strip_prefix(FILES);
            let below = below.map_err(|_| BackupError::Damaged(file.path.clone()))?;
            let to = next.join(below);
            fs::create_dir_all(to.parent().expect("it is in a folder"))?;
            link_or_copy(&from.join(&file.path), &to, None)?;
            self.backups.advance(file.size);
        }
        self.backups.reach(RestoreStep::Database);
        // The server writes into this one, and the backup must stay as it is.
        let database = self.beside(NEXT);
        fs::copy(from.join(&backup.database.path), &database)?;
        // Nobody else can read it who could not read the one before.
        if let Ok(live) = fs::metadata(&self.database) {
            fs::set_permissions(&database, live.permissions())?;
        }
        fs::File::open(database)?.sync_all()?;
        Ok(())
    }

    fn parts(&self) -> io::Result<Vec<Part>> {
        let mut parts = vec![Part {
            live: self.database.clone(),
            next: self.beside(NEXT),
            previous: self.beside(PREVIOUS),
        }];
        for plugin in entries(&self.files(NEXT))? {
            let own = Path::new(&plugin.file_name()).join(OBJECTS);
            parts.push(Part {
                live: self.backups.storage.root().join(&own),
                next: self.files(NEXT).join(&own),
                previous: self.files(PREVIOUS).join(&own),
            });
        }
        Ok(parts)
    }

    fn step_back(&self) -> Result<(), BackupError> {
        for part in self.parts()? {
            part.swap_back()?;
        }
        self.clear()
    }

    /// Beside the files of the site, as renaming does not lead to another disk.
    fn files(&self, name: &str) -> PathBuf {
        self.backups.storage.root().join(FOLDER).join(name)
    }

    /// Beside the database, which may be on another disk than the files.
    fn beside(&self, name: &str) -> PathBuf {
        with_suffix(&self.database, &format!(".{name}"))
    }

    fn plan_file(&self) -> PathBuf {
        self.backups.storage.root().join(PLAN)
    }

    fn read(&self) -> Result<Option<Restore>, BackupError> {
        match fs::read(self.plan_file()) {
            Ok(text) => Ok(Some(serde_json::from_slice(&text)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Never leaves half a plan.
    fn write(&self, restore: &Restore) -> Result<(), BackupError> {
        let unfinished = with_suffix(&self.plan_file(), ".unfinished");
        let file = fs::File::create(&unfinished)?;
        serde_json::to_writer(&file, restore)?;
        file.sync_all()?;
        fs::rename(unfinished, self.plan_file())?;
        Ok(())
    }

    /// Nobody may follow the plan once something is missing. It goes last, as nobody would find
    /// the rest without it if this stops in the middle.
    fn clear(&self) -> Result<(), BackupError> {
        if let Some(restore) = self.read()?.filter(|own| own.stage != Stage::Void) {
            if self.write(&Restore { stage: Stage::Void, ..restore }).is_err() {
                // The disk may be full, and this makes room.
                remove(&self.plan_file())?;
            }
        }
        for name in [NEXT, PREVIOUS] {
            let database = self.beside(name);
            remove(&database)?;
            for companion in COMPANIONS {
                remove(&with_suffix(&database, companion))?;
            }
        }
        match fs::remove_dir_all(self.backups.storage.root().join(FOLDER)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        Ok(remove(&self.plan_file())?)
    }
}

impl Part {
    /// Can be done again from wherever it was cut off.
    fn swap(&self) -> io::Result<()> {
        if !self.next.exists() {
            return Ok(());
        }
        if !self.previous.exists() {
            fs::create_dir_all(self.previous.parent().expect("it is in a folder"))?;
            if self.live.exists() {
                // First, or else the next database would get what belongs to the previous one.
                move_companions(&self.live, &self.previous)?;
                fs::rename(&self.live, &self.previous)?;
            } else {
                fs::create_dir(&self.previous)?;
            }
        }
        fs::create_dir_all(self.live.parent().expect("it is in a folder"))?;
        fs::rename(&self.next, &self.live)
    }

    fn swap_back(&self) -> io::Result<()> {
        if !self.previous.exists() {
            // The database may not have moved yet, but what is beside it has.
            return move_companions(&self.previous, &self.live);
        }
        if self.live.is_dir() {
            fs::remove_dir_all(&self.live)?;
        } else if self.live.exists() {
            for companion in COMPANIONS {
                remove(&with_suffix(&self.live, companion))?;
            }
            remove(&self.live)?;
        }
        move_companions(&self.previous, &self.live)?;
        fs::rename(&self.previous, &self.live)
    }
}

fn move_companions(from: &Path, to: &Path) -> io::Result<()> {
    for companion in COMPANIONS {
        let own = with_suffix(from, companion);
        if own.exists() {
            fs::rename(own, with_suffix(to, companion))?;
        }
    }
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tempfile::TempDir;

    use super::*;
    use crate::RuntimeStorage;

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    struct Site {
        folder: TempDir,
        restoring: SiteBackups,
        backup: String,
    }

    impl Site {
        /// Has a backup with `old` everywhere, and `new` in what came after it.
        async fn new() -> Self {
            Self::with(None).await
        }

        async fn with(backups: Option<PathBuf>) -> Self {
            let folder = tempfile::tempdir().unwrap();
            let storage = RuntimeStorage::new(folder.path().join("storage"));
            storage.initialize().await.unwrap();
            let database = folder.path().join("db.sqlite");
            let backups = Backups::new(storage, backups);
            let mut site = Self {
                folder,
                restoring: SiteBackups { database, backups },
                backup: String::new(),
            };
            site.write("old").await;
            site.store("media", "photo1", "old").await;
            site.store("forms", "letter", "old").await;
            let db = site.open().await;
            let backups = &site.restoring.backups;
            let made = backups.make(&db, &Seal::new(KEY), BackupKind::Manual).await;
            site.backup = made.unwrap().id;
            db.close().await.unwrap();

            site.write("new").await;
            let media = &site.restoring.backups.storage;
            media.remove_file("media", "photo1").await.unwrap();
            site.store("media", "photo2", "new").await;
            site.store("boards", "poster", "new").await;
            let forms = site.restoring.backups.storage.root().join("forms");
            fs::remove_dir_all(forms).unwrap();
            site
        }

        async fn open(&self) -> sea_orm::DatabaseConnection {
            let url = format!("sqlite://{}?mode=rwc", self.restoring.database.display());
            sea_orm::Database::connect(url).await.unwrap()
        }

        async fn write(&self, text: &str) {
            use sea_orm::ConnectionTrait;
            let db = self.open().await;
            let sql = format!(
                "CREATE TABLE IF NOT EXISTS notes (text TEXT);
                 DELETE FROM notes; INSERT INTO notes VALUES ('{text}')"
            );
            db.execute_unprepared(&sql).await.unwrap();
            db.close().await.unwrap();
        }

        async fn store(&self, plugin: &str, key: &str, text: &str) {
            let source = self.folder.path().join("source");
            fs::write(&source, text).unwrap();
            self.restoring
                .backups
                .storage
                .store_file(plugin, key, source)
                .await
                .unwrap();
        }

        /// What the database says, and every file with what it says.
        async fn has(&self) -> (String, Vec<String>) {
            use sea_orm::{ConnectionTrait, DbBackend, Statement};
            let db = self.open().await;
            let all = Statement::from_string(DbBackend::Sqlite, "SELECT text FROM notes");
            let row = db.query_one_raw(all).await.unwrap().unwrap();
            db.close().await.unwrap();
            let root = self.restoring.backups.storage.root();
            let mut files = vec![];
            for plugin in ["boards", "forms", "media"] {
                for file in super::super::files_below(&root.join(plugin)).unwrap() {
                    let name = file.file_name().unwrap().to_string_lossy();
                    files.push(format!("{name}={}", fs::read_to_string(&file).unwrap()));
                }
            }
            (row.try_get_by_index(0).unwrap(), files)
        }

        fn leftovers(&self) -> Vec<String> {
            let mut names: Vec<_> = entries(self.folder.path()).unwrap();
            names.extend(entries(self.restoring.backups.storage.root()).unwrap());
            let names = names
                .iter()
                .map(|entry| entry.file_name().to_string_lossy().into_owned());
            names
                .filter(|name| name.contains("restore") || name.contains("db.sqlite."))
                .filter(|name| name != LOCK)
                .collect()
        }
    }

    fn old() -> (String, Vec<String>) {
        (
            "old".to_string(),
            vec!["letter=old".to_string(), "photo1=old".to_string()],
        )
    }

    fn new() -> (String, Vec<String>) {
        (
            "new".to_string(),
            vec!["poster=new".to_string(), "photo2=new".to_string()],
        )
    }

    #[tokio::test]
    async fn a_site_goes_back_and_can_change_its_mind() {
        let site = Site::new().await;
        let own = &site.restoring;
        assert_eq!(own.begin().await.unwrap(), Begun::Nothing);
        let planned = own
            .plan(&site.backup, Some("kimsky".to_string()), None)
            .await
            .unwrap();
        assert_eq!(
            site.has().await,
            new(),
            "nothing changes until the server starts again"
        );

        let Begun::Restored(restore) = own.begin().await.unwrap() else {
            panic!("not restored")
        };
        assert_eq!(
            (&restore.backup, &restore.asked_by),
            (&planned.backup, &planned.asked_by)
        );
        assert_eq!(site.has().await, old());
        own.settle(restore).await.unwrap();
        // It stops before it has kept the rest.
        assert_eq!(own.begin().await.unwrap(), Begun::Settled);
        let kept = own.keep_previous(&Seal::new(KEY)).await.unwrap().unwrap();
        assert_eq!(own.keep_previous(&Seal::new(KEY)).await.unwrap(), None, "only once");
        assert_eq!(
            (kept.kind, kept.made_at),
            (BackupKind::BeforeRestore, planned.asked_at)
        );
        assert_eq!(own.begin().await.unwrap(), Begun::Nothing);
        assert_eq!(site.leftovers(), [""; 0]);

        own.backups.check(&site.backup).await.unwrap();
        site.write("written after that").await;
        own.backups.check(&site.backup).await.unwrap();
        own.plan(&kept.id, None, None).await.unwrap();
        own.begin().await.unwrap();
        assert_eq!(site.has().await, new());
    }

    /// The server may stop after any of the steps for any of the parts.
    #[rstest]
    #[tokio::test]
    async fn it_is_always_one_or_the_other(
        #[values(0, 1, 2, 3)] part: usize,
        #[values(0, 1, 2)] steps: usize,
        #[values(true, false)] works: bool,
    ) {
        let site = Site::new().await;
        let own = &site.restoring;
        let journal = with_suffix(&own.database, "-journal");
        fs::write(&journal, "").unwrap();
        let mut restore = own.plan(&site.backup, None, None).await.unwrap();
        restore.stage = Stage::Trying;
        restore.tries = if works { 1 } else { TRIES };
        own.write(&restore).unwrap();
        let parts = own.parts().unwrap();
        assert_eq!(
            parts.len(),
            4,
            "the database, and the files of three plugins"
        );
        for done in &parts[..part] {
            done.swap().unwrap();
        }
        let cut_off = &parts[part];
        fs::create_dir_all(cut_off.previous.parent().unwrap()).unwrap();
        if steps > 0 {
            move_companions(&cut_off.live, &cut_off.previous).unwrap();
        }
        if steps > 1 && cut_off.live.exists() {
            fs::rename(&cut_off.live, &cut_off.previous).unwrap();
        }

        let begun = own.begin().await.unwrap();
        if works {
            assert!(matches!(begun, Begun::Restored(_)), "{begun:?}");
            assert!(!journal.exists(), "it belongs to the other database");
            assert_eq!(site.has().await, old());
            own.undo().await.unwrap();
        } else {
            assert!(matches!(begun, Begun::Undone(_)), "{begun:?}");
        }
        assert!(journal.exists());
        assert_eq!(site.has().await, new());
        assert_eq!(site.leftovers(), [""; 0]);
        own.backups.check(&site.backup).await.unwrap();
    }

    /// The server starts again for another reason, weeks after someone got ready.
    #[rstest]
    #[case::the_same_day(23, Stage::Ready, true)]
    #[case::the_next_day(25, Stage::Ready, false)]
    #[case::in_the_middle(25, Stage::Trying, true)]
    #[tokio::test]
    async fn nobody_goes_back_to_a_backup_by_surprise(
        #[case] hours: i64,
        #[case] stage: Stage,
        #[case] goes_back: bool,
    ) {
        let site = Site::new().await;
        let own = &site.restoring;
        let mut restore = own.plan(&site.backup, None, None).await.unwrap();
        restore.asked_at -= chrono::Duration::hours(hours);
        restore.stage = stage;
        own.write(&restore).unwrap();

        own.forget_old_plan().await.unwrap();
        assert_eq!(!site.leftovers().is_empty(), goes_back);
        let begun = own.begin().await.unwrap();
        assert_eq!(matches!(begun, Begun::Restored(_)), goes_back, "{begun:?}");
        assert_eq!(site.has().await, if goes_back { old() } else { new() });
    }

    /// Links do not lead there. YEOLLIN_OTHER_DISK is a folder on one, if there is any.
    #[tokio::test]
    async fn backups_on_another_disk_share_their_files() {
        use std::os::unix::fs::MetadataExt;

        let other = std::env::var_os("YEOLLIN_OTHER_DISK").map(PathBuf::from);
        let is_other = other.is_some();
        let site = Site::with(other.map(|disk| disk.join(random_id()))).await;
        let own = &site.restoring;
        let of = |id: &str, name: &str| {
            let below = Path::new(FILES)
                .join("media")
                .join(OBJECTS)
                .join("ph")
                .join(name);
            fs::metadata(own.backups.folder().join(id).join(below)).unwrap()
        };
        let live = |name: &str| {
            fs::metadata(own.backups.storage.object_path("media", name).unwrap()).unwrap()
        };
        let db = site.open().await;
        let seal = Seal::new(KEY);
        let first = own
            .backups
            .make(&db, &seal, BackupKind::Automatic)
            .await
            .unwrap();
        let second = own
            .backups
            .make(&db, &seal, BackupKind::Automatic)
            .await
            .unwrap();
        db.close().await.unwrap();
        assert_eq!(
            live("photo2").dev() != of(&first.id, "photo2").dev(),
            is_other
        );
        assert_eq!(
            of(&first.id, "photo2").ino(),
            of(&second.id, "photo2").ino(),
            "one copy"
        );

        own.backups.delete(&first.id).await.unwrap();
        own.backups.check(&second.id).await.unwrap();
        own.plan(&site.backup, None, None).await.unwrap();
        let Begun::Restored(restore) = own.begin().await.unwrap() else {
            panic!("not restored")
        };
        assert_eq!(site.has().await, old());
        own.settle(restore).await.unwrap();
        let kept = own.keep_previous(&seal).await.unwrap().unwrap();
        own.backups.check(&kept.id).await.unwrap();
        own.plan(&kept.id, None, None).await.unwrap();
        own.begin().await.unwrap();
        assert_eq!(site.has().await, new());
    }

    /// The disk for backups is gone, and someone wants another backup before it is back.
    #[tokio::test]
    async fn what_was_there_before_waits_for_its_backup() {
        let folder = tempfile::tempdir().unwrap();
        let (disk, away) = (folder.path().join("disk"), folder.path().join("away"));
        let site = Site::with(Some(disk.clone())).await;
        let own = &site.restoring;
        let seal = Seal::new(KEY);
        let restore = own.plan(&site.backup, None, None).await.unwrap();
        assert!(restore.is_from_here);
        own.begin().await.unwrap();
        own.settle(restore).await.unwrap();
        own.backups.note(|record| record.has_restored("x", vec![])).await.unwrap();

        fs::rename(&disk, &away).unwrap();
        fs::create_dir(&disk).unwrap();
        for _ in 0..2 {
            let kept = own.keep_previous(&seal).await;
            assert!(matches!(kept, Err(BackupError::FolderMissing)), "{kept:?}");
        }
        assert!(own.has_waiting().await.unwrap());
        let record = own.backups.record().await.unwrap();
        assert_eq!(record.aftermaths[0].previous, PreviousState::Waits);
        let planned = own.plan(&site.backup, None, Some(&seal)).await;
        assert!(matches!(planned, Err(BackupError::PreviousWaits(None))), "{planned:?}");
        assert!(own.has_waiting().await.unwrap(), "it is still there");

        fs::remove_dir(&disk).unwrap();
        fs::rename(&away, &disk).unwrap();
        // Another restore makes the backup first.
        own.plan(&site.backup, None, Some(&seal)).await.unwrap();
        let all = own.backups.list().await.unwrap();
        let kept = all.iter().find(|own| own.kind == BackupKind::BeforeRestore).unwrap();
        let record = own.backups.record().await.unwrap();
        assert_eq!(record.aftermaths[0].previous, PreviousState::Backup(kept.id.clone()));
        own.plan(&kept.id, None, Some(&seal)).await.unwrap();
        own.begin().await.unwrap();
        assert_eq!(site.has().await, new());
    }

    /// People go back to a backup because their database is damaged.
    #[tokio::test]
    async fn damaged_data_does_not_wait() {
        let site = Site::new().await;
        let own = &site.restoring;
        let seal = Seal::new(KEY);
        let restore = own.plan(&site.backup, None, None).await.unwrap();
        fs::write(&own.database, "not a database, whatever it was before").unwrap();
        own.begin().await.unwrap();
        own.settle(restore).await.unwrap();
        own.backups.note(|record| record.has_restored("x", vec![])).await.unwrap();
        assert_eq!(own.keep_previous(&seal).await.unwrap(), None);
        let record = own.backups.record().await.unwrap();
        assert_eq!(record.aftermaths[0].previous, PreviousState::Unreadable);
        assert!(!own.has_waiting().await.unwrap());
        assert_eq!(own.begin().await.unwrap(), Begun::Settled);

        own.plan(&site.backup, None, Some(&seal)).await.unwrap();
        own.begin().await.unwrap();
        assert_eq!(site.has().await, old());
    }

    /// Deleting takes a while with many files, and the server may stop in the middle.
    #[tokio::test]
    async fn what_was_there_before_is_a_backup_before_it_is_deleted() {
        let site = Site::new().await;
        let own = &site.restoring;
        let restore = own.plan(&site.backup, None, None).await.unwrap();
        own.begin().await.unwrap();
        own.settle(restore).await.unwrap();
        own.backups.note(|record| record.has_restored("x", vec![])).await.unwrap();
        fs::create_dir(own.beside(NEXT)).unwrap();

        own.keep_previous(&Seal::new(KEY)).await.expect_err("a folder is in the way");
        let all = own.backups.list().await.unwrap();
        let kept = all.iter().find(|own| own.kind == BackupKind::BeforeRestore).unwrap();
        let record = own.backups.record().await.unwrap();
        assert_eq!(record.aftermaths[0].previous, PreviousState::Backup(kept.id.clone()));
        assert!(!own.has_waiting().await.unwrap(), "or there would be another one every minute");

        // It has everyone's data, also of those who are erased since.
        assert!(own.beside(PREVIOUS).exists());
        fs::remove_dir(own.beside(NEXT)).unwrap();
        assert_eq!(own.begin().await.unwrap(), Begun::Nothing);
        assert_eq!(site.leftovers(), [""; 0]);
        assert_eq!(site.has().await, old());
    }

    #[tokio::test]
    async fn what_nobody_got_ready_does_not_stay() {
        let site = Site::new().await;
        let own = &site.restoring;
        let mut restore = own.plan(&site.backup, None, None).await.unwrap();
        restore.stage = Stage::Void;
        own.write(&restore).unwrap();

        let command = own.lock().await.unwrap();
        assert_eq!(own.begin().await.unwrap(), Begun::Nothing);
        own.forget_old_plan().await.unwrap();
        assert!(own.beside(NEXT).exists(), "a command may still be at it");
        drop(command);
        own.forget_old_plan().await.unwrap();
        assert_eq!(site.leftovers(), [""; 0]);
        assert_eq!(site.has().await, new());
    }

    #[tokio::test]
    async fn what_was_there_before_does_not_stay_forever() {
        let site = Site::new().await;
        let own = &site.restoring;
        let restore = own.plan(&site.backup, None, None).await.unwrap();
        own.forget_previous().await.unwrap();
        assert!(matches!(own.begin().await.unwrap(), Begun::Restored(_)), "nothing is over yet");
        own.settle(restore).await.unwrap();
        own.backups.note(|record| record.has_restored("x", vec![])).await.unwrap();
        own.forget_previous().await.unwrap();
        assert_eq!(site.leftovers(), [""; 0]);
        assert_eq!(own.backups.record().await.unwrap().aftermaths, []);
        assert_eq!(site.has().await, old());
    }

    #[tokio::test]
    async fn nobody_goes_back_to_a_damaged_backup() {
        let site = Site::new().await;
        let own = &site.restoring;
        let database = own.backups.folder().join(&site.backup).join(DATABASE);
        fs::write(database, "not a database").unwrap();
        let planned = own.plan(&site.backup, None, None).await;
        assert!(
            matches!(planned, Err(BackupError::Damaged(_))),
            "{planned:?}"
        );
        assert_eq!(own.begin().await.unwrap(), Begun::Nothing);
        assert_eq!(site.has().await, new());
    }
}
