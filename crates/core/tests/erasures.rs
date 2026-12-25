//! What must stay gone after a restore.

use sea_orm::{ConnectionTrait, Database, DatabaseConnection, TransactionTrait};
use serde_json::json;
use tempfile::TempDir;
use yeollin_core::{migrate_core, read_erasures, write_down_erasures, Erasure, RuntimeStorage};

struct Site {
    db: DatabaseConnection,
    storage: RuntimeStorage,
    folder: TempDir,
}

impl Site {
    async fn new() -> Self {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let folder = TempDir::new().unwrap();
        let storage = RuntimeStorage::new(folder.path());
        storage.initialize().await.unwrap();
        Self { db, storage, folder }
    }

    async fn listed(&self) -> Vec<String> {
        let list = read_erasures(&self.storage).await.unwrap();
        list.into_iter().map(|erasure| format!("{}/{}", erasure.owner, erasure.record_id)).collect()
    }
}

async fn erase(db: &impl ConnectionTrait, id: &str) {
    Erasure::new("members", id, json!({ "kind": "erased" })).remember(db).await.unwrap();
}

#[tokio::test]
async fn the_list_gets_what_was_committed() {
    let site = Site::new().await;
    assert!(site.listed().await.is_empty(), "there is no file yet");

    let undone = site.db.begin().await.unwrap();
    erase(&undone, "still-here").await;
    undone.rollback().await.unwrap();
    let done = site.db.begin().await.unwrap();
    erase(&done, "first").await;
    done.commit().await.unwrap();
    assert_eq!(write_down_erasures(&site.db, &site.storage).await.unwrap(), 1);
    assert_eq!(write_down_erasures(&site.db, &site.storage).await.unwrap(), 0, "only once");

    erase(&site.db, "second").await;
    write_down_erasures(&site.db, &site.storage).await.unwrap();
    assert_eq!(site.listed().await, ["members/first", "members/second"]);
}

#[tokio::test]
async fn what_the_plugin_has_to_do_again_stays_with_it() {
    let site = Site::new().await;
    let left = Erasure::new("members", "one", json!({ "kind": "left", "eraseOn": "2027-01-24" }));
    left.clone().remember(&site.db).await.unwrap();
    write_down_erasures(&site.db, &site.storage).await.unwrap();

    let [kept] = &read_erasures(&site.storage).await.unwrap()[..] else { panic!("one erasure") };
    assert_eq!((&kept.note, kept.at.timestamp()), (&left.note, left.at.timestamp()));
}

#[tokio::test]
async fn a_night_can_erase_more_than_fits_into_one_query() {
    let site = Site::new().await;
    let transaction = site.db.begin().await.unwrap();
    for id in 0..2_345 {
        erase(&transaction, &id.to_string()).await;
    }
    transaction.commit().await.unwrap();
    assert_eq!(write_down_erasures(&site.db, &site.storage).await.unwrap(), 2_345);
    let listed = site.listed().await;
    assert_eq!((listed.len(), listed[2_344].as_str()), (2_345, "members/2344"));
}

/// The server can stop at any time, also while it writes.
#[tokio::test]
async fn a_line_that_was_cut_off_does_not_take_others_with_it() {
    let site = Site::new().await;
    erase(&site.db, "before").await;
    write_down_erasures(&site.db, &site.storage).await.unwrap();
    let file = site.folder.path().join("erasures.jsonl");
    let mut bytes = std::fs::read(&file).unwrap();
    // In the middle of a letter, too.
    bytes.extend(b"\n{\"owner\":\"\xed\x9a");
    std::fs::write(&file, bytes).unwrap();

    erase(&site.db, "after").await;
    write_down_erasures(&site.db, &site.storage).await.unwrap();
    assert_eq!(site.listed().await, ["members/before", "members/after"]);
}
