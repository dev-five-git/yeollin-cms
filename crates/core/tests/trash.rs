//! Content on its way into the trash and back.

use rstest::rstest;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use yeollin_core::{
    has_content, list_trash, migrate_core, purge_expired_trash, purge_trash, restore_content,
    suggest_slug, take_from_trash, take_parts, trash_size, ContentBase, ContentError,
    ContentFields, ContentPatch, ContentRecord, ContentRepository, ContentStatus, Discarded,
    EventBus, FieldsToSave, NewContent, RuntimeStorage, TranslationInput, Trash, TrashFilter,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Page {
    body: String,
}

impl ContentFields for Page {}

fn page(body: &str) -> Page {
    Page {
        body: body.to_string(),
    }
}

fn old_slugs(entry: &ContentRecord<Page>) -> Vec<&str> {
    entry.old_slugs.iter().map(|old| old.slug.as_str()).collect()
}

struct Site {
    db: DatabaseConnection,
    events: EventBus,
    pages: ContentRepository<Page>,
}

impl Site {
    async fn new() -> Self {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let site = json!({
            "name": "", "defaultLocale": "ko", "languages": [{ "code": "en", "public": true }],
        });
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT OR REPLACE INTO settings (plugin_name, value) VALUES ('site', ?)",
            [site.into()],
        ))
        .await
        .unwrap();
        Self {
            events: EventBus::new(db.clone(), std::iter::empty()).unwrap(),
            pages: ContentRepository::new(db.clone(), "pages"),
            db,
        }
    }

    async fn write(&self, title: &str, slug: &str) -> ContentRecord<Page> {
        let input = NewContent {
            title: title.to_string(),
            slug: slug.to_string(),
            fields: page("본문"),
        };
        self.pages.create(&self.events, "lee", input).await.unwrap()
    }

    /// The old slug keeps leading to the entry.
    async fn move_to(&self, id: &str, slug: &str) {
        let patch = ContentPatch {
            title: None,
            slug: Some(slug.to_string()),
            remember_old_slug: true,
            old_slugs: None,
            fields: None,
            fields_to_save: FieldsToSave::All,
            base: ContentBase::default(),
        };
        self.pages.update(&self.events, "lee", id, patch).await.unwrap();
    }

    async fn delete(&self, id: &str) {
        self.pages.delete(&self.events, Trash::Kept, "kim", id).await.unwrap();
    }

    async fn restore(&self, id: &str, slug: Option<&str>) -> Result<(), ContentError> {
        let mut transaction = self.events.begin().await.unwrap();
        let item = take_from_trash(transaction.connection(), id).await.unwrap().unwrap();
        restore_content(&mut transaction, &Default::default(), "kim", &item, slug).await?;
        transaction.commit().await.unwrap();
        Ok(())
    }

    async fn names(&self) -> Vec<String> {
        let filter = TrashFilter {
            kinds: ["content.pages", "media", "boards"].map(str::to_string).to_vec(),
            ..Default::default()
        };
        let (items, total) = list_trash(&self.db, &filter, 1, 20).await.unwrap();
        assert_eq!(items.len() as u64, total);
        items.into_iter().map(|item| item.name).collect()
    }
}

#[tokio::test]
async fn an_entry_comes_back_as_a_draft_with_everything_it_had() {
    let site = Site::new().await;
    let opened = site.write("소개", "first").await;
    let id = opened.id.as_str();
    site.move_to(id, "second").await;
    site.move_to(id, "about").await;
    let translation = TranslationInput {
        title: "About".to_string(),
        fields: page("Text"),
        complete: true,
        source_revision: None,
        revision: None,
    };
    site.pages
        .save_translation(&site.events, "lee", id, "en", translation)
        .await
        .unwrap();
    site.pages.publish(&site.events, "lee", id).await.unwrap();
    let before = site.pages.get(id).await.unwrap();

    site.delete(id).await;
    assert_eq!(site.names().await, ["소개"]);
    let gone = site.pages.get(id).await.unwrap_err();
    assert!(matches!(gone, ContentError::Deleted { restorable: true, .. }), "{gone:?}");
    // It may come back, so its language still counts.
    assert!(has_content(&site.db).await.unwrap());
    // Its slugs are free, and one of them is used by another entry now.
    let other = site.write("다른 글", "second").await;

    site.restore(id, None).await.unwrap();
    assert!(site.names().await.is_empty());
    let after = site.pages.get(id).await.unwrap();
    assert_eq!((after.status, &after.published_at), (ContentStatus::Draft, &None));
    assert_eq!((after.title.as_str(), after.slug.as_str()), ("소개", "about"));
    assert_eq!(after.fields, before.fields);
    assert_eq!(old_slugs(&after), ["first"]);
    assert_eq!(after.first_published_at, before.first_published_at);
    assert_eq!((after.author.as_str(), after.updated_by.as_str()), ("lee", "kim"));
    let english = site.pages.translation(id, "en").await.unwrap();
    assert_eq!((english.title.as_str(), english.complete), ("About", true));
    assert_eq!(site.pages.get(&other.id).await.unwrap().slug, "second");

    // Whoever still has it open can save it again, and it can be deleted once more.
    assert_eq!(after.content_edit, before.content_edit);
    site.delete(id).await;
    assert_eq!(site.names().await, ["소개"]);
}

#[tokio::test]
async fn nothing_waits_where_no_plugin_could_bring_it_back() {
    let site = Site::new().await;
    let id = site.write("소개", "about").await.id;
    site.pages.delete(&site.events, Trash::Skipped, "kim", &id).await.unwrap();

    assert!(site.names().await.is_empty());
    assert!(!has_content(&site.db).await.unwrap());
    let gone = site.pages.get(&id).await.unwrap_err();
    assert!(matches!(gone, ContentError::Deleted { restorable: false, .. }), "{gone:?}");
}

#[rstest]
#[case::the_slug_of_another_entry(false)]
#[case::an_old_slug_of_another_entry(true)]
#[tokio::test]
async fn an_entry_whose_slug_is_taken_needs_another_one(#[case] moved: bool) {
    let site = Site::new().await;
    let first = site.write("소개", "about").await;
    site.delete(&first.id).await;
    let second = site.write("새 소개", "about").await;
    site.write("또 다른 소개", "about-2").await;
    if moved {
        site.move_to(&second.id, "company").await;
    }

    let taken = site.restore(&first.id, None).await.unwrap_err();
    assert!(matches!(
        taken,
        ContentError::DuplicateSlug(_) | ContentError::OldSlug { .. }
    ));
    assert_eq!(site.names().await, ["소개"], "it stays in the trash");

    let transaction = site.events.begin().await.unwrap();
    let item = take_from_trash(transaction.connection(), &first.id).await.unwrap().unwrap();
    assert_eq!(suggest_slug(&transaction, &item).await.unwrap(), "about-3");
    transaction.rollback().await.unwrap();

    site.restore(&first.id, Some("about-3")).await.unwrap();
    assert_eq!(site.pages.get(&first.id).await.unwrap().slug, "about-3");
}

/// Items from before an upgrade wait in the trash as that version has written them.
#[tokio::test]
async fn an_entry_that_an_earlier_version_deleted_comes_back() {
    let site = Site::new().await;
    let at = "2026-12-24T17:00:00+09:00";
    let entry = json!({
        "id": "a1", "collection": "pages", "title": "소개", "slug": "about", "status": "published",
        "author": "lee", "fields": { "body": "본문" }, "created_at": at, "updated_at": at,
        "published_at": at, "updated_by": "lee", "first_published_at": at,
        "first_published_by": "lee", "text_revision": 1, "text_changed_at": at,
        "media_revision": 0, "media_changed_at": null, "content_edit": 2, "content_edited_at": at,
        "content_edited_by": "lee", "slug_edit": 0, "slug_edited_at": null, "slug_edited_by": null,
        "media_edit": 0, "media_edited_at": null, "media_edited_by": null,
    });
    let item = Discarded {
        id: "a1".to_string(),
        kind: "content.pages".to_string(),
        name: "소개".to_string(),
        storage: None,
        size_bytes: 0,
        data: json!({
            "locale": "ko", "entry": entry,
            "old_slugs": [
                { "collection": "pages", "slug": "first", "entry_id": "a1", "created_at": at },
            ],
            "translations": [{
                "entry_id": "a1", "locale": "en", "title": "About", "fields": { "body": "Text" },
                "complete": true, "source_revision": 1, "updated_by": "lee", "updated_at": at,
                "content_edit": 1,
            }],
        }),
        parent: None,
    };
    item.store(&site.db, "kim").await.unwrap();

    site.restore("a1", None).await.unwrap();
    let entry = site.pages.get("a1").await.unwrap();
    assert_eq!((entry.title.as_str(), old_slugs(&entry)), ("소개", vec!["first"]));
    assert_eq!(site.pages.translation("a1", "en").await.unwrap().title, "About");
}

#[tokio::test]
async fn items_and_their_files_are_gone_after_thirty_days() {
    let site = Site::new().await;
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("logo.png");
    std::fs::write(&source, b"png").unwrap();
    let storage = RuntimeStorage::new(folder.path().join("storage"));
    let days = |days: i64| (chrono::Utc::now() - chrono::Duration::days(days)).to_rfc3339();
    for (id, name, age) in [("aa01", "옛 로고.png", 31), ("bb02", "새 로고.png", 29)] {
        storage.store_file("media", id, &source).await.unwrap();
        let item = Discarded {
            id: id.to_string(),
            kind: "media".to_string(),
            name: name.to_string(),
            storage: Some("media".to_string()),
            size_bytes: 3,
            data: Value::Null,
            parent: None,
        };
        item.store(&site.db, "kim").await.unwrap();
        site.db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE trash SET deleted_at = ? WHERE id = ?",
                [days(age).replace('T', " ").replace("+00:00", " +00:00").into(), id.into()],
            ))
            .await
            .unwrap();
    }
    assert_eq!(trash_size(&site.db, "media").await.unwrap(), 6);

    assert_eq!(purge_expired_trash(&site.events, Some(&storage)).await.unwrap(), 1);
    assert_eq!(site.names().await, ["새 로고.png"]);
    assert_eq!(trash_size(&site.db, "media").await.unwrap(), 3);
    assert!(storage.open_file("media", "aa01").await.is_err());
    assert!(storage.open_file("media", "bb02").await.is_ok());
    assert_eq!(purge_expired_trash(&site.events, Some(&storage)).await.unwrap(), 0);
}

/// A board with a post, and a file of that post.
#[rstest]
#[case::restored(true)]
#[case::purged(false)]
#[tokio::test]
async fn parts_go_with_what_they_belong_to(#[case] restored: bool) {
    let site = Site::new().await;
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("poster.pdf");
    std::fs::write(&source, b"pdf").unwrap();
    let storage = RuntimeStorage::new(folder.path().join("storage"));
    storage.store_file("boards", "file", &source).await.unwrap();
    for (id, parent) in [("board", None), ("post", Some("board")), ("file", Some("post"))] {
        let item = Discarded {
            id: id.to_string(),
            kind: "boards".to_string(),
            name: id.to_string(),
            storage: (id == "file").then(|| "boards".to_string()),
            size_bytes: 0,
            data: Value::Null,
            parent: parent.map(str::to_string),
        };
        item.store(&site.db, "kim").await.unwrap();
    }
    assert_eq!(site.names().await, ["board"]);
    assert!(take_from_trash(&site.db, "post").await.unwrap().is_none(), "only with its board");

    if restored {
        take_from_trash(&site.db, "board").await.unwrap().unwrap();
        let mut found = vec![];
        for parent in ["board", "post"] {
            found.extend(take_parts(&site.db, parent).await.unwrap().into_iter().map(|part| part.id));
        }
        assert_eq!(found, ["post", "file"]);
    } else {
        let ids = ["board".to_string()];
        assert_eq!(purge_trash(&site.events, Some(&storage), Some("kim"), &ids).await.unwrap(), 1);
    }
    for parent in ["board", "post"] {
        assert!(take_parts(&site.db, parent).await.unwrap().is_empty());
    }
    assert_eq!(storage.open_file("boards", "file").await.is_ok(), restored);
}
