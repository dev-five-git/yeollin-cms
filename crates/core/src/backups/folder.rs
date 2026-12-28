//! Whose folder it is that the backups are in.
//!
//! It can be on another disk, which may not be there one day, and two servers may name the
//! same one by mistake. So the folder says which server it belongs to, and the server
//! remembers which folder it has used.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::PoisonError,
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use super::{in_background, BackupError, Backups};
use crate::random_id;

/// In the runtime storage. No backup has it, so another server never becomes this one.
const SERVER: &str = "server.json";
/// In the folder with the backups.
const MARK: &str = "yeollin-backups.json";
/// Beside the mark for a moment, to see whether that works.
const TRIAL: &str = "yeollin-backups.trial";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Server {
    id: String,
    /// The folder of its latest backup, if someone has chosen one.
    backups: Option<PathBuf>,
}

#[derive(Serialize, Deserialize)]
struct Mark {
    server: String,
}

impl Backups {
    /// Make sure that the folder is there and belongs to this server. It may be that nobody can
    /// write to it anymore: whoever wants to download a backup then has to be able to.
    pub async fn claim(&self) -> Result<(), BackupError> {
        let own = self.clone();
        in_background(move || own.claim_now(false)).await
    }

    /// The same, before something in the folder changes. A disk that breaks often only lets
    /// people read from then on. Nobody writes to the folder of another server, whoever may
    /// read it.
    pub async fn claim_to_write(&self) -> Result<(), BackupError> {
        let own = Self { reads_any: false, ..self.clone() };
        in_background(move || {
            own.claim_now(false)?;
            own.try_to_write()
        })
        .await
    }

    /// Nothing but writing tells for sure. Rights and mounts do not know of every disk that has
    /// stopped to take anything. If something else is wrong, such as a full disk, whoever writes
    /// a backup finds out what.
    fn try_to_write(&self) -> Result<(), BackupError> {
        let trial = self.folder.join(TRIAL);
        match fs::File::create(&trial).map_err(|error| for_folder(error.into())) {
            Err(BackupError::FolderRefused) => Err(BackupError::FolderRefused),
            _ => {
                // Another one may have removed it already.
                let _ = fs::remove_file(trial);
                Ok(())
            }
        }
    }

    /// Whether this server has had a backup, or has looked for one. An application may do
    /// without them, and then nobody needs the folder.
    pub(super) fn is_in_use(&self) -> bool {
        self.storage.root().join(SERVER).exists()
    }

    /// Nothing until it has a folder for backups.
    pub(super) fn server_id(&self) -> Result<Option<String>, BackupError> {
        let known: Option<Server> = read(&self.storage.root().join(SERVER))?;
        Ok(known.map(|own| own.id))
    }

    /// Take the folder over, whatever it was before. Only someone who works on the server can
    /// tell that no other one uses it, such as after this one had to be set up again.
    pub async fn take_over(&self) -> Result<(), BackupError> {
        let own = self.clone();
        in_background(move || own.claim_now(true)).await
    }

    fn claim_now(&self, whatever: bool) -> Result<(), BackupError> {
        let _alone = self.work.folder.lock().unwrap_or_else(PoisonError::into_inner);
        let root = self.storage.root();
        let known: Option<Server> = read(&root.join(SERVER))?;
        let mut server = known.unwrap_or_else(|| Server {
            id: random_id(),
            backups: None,
        });
        let mark: Option<Mark> = read(&self.folder.join(MARK)).map_err(for_folder)?;
        match mark {
            Some(mark) if mark.server == server.id => {}
            // Neither the folder nor what this server knows of its own may change.
            Some(_) if self.reads_any => return Ok(()),
            Some(_) if !whatever => return Err(BackupError::FolderOfAnother),
            // Beside the files there is no other disk that could be missing.
            None if !whatever
                && self.is_chosen
                && server.backups.as_ref() == Some(&self.folder) =>
            {
                return Err(BackupError::FolderMissing);
            }
            _ => {
                make_private(&self.folder).map_err(|error| for_folder(error.into()))?;
                // First, as nobody could tell otherwise whose mark it is.
                write(&root.join(SERVER), &server)?;
                write(
                    &self.folder.join(MARK),
                    &Mark {
                        server: server.id.clone(),
                    },
                )
                .map_err(for_folder)?;
            }
        }
        let folder = self.is_chosen.then(|| self.folder.clone());
        if server.backups != folder {
            server.backups = folder;
            write(&root.join(SERVER), &server)?;
        }
        Ok(())
    }

    /// Whether a disk that breaks takes the site and its backups along.
    pub fn is_on_the_same_disk(&self) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let disk = |path: &Path| fs::metadata(path).ok().map(|own| own.dev());
            disk(&self.folder).is_none_or(|own| Some(own) == disk(self.storage.root()))
        }
        #[cfg(not(unix))]
        true
    }
}

/// What went wrong with the folder for backups. Whoever runs the server can give it the rights.
fn for_folder(error: BackupError) -> BackupError {
    match &error {
        BackupError::Io(own)
            if matches!(own.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem) =>
        {
            BackupError::FolderRefused
        }
        _ => error,
    }
}

/// A folder that only the account of the server can look into, as a backup has everyone's
/// data. One that is there already stays as the operator has made it.
pub(super) fn make_private(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

pub(super) fn read<Own: DeserializeOwned>(path: &Path) -> Result<Option<Own>, BackupError> {
    match fs::read(path) {
        Ok(text) => Ok(Some(serde_json::from_slice(&text)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Never leaves half a file.
pub(super) fn write(path: &Path, own: &impl Serialize) -> Result<(), BackupError> {
    let unfinished = path.with_extension("unfinished");
    let file = fs::File::create(&unfinished)?;
    serde_json::to_writer(&file, own)?;
    file.sync_all()?;
    fs::rename(unfinished, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tempfile::TempDir;

    use super::{super::Unnamed, *};
    use crate::{BackupKind, RuntimeStorage};

    struct Servers {
        folder: TempDir,
    }

    impl Servers {
        fn one(&self, name: &str, backups: Option<&str>) -> Backups {
            let root = self.folder.path().join(name);
            fs::create_dir_all(&root).unwrap();
            let backups = backups.map(|own| self.folder.path().join(own));
            Backups::new(RuntimeStorage::new(root), backups)
        }
    }

    fn servers() -> Servers {
        Servers {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    #[tokio::test]
    async fn a_folder_belongs_to_one_server() {
        let servers = servers();
        let (first, second) = (
            servers.one("a", Some("disk")),
            servers.one("b", Some("disk")),
        );
        first.claim().await.unwrap();
        first.claim().await.unwrap();
        let refused = second.claim().await;
        assert!(matches!(refused, Err(BackupError::FolderOfAnother)), "{refused:?}");
        // It has never had any, so there is nothing to remove.
        second.remove_unfinished().await.unwrap();
        assert!(matches!(
            second.list().await,
            Err(BackupError::FolderOfAnother)
        ));
        assert!(matches!(
            second.delete("abc").await,
            Err(BackupError::FolderOfAnother)
        ));

        // Looking changes nothing.
        let looking = second.clone().of_any_server();
        assert_eq!(looking.list().await.unwrap(), []);
        assert!(matches!(looking.claim_to_write().await, Err(BackupError::FolderOfAnother)));
        first.claim().await.unwrap();
        assert!(matches!(second.claim().await, Err(BackupError::FolderOfAnother)));

        // The first one broke, and the second one is there instead of it.
        second.take_over().await.unwrap();
        second.claim().await.unwrap();
        assert!(matches!(
            first.claim().await,
            Err(BackupError::FolderOfAnother)
        ));
    }

    /// A server that starts looks for its folder in a job, and for whoever has the page open.
    #[rstest]
    #[case::another_disk(Some("disk"))]
    #[case::beside_the_files(None)]
    #[tokio::test]
    async fn a_new_folder_is_claimed_once(#[case] chosen: Option<&str>) {
        for _ in 0..50 {
            let servers = servers();
            let own = servers.one("a", chosen);
            let all: Vec<_> = (0..16)
                .map(|at| {
                    let own = own.clone();
                    tokio::spawn(async move {
                        if at % 2 == 0 { own.claim().await } else { own.claim_to_write().await }
                    })
                })
                .collect();
            for claimed in all {
                claimed.await.unwrap().unwrap();
            }
            own.claim().await.unwrap();
        }
    }

    /// Someone has made the folder with another account, or has changed its rights since.
    #[cfg(unix)]
    #[rstest]
    #[case::nobody_may_write(false, 0o500)]
    #[case::nobody_may_look_into_it(true, 0o000)]
    #[tokio::test]
    async fn a_folder_without_rights_is_told_apart(#[case] has_backups: bool, #[case] mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        let servers = servers();
        let own = servers.one("a", Some("disk"));
        let allow = |mode| fs::set_permissions(own.folder(), fs::Permissions::from_mode(mode)).unwrap();
        fs::create_dir(own.folder()).unwrap();
        if has_backups {
            own.claim().await.unwrap();
        }
        allow(mode);
        // Nothing is forbidden to root, who runs the tests in some containers.
        let is_root = fs::write(own.folder().join("probe"), "").is_ok();
        let listed = own.list().await;
        allow(0o700);
        assert!(is_root || matches!(listed, Err(BackupError::FolderRefused)), "{listed:?}");
        assert_eq!(own.list().await.unwrap(), [], "the server does not have to start again");
    }

    /// Such as after a disk has broken. What is there may be all that is left.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_folder_may_only_be_read_one_day() {
        use std::os::unix::fs::PermissionsExt;
        let servers = servers();
        let own = servers.one("a", Some("disk"));
        own.claim_to_write().await.unwrap();
        assert_eq!(fs::read_dir(own.folder()).unwrap().count(), 1, "only the mark stays");
        let allow = |mode| fs::set_permissions(own.folder(), fs::Permissions::from_mode(mode)).unwrap();
        allow(0o500);
        // Nothing is forbidden to root, who runs the tests in some containers.
        let is_root = fs::write(own.folder().join("probe"), "").is_ok();
        let (listed, claimed) = (own.list().await, own.claim_to_write().await);
        let deleted = own.delete("abc").await;
        let unnamed = Unnamed {
            id: random_id(),
            kind: BackupKind::Manual,
            made_at: chrono::Utc::now(),
            probe: String::new(),
        };
        // SQLite has words of its own for it.
        let made = own.or_nothing(&unnamed, Err(BackupError::Damaged("the database".into()))).await;
        allow(0o700);
        assert_eq!(listed.unwrap(), []);
        assert!(is_root || matches!(claimed, Err(BackupError::FolderRefused)), "{claimed:?}");
        assert!(is_root || matches!(deleted, Err(BackupError::FolderRefused)), "{deleted:?}");
        assert!(is_root || matches!(made, Err(BackupError::FolderRefused)), "{made:?}");
        own.claim_to_write().await.unwrap();
        // Everything else keeps its name.
        let made = own.or_nothing(&unnamed, Err(BackupError::Unknown)).await;
        assert!(matches!(made, Err(BackupError::Unknown)), "{made:?}");
    }

    #[rstest]
    #[case::another_disk(Some("disk"), false)]
    #[case::beside_the_files(None, true)]
    #[tokio::test]
    async fn an_empty_folder_may_be_a_missing_disk(
        #[case] chosen: Option<&str>,
        #[case] expected: bool,
    ) {
        let servers = servers();
        let own = servers.one("a", chosen);
        own.claim().await.unwrap();
        // What is left where a disk was.
        fs::remove_dir_all(own.folder()).unwrap();
        fs::create_dir(own.folder()).unwrap();
        let claimed = own.claim().await;
        assert_eq!(claimed.is_ok(), expected, "{claimed:?}");
        assert_eq!(
            fs::read_dir(own.folder()).unwrap().count(),
            usize::from(expected)
        );

        // Another folder is a new beginning, and so is this one if someone says so.
        servers.one("a", Some("elsewhere")).claim().await.unwrap();
        own.take_over().await.unwrap();
        own.claim().await.unwrap();
    }
}
