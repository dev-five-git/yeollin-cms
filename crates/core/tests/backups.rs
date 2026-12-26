//! What a backup has, and that nobody goes back to one that is not as it was.

use std::{collections::BTreeMap, fs, os::unix::fs::MetadataExt, path::PathBuf};

use rstest::rstest;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use tempfile::TempDir;
use yeollin_core::{
    migrate_core, newer_migrations, Backup, BackupError, BackupKind, BackupPlugin, Backups, CORE_MIGRATIONS,
    RuntimeStorage, Seal,
};

const KEY: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210";

struct Site {
    db: DatabaseConnection,
    folder: TempDir,
    storage: RuntimeStorage,
    backups: Backups,
}

impl Site {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let url = format!(
            "sqlite://{}?mode=rwc",
            folder.path().join("db.sqlite").display()
        );
        let db = Database::connect(url).await.unwrap();
        migrate_core(&db).await.unwrap();
        db.execute_unprepared("CREATE TABLE notes (text TEXT)")
            .await
            .unwrap();
        let storage = RuntimeStorage::new(folder.path().join("storage"));
        storage.initialize().await.unwrap();
        let backups = Backups::new(storage.clone(), None);
        let site = Self {
            db,
            folder,
            storage,
            backups,
        };
        site.write("first").await;
        site.store("photo1", "a photo").await;
        site
    }

    async fn write(&self, text: &str) {
        let sql = format!("INSERT INTO notes VALUES ('{text}')");
        self.db.execute_unprepared(&sql).await.unwrap();
    }

    async fn store(&self, key: &str, text: &str) {
        let source = self.folder.path().join("source");
        fs::write(&source, text).unwrap();
        self.storage.store_file("media", key, source).await.unwrap();
    }

    async fn make(&self, kind: BackupKind) -> Backup {
        let made = self.backups.make(&self.db, &Seal::new(KEY), kind).await.unwrap();
        if kind == BackupKind::Automatic {
            let (id, at) = (made.id.clone(), made.made_at);
            self.backups.note(move |record| record.has_worked(&id, at)).await.unwrap();
        }
        made
    }

    async fn is_whole(&self, id: &str) -> bool {
        self.backups.check(id).await.is_ok()
    }

    /// Of backups, whole or not.
    fn folders(&self) -> usize {
        let Ok(all) = fs::read_dir(self.backups.folder()) else {
            return 0;
        };
        all.filter(|own| own.as_ref().unwrap().path().is_dir())
            .count()
    }

    fn path(&self, id: &str, file: &str) -> PathBuf {
        self.storage.root().join("backups").join(id).join(file)
    }
}

async fn notes(path: PathBuf) -> Vec<String> {
    let db = Database::connect(format!("sqlite://{}?mode=ro", path.display()))
        .await
        .unwrap();
    let all = Statement::from_string(DbBackend::Sqlite, "SELECT text FROM notes ORDER BY rowid");
    let rows = db.query_all_raw(all).await.unwrap();
    rows.iter()
        .map(|row| row.try_get_by_index(0).unwrap())
        .collect()
}

const PHOTO: &str = "files/media/objects/ph/photo1";

#[tokio::test]
async fn a_backup_stays_as_it_was() {
    let site = Site::new().await;
    let seal = Seal::new(KEY);
    let made = site
        .backups
        .make(&site.db, &seal, BackupKind::Manual)
        .await
        .unwrap();
    site.write("second").await;
    site.store("photo2", "another one").await;
    site.storage.remove_file("media", "photo1").await.unwrap();

    assert_eq!(site.backups.check(&made.id).await.unwrap(), made);
    assert_eq!(notes(site.path(&made.id, "db.sqlite")).await, ["first"]);
    assert_eq!(
        fs::read_to_string(site.path(&made.id, PHOTO)).unwrap(),
        "a photo"
    );
    let files: Vec<_> = made
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.size))
        .collect();
    assert_eq!(files, [(PHOTO, 7)]);
    assert_eq!(made.size(), made.database.size + 7);
    assert!(made.has_key_of(&seal) && !made.has_key_of(&Seal::new(OTHER)));
    let manifest = fs::read_to_string(site.path(&made.id, "backup.json")).unwrap();
    assert!(!manifest.contains(KEY));
}

#[tokio::test]
async fn the_latest_backup_comes_first_and_none_is_part_of_another() {
    let site = Site::new().await;
    // Nobody can tell later whether its secrets can be read without a key.
    let without = Seal::default();
    let made = site
        .backups
        .make(&site.db, &without, BackupKind::Manual)
        .await;
    assert!(matches!(made, Err(BackupError::Seal(_))));
    assert!(site.backups.list().await.unwrap().is_empty());
    assert_eq!(site.folders(), 0);

    let seal = Seal::new(KEY);
    let first = site
        .backups
        .make(&site.db, &seal, BackupKind::Automatic)
        .await
        .unwrap();
    let second = site
        .backups
        .make(&site.db, &seal, BackupKind::Manual)
        .await
        .unwrap();
    assert_eq!(second.files, first.files);
    assert_eq!(
        site.backups.list().await.unwrap(),
        [second.clone(), first.clone()]
    );

    site.backups.delete(&first.id).await.unwrap();
    assert!(matches!(
        site.backups.delete(&first.id).await,
        Err(BackupError::Unknown)
    ));
    assert_eq!(site.backups.check(&second.id).await.unwrap(), second);
    assert!(
        site.storage.open_file("media", "photo1").await.is_ok(),
        "the site still has it"
    );
}

/// It has everyone's data, whatever the rights of the files are.
#[cfg(unix)]
#[tokio::test]
async fn only_the_server_can_look_into_a_backup() {
    use std::os::unix::fs::PermissionsExt;

    let site = Site::new().await;
    let made = site
        .backups
        .make(&site.db, &Seal::new(KEY), BackupKind::Manual)
        .await
        .unwrap();
    for folder in [
        site.backups.folder().join(made.id),
        site.backups.folder().to_path_buf(),
    ] {
        let mode = fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{}: {mode:o}", folder.display());
    }
}

#[tokio::test]
async fn nothing_is_left_of_a_backup_that_fails() {
    let site = Site::new().await;
    let seal = Seal::new(KEY);
    let made = site
        .backups
        .make(&site.db, &seal, BackupKind::Manual)
        .await
        .unwrap();
    site.db.close_by_ref().await.unwrap();
    let failed = site
        .backups
        .make(&site.db, &seal, BackupKind::Automatic)
        .await;
    assert!(
        matches!(failed, Err(BackupError::Database(_))),
        "{failed:?}"
    );
    assert_eq!(site.folders(), 1);
    assert_eq!(site.backups.list().await.unwrap(), [made]);
}

#[rstest]
#[case::changed_file(PHOTO, Some("a phota"))]
#[case::missing_file(PHOTO, None)]
#[case::changed_database("db.sqlite", Some("not a database"))]
#[tokio::test]
async fn a_damaged_backup_is_found_out(#[case] file: &str, #[case] text: Option<&str>) {
    let site = Site::new().await;
    let seal = Seal::new(KEY);
    let made = site
        .backups
        .make(&site.db, &seal, BackupKind::Manual)
        .await
        .unwrap();
    let path = site.path(&made.id, file);
    fs::remove_file(&path).unwrap();
    if let Some(text) = text {
        fs::write(path, text).unwrap();
    }
    let checked = site.backups.check(&made.id).await;
    assert!(
        matches!(checked, Err(BackupError::Damaged(_))),
        "{checked:?}"
    );
}

#[rstest]
#[case::up("../storage")]
#[case::nothing("")]
#[case::unknown("abc")]
#[case::unfinished("unfinished-abc")]
#[tokio::test]
async fn an_id_leads_nowhere_else(#[case] id: &str) {
    let site = Site::new().await;
    fs::create_dir_all(site.storage.root().join("backups/unfinished-abc")).unwrap();
    assert!(matches!(
        site.backups.check(id).await,
        Err(BackupError::Unknown)
    ));
    assert!(matches!(
        site.backups.delete(id).await,
        Err(BackupError::Unknown)
    ));
    assert!(site.storage.open_file("media", "photo1").await.is_ok());
}

#[tokio::test]
async fn a_path_leads_nowhere_else() {
    let site = Site::new().await;
    let made = site
        .backups
        .make(&site.db, &Seal::new(KEY), BackupKind::Manual)
        .await;
    let made = made.unwrap();
    let manifest = site.path(&made.id, "backup.json");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, text.replace(PHOTO, "../../../db.sqlite")).unwrap();
    let checked = site.backups.check(&made.id).await;
    assert!(matches!(checked, Err(BackupError::Damaged(why)) if why.contains("leads out")));
}

#[tokio::test]
async fn what_the_server_has_not_finished_goes() {
    let site = Site::new().await;
    site.backups.remove_unfinished().await.unwrap();
    let made = site
        .backups
        .make(&site.db, &Seal::new(KEY), BackupKind::Automatic)
        .await;
    let left = site.storage.root().join("backups/unfinished-abc/files");
    fs::create_dir_all(&left).unwrap();
    assert_eq!(site.backups.list().await.unwrap().len(), 1);
    site.backups.remove_unfinished().await.unwrap();
    assert!(!left.exists());
    assert_eq!(site.backups.list().await.unwrap(), [made.unwrap()]);
}

#[rstest]
#[case::same(0, &[])]
#[case::older(-1, &[])]
#[case::newer(1, &["vespertide_version"])]
#[tokio::test]
async fn a_backup_of_a_newer_version_is_told_apart(#[case] by: i64, #[case] expected: &[&str]) {
    let site = Site::new().await;
    let seal = Seal::new(KEY);
    let mut made = site
        .backups
        .make(&site.db, &seal, BackupKind::Manual)
        .await
        .unwrap();
    let (table, latest) = CORE_MIGRATIONS;
    let known = BTreeMap::from([(table.to_string(), latest)]);
    assert_eq!(made.versions, known, "the constant is the latest migration");
    *made.versions.get_mut(table).unwrap() += by;
    // A plugin that this application does not have is another matter.
    made.versions
        .insert("shop_vespertide_version".to_string(), 9);
    assert_eq!(newer_migrations(&made.versions, &known), expected);
    let backups = site.backups.clone();
    assert!(!backups.is_newer(&made));
    assert_eq!(backups.with_migrations(known).is_newer(&made), !expected.is_empty());
}

/// A file that all backups share is damaged in all of them.
#[tokio::test]
async fn a_damaged_backup_is_found_and_repaired_if_the_site_can() {
    let site = Site::new().await;
    let photo = "files/media/objects/ph/photo1";
    let first = site.make(BackupKind::Automatic).await;
    let second = site.make(BackupKind::Automatic).await;
    // As on another disk, where the backups share a copy of their own.
    let damage = |text: &str| {
        for id in [&first.id, &second.id] {
            fs::remove_file(site.path(id, photo)).unwrap();
        }
        fs::write(site.path(&first.id, photo), text).unwrap();
        fs::hard_link(site.path(&first.id, photo), site.path(&second.id, photo)).unwrap();
    };
    damage("no photo");
    let third = site.make(BackupKind::Manual).await;
    let record = site.backups.look_over(&third).await.unwrap();
    assert!(record.damaged.is_empty(), "{record:?}");
    for backup in [&first, &second, &third] {
        assert!(site.is_whole(&backup.id).await);
    }

    // The site does not have it anymore, so nobody can repair the two.
    site.storage.remove_file("media", "photo1").await.unwrap();
    damage("no photo again");
    let database = site.path(&third.id, "db.sqlite");
    let mut bytes = fs::read(&database).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(database, bytes).unwrap();
    let fourth = site.make(BackupKind::Manual).await;
    let record = site.backups.look_over(&fourth).await.unwrap();
    assert_eq!(record.damaged, [&first.id, &second.id, &third.id].into_iter().cloned().collect());
    assert_eq!(record.succeeded, None, "no automatic one is left that works");
    let fifth = site.make(BackupKind::Automatic).await;
    site.backups.delete(&first.id).await.unwrap();
    let record = site.backups.look_over(&fifth).await.unwrap();
    assert!(!record.damaged.contains(&first.id), "it is gone");
    assert_eq!(record.succeeded.unwrap().id, fifth.id);
}

/// A new backup links to the copy of the one before, which may be damaged by now.
#[tokio::test]
async fn a_new_backup_does_not_take_over_a_damaged_copy() {
    let site = Site::new().await;
    let photo = "files/media/objects/ph/photo1";
    let first = site.make(BackupKind::Manual).await;
    let original = site.storage.object_path("media", "photo1").unwrap();
    // What the site has is damaged as well, so it is all that a backup can have.
    let mut bytes = fs::read(&original).unwrap();
    bytes[0] ^= 1;
    fs::write(&original, bytes).unwrap();
    let second = site.make(BackupKind::Manual).await;
    let record = site.backups.look_over(&second).await.unwrap();
    assert!(record.damaged.contains(&first.id));
    assert!(site.is_whole(&second.id).await, "someone can go back to it");
    assert_eq!(
        fs::metadata(&original).unwrap().ino(),
        fs::metadata(site.path(&second.id, photo)).unwrap().ino()
    );
}

/// Someone brings a backup to another server.
#[tokio::test]
async fn a_backup_travels_as_one_file() {
    let (old, new) = (Site::new().await, Site::new().await);
    let long = "k".repeat(120);
    old.store(&long, "a file with a long name").await;
    old.store("empty", "").await;
    let plugin = |name: &str| BackupPlugin {
        name: name.to_string(),
        title: name.to_string(),
        title_ko: name.to_string(),
        personal_data: name == "inquiries",
    };
    let has = old.backups.clone().with_plugins(vec![plugin("media"), plugin("inquiries")]);
    let made = has.make(&old.db, &Seal::new(KEY), BackupKind::Manual).await.unwrap();
    let archive = new.folder.path().join("backup.tar");
    let (backup, packed) = has.pack(&made.id).await.unwrap();
    assert_eq!(backup, made);
    let size = packed.size;
    let mut file = tokio::fs::File::create(&archive).await.unwrap();
    packed.write(&mut file).await.unwrap();
    assert_eq!(fs::metadata(&archive).unwrap().len(), size);

    // Everyone can look into it.
    let listed = std::process::Command::new("tar").arg("-tf").arg(&archive).output().unwrap();
    let names = String::from_utf8(listed.stdout).unwrap();
    assert!(listed.status.success());
    assert_eq!(names.lines().next(), Some("yeollin-backup/backup.json"));
    assert_eq!(names.lines().count(), made.files.len() + 2);
    assert!(names.contains(&long));

    let here = new.backups.clone().with_plugins(vec![plugin("media")]);
    for _ in 0..2 {
        // Nothing happens the second time.
        assert_eq!(here.unpack(&archive).await.unwrap(), made);
    }
    assert!(new.is_whole(&made.id).await);
    assert_eq!(new.folders(), 1);
    let missing: Vec<_> = here.missing_plugins(&made).iter().map(|own| own.name.as_str()).collect();
    assert_eq!(missing, ["inquiries"]);
}

#[rstest]
#[case::cut_off(|bytes: &mut Vec<u8>| bytes.truncate(bytes.len() - 2_000))]
#[case::changed(|bytes: &mut Vec<u8>| { let at = bytes.len() / 2; bytes[at] ^= 1 })]
#[case::something_else(|bytes: &mut Vec<u8>| *bytes = b"a letter".repeat(200))]
#[case::empty(|bytes: &mut Vec<u8>| bytes.clear())]
#[tokio::test]
async fn nothing_comes_in_that_is_not_whole(#[case] damage: fn(&mut Vec<u8>)) {
    let (old, new) = (Site::new().await, Site::new().await);
    let made = old.make(BackupKind::Manual).await;
    let (_, packed) = old.backups.pack(&made.id).await.unwrap();
    let mut bytes = std::io::Cursor::new(vec![]);
    packed.write(&mut bytes).await.unwrap();
    let mut bytes = bytes.into_inner();
    damage(&mut bytes);
    let archive = new.folder.path().join("backup.tar");
    fs::write(&archive, bytes).unwrap();
    let unpacked = new.backups.unpack(&archive).await;
    assert!(matches!(unpacked, Err(BackupError::Damaged(_))), "{unpacked:?}");
    assert_eq!(new.folders(), 0);
}
