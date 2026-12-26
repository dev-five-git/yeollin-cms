//! Nobody is taken for someone whose username they have got.

use rstest::rstest;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde::Serialize;
use serde_json::{json, Value};
use yeollin_core::{migrate_core, AccountPlace, AccountPlaces, Discarded, Event, EventBus};

async fn site() -> DatabaseConnection {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    migrate_core(&db).await.unwrap();
    db
}

async fn one(db: &DatabaseConnection, sql: &str) -> Value {
    let row = db.query_one_raw(Statement::from_string(DbBackend::Sqlite, sql)).await.unwrap();
    row.unwrap().try_get_by_index(0).unwrap()
}

/// As the trash has it, with words of its own that are no usernames.
#[rstest]
#[case::entry(
    json!({ "entry": { "author": "haneul", "updated_by": "haneul", "title": "haneul" } }),
    json!({ "entry": { "author": "", "updated_by": "", "title": "haneul" } })
)]
#[case::translations(
    json!({ "translations": [{ "updated_by": "haneul" }, { "updated_by": "seojun" }] }),
    json!({ "translations": [{ "updated_by": "" }, { "updated_by": "seojun" }] })
)]
#[case::own_part_of_a_plugin(
    json!({ "own": { "uploaded_by": "haneul" } }),
    json!({ "own": { "uploaded_by": "" } })
)]
#[case::as_answers_have_it(json!({ "uploadedBy": "haneul" }), json!({ "uploadedBy": "" }))]
#[case::what_someone_wrote(
    json!({ "entry": { "author": "haneul", "fields": { "author": "haneul" } } }),
    json!({ "entry": { "author": "", "fields": { "author": "haneul" } } })
)]
#[case::part_of_another_username(json!({ "author": "haneul2" }), json!({ "author": "haneul2" }))]
#[case::nobody(json!({ "author": null }), json!({ "author": null }))]
#[tokio::test]
async fn what_comes_back_from_the_trash_is_of_a_deleted_account(
    #[case] data: Value,
    #[case] expected: Value,
) {
    let db = site().await;
    let item = Discarded {
        id: "about".to_string(),
        kind: "content.pages".to_string(),
        name: "About".to_string(),
        storage: None,
        size_bytes: 0,
        data,
        parent: None,
    };
    item.store(&db, "haneul").await.unwrap();
    db.execute_unprepared("CREATE TABLE plugin_files (uploaded_by TEXT)").await.unwrap();
    let own = AccountPlace::Column { table: "plugin_files", column: "uploaded_by" };
    let places = AccountPlaces::new(vec![own]);
    places.forget(&db, &["haneul".to_string()]).await.unwrap();

    assert_eq!(one(&db, "SELECT data FROM trash").await, expected);
    let left = "SELECT json_group_array(id) FROM trash WHERE deleted_by = ''";
    assert_eq!(one(&db, left).await, json!(["about"]));
}

/// A part of a form is called `fields`, like what people write into content.
#[tokio::test]
async fn a_json_column_forgets_only_what_it_is_asked_to() {
    let db = site().await;
    db.execute_unprepared(
        r#"CREATE TABLE plugin_forms (id TEXT PRIMARY KEY, edits TEXT);
        INSERT INTO plugin_forms VALUES
            ('a', '{"fields":{"editedBy":"haneul","revision":2},"name":{"editedBy":"seojun","author":"haneul"}}'),
            ('b', '{"name":{"editedBy":"haneul2"}}')"#,
    )
    .await
    .unwrap();
    let edits = AccountPlace::Json { table: "plugin_forms", column: "edits", keys: &["editedBy"] };
    AccountPlaces::new(vec![edits]).forget(&db, &["haneul".to_string()]).await.unwrap();

    let left = "SELECT json_group_array(json(edits)) FROM plugin_forms ORDER BY id";
    let expected = json!([
        {
            "fields": { "editedBy": "", "revision": 2 },
            "name": { "editedBy": "seojun", "author": "haneul" },
        },
        { "name": { "editedBy": "haneul2" } },
    ]);
    assert_eq!(one(&db, left).await, expected);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Changed {
    actor: &'static str,
    author: &'static str,
    from: &'static str,
}

impl Event for Changed {
    const NAME: &'static str = "test.changed";
    const AUDIT: bool = true;
}

/// `from` is the role in one event and a person in another one.
#[rstest]
#[case::told(vec![AccountPlace::event::<Changed>(&["from"])], "")]
#[case::of_another_event(
    vec![AccountPlace::Event { name: "test.other", keys: &["from"] }],
    "haneul"
)]
#[case::not_told(vec![], "haneul")]
#[tokio::test]
async fn the_activity_log_forgets_as_well(#[case] own: Vec<AccountPlace>, #[case] from: &str) {
    let db = site().await;
    let events = EventBus::new(db.clone(), []).unwrap();
    let mut transaction = events.begin().await.unwrap();
    let changed = Changed { actor: "seojun", author: "haneul", from: "haneul" };
    transaction.emit(&changed).await.unwrap();
    transaction.commit().await.unwrap();
    AccountPlaces::new(own).forget(&db, &["haneul".to_string()]).await.unwrap();

    let expected = json!({ "actor": "seojun", "author": "", "from": from });
    assert_eq!(one(&db, "SELECT payload FROM events").await, expected);
}

#[tokio::test]
async fn others_keep_their_names() {
    let db = site().await;
    db.execute_unprepared(
        "INSERT INTO content_deletions (entry_id, deleted_by) VALUES ('a', 'haneul'), ('b', 'seojun')",
    )
    .await
    .unwrap();
    let places = AccountPlaces::default();
    let left = "SELECT json_group_array(deleted_by) FROM content_deletions ORDER BY entry_id";
    places.forget(&db, &[]).await.unwrap();
    assert_eq!(one(&db, left).await, json!(["haneul", "seojun"]));
    places.forget(&db, &["haneul".to_string()]).await.unwrap();
    assert_eq!(one(&db, left).await, json!(["", "seojun"]));
}
