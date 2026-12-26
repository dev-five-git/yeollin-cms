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

use sea_orm::{Database, DatabaseConnection};
use serde::{Deserialize, Serialize};

use super::{
    copy_database, entries, in_background, link_or_copy, migration_versions, Backup, BackupError,
    BackupKind, Backups, RestoreStep, Unnamed, DATABASE, FILES, OBJECTS, PROBE, PROBE_PLACE,
};
use crate::{random_id, write_down_erasures, Seal};

const PLAN: &str = "restore.json";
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
    stage: Stage,
    tries: u32,
}

impl Restore {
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
    Settled(Restore),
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

    /// Get everything ready. The backup is used once the server starts again.
    pub async fn plan(&self, id: &str, asked_by: Option<String>) -> Result<Restore, BackupError> {
        self.backups.reach(RestoreStep::Checking);
        // It reads everything once, and puts everything somewhere else after that.
        self.backups.expect_work(self.backups.find(id).await?.size() * 2);
        let backup = self.backups.check(id).await?;
        if self.backups.is_newer(&backup).await? {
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
            stage: Stage::Ready,
            tries: 0,
        };
        let (own, planned) = (self.clone(), restore.clone());
        in_background(move || {
            own.clear()?;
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
            let Some(mut restore) = own.read()? else {
                return Ok(Begun::Nothing);
            };
            if restore.stage == Stage::Done {
                return Ok(Begun::Settled(restore));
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

    /// Someone got everything ready, and nobody has started the server again. What is there for
    /// that has everyone's data, so it does not stay either.
    pub async fn forget_old_plan(&self) -> Result<(), BackupError> {
        let own = self.clone();
        in_background(move || own.forget_old_plan_now()).await
    }

    fn forget_old_plan_now(&self) -> Result<(), BackupError> {
        let Some(restore) = self.read()?.filter(Restore::is_forgotten) else {
            return Ok(());
        };
        tracing::warn!(
            backup = restore.backup,
            "Nobody has started the server within a day, so it does not go back to the backup"
        );
        self.clear()
    }

    /// Whatever was erased in the last minute before the server stopped is only in the
    /// database that was there before. Everyone would be back who is in there.
    pub async fn write_down_erasures(&self) -> Result<usize, BackupError> {
        let previous = format!("sqlite://{}?mode=rw", self.beside(PREVIOUS).display());
        let db = Database::connect(previous).await?;
        let written = write_down_erasures(&db, &self.backups.storage).await;
        db.close().await?;
        Ok(written?)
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

    /// Make a backup of what was there before, in case someone has chosen the wrong one. The
    /// restore is over then.
    pub async fn keep_previous(
        &self,
        restore: &Restore,
        seal: &Seal,
    ) -> Result<Backup, BackupError> {
        let own = Unnamed {
            id: random_id(),
            kind: BackupKind::BeforeRestore,
            made_at: restore.asked_at,
            probe: seal.seal(PROBE_PLACE, PROBE)?,
        };
        let made = self.bring_previous(&own).await;
        let backup = self.backups.or_nothing(&own, made).await?;
        let own = self.clone();
        in_background(move || own.clear()).await?;
        Ok(backup)
    }

    async fn bring_previous(&self, own: &Unnamed) -> Result<Backup, BackupError> {
        let files = self.files(PREVIOUS);
        self.backups.bring_files(&files, own).await?;
        // It may have been cut off in the middle of a change, which only SQLite can tell.
        let previous = format!("sqlite://{}?mode=rw", self.beside(PREVIOUS).display());
        let db = Database::connect(previous).await?;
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

    /// Without a plan the rest means nothing, so that goes first.
    fn clear(&self) -> Result<(), BackupError> {
        remove(&self.plan_file())?;
        for name in [NEXT, PREVIOUS] {
            let database = self.beside(name);
            remove(&database)?;
            for companion in COMPANIONS {
                remove(&with_suffix(&database, companion))?;
            }
        }
        match fs::remove_dir_all(self.backups.storage.root().join(FOLDER)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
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
            Database::connect(url).await.unwrap()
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
            .plan(&site.backup, Some("kimsky".to_string()))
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
        let restore = own.settle(restore).await.unwrap();
        // It stops before it has kept the rest.
        assert_eq!(own.begin().await.unwrap(), Begun::Settled(restore.clone()));
        let kept = own.keep_previous(&restore, &Seal::new(KEY)).await.unwrap();
        assert_eq!(
            (kept.kind, kept.made_at),
            (BackupKind::BeforeRestore, planned.asked_at)
        );
        assert_eq!(own.begin().await.unwrap(), Begun::Nothing);
        assert_eq!(site.leftovers(), [""; 0]);

        own.backups.check(&site.backup).await.unwrap();
        site.write("written after that").await;
        own.backups.check(&site.backup).await.unwrap();
        own.plan(&kept.id, None).await.unwrap();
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
        let mut restore = own.plan(&site.backup, None).await.unwrap();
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
        let mut restore = own.plan(&site.backup, None).await.unwrap();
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
        own.plan(&site.backup, None).await.unwrap();
        let Begun::Restored(restore) = own.begin().await.unwrap() else {
            panic!("not restored")
        };
        assert_eq!(site.has().await, old());
        let kept = own.keep_previous(&restore, &seal).await.unwrap();
        own.backups.check(&kept.id).await.unwrap();
        own.plan(&kept.id, None).await.unwrap();
        own.begin().await.unwrap();
        assert_eq!(site.has().await, new());
    }

    #[tokio::test]
    async fn nobody_goes_back_to_a_damaged_backup() {
        let site = Site::new().await;
        let own = &site.restoring;
        let database = own.backups.folder().join(&site.backup).join(DATABASE);
        fs::write(database, "not a database").unwrap();
        let planned = own.plan(&site.backup, None).await;
        assert!(
            matches!(planned, Err(BackupError::Damaged(_))),
            "{planned:?}"
        );
        assert_eq!(own.begin().await.unwrap(), Begun::Nothing);
        assert_eq!(site.has().await, new());
    }
}
