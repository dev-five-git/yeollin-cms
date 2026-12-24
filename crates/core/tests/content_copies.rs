//! Entries that people work on while visitors still see what they said before.

use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde::{Deserialize, Serialize};
use serde_json::json;
use yeollin_core::{
    change_languages, copy_entry, drop_copy, find_copies, language_progress, media_uses,
    migrate_core, take_over_copy, ContentBase, ContentCollectionRegistration, ContentCollections,
    ContentError, ContentFields, ContentLanguages, ContentPatch, ContentQuery, ContentRepository,
    ContentStatus, EventBus, FieldsToSave, Images, NewContent, TranslationInput, Trash,
};

const IMAGE: &str = "media:0123456789abcdef0123456789abcdef";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Page {
    body: String,
    #[serde(default)]
    image: Option<String>,
}

impl ContentFields for Page {
    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }

    fn media(&self) -> Option<&str> {
        self.image.as_deref()
    }

    fn share_media(&mut self, source: &Self) {
        self.image.clone_from(&source.image);
    }
}

fn page(body: &str) -> Page {
    Page {
        body: body.to_string(),
        image: None,
    }
}

struct Site {
    db: DatabaseConnection,
    events: EventBus,
    pages: ContentRepository<Page>,
    copies: ContentRepository<Page>,
    collections: ContentCollections,
}

impl Site {
    /// With one page that is public in Korean and English.
    async fn new() -> (Self, String) {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let shape =
            ContentCollectionRegistration::new::<Page>("pages", "Pages", 0, json!({})).shape();
        let site = Self {
            events: EventBus::new(db.clone(), std::iter::empty()).unwrap(),
            pages: ContentRepository::new(db.clone(), "pages"),
            copies: ContentRepository::of_copies(db.clone(), "pages.copy"),
            collections: ContentCollections::new([shape], Images::Served),
            db,
        };
        let languages = json!({
            "name": "", "defaultLocale": "ko", "languages": [{ "code": "en", "public": true }],
        });
        site.db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT OR REPLACE INTO settings (plugin_name, value) VALUES ('site', ?)",
                [languages.into()],
            ))
            .await
            .unwrap();
        let input = NewContent {
            title: "소개".to_string(),
            slug: "about".to_string(),
            fields: page("본문"),
        };
        let id = site.pages.create(&site.events, "lee", input).await.unwrap().id;
        site.translate(&site.pages, &id, "Text").await;
        site.pages.publish(&site.events, "lee", &id).await.unwrap();
        (site, id)
    }

    async fn copy(&self, id: &str) -> String {
        let transaction = self.events.begin().await.unwrap();
        let copy = copy_entry(transaction.connection(), id).await.unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(copy.of, id);
        copy.id
    }

    async fn change(&self, id: &str, title: &str, fields: Page, seen: i32) {
        let patch = ContentPatch {
            title: Some(title.to_string()),
            slug: None,
            remember_old_slug: false,
            old_slugs: None,
            fields: Some(fields),
            fields_to_save: FieldsToSave::All,
            base: ContentBase {
                content: Some(seen),
                ..ContentBase::default()
            },
        };
        self.copies.update(&self.events, "kim", id, patch).await.unwrap();
    }

    async fn translate(&self, pages: &ContentRepository<Page>, id: &str, body: &str) {
        let input = TranslationInput {
            title: "About".to_string(),
            fields: page(body),
            complete: true,
            source_revision: None,
            revision: None,
        };
        pages.save_translation(&self.events, "kim", id, "en", input).await.unwrap();
    }

    /// Titles and texts in Korean and in English.
    async fn texts(&self, pages: &ContentRepository<Page>, id: &str) -> [String; 3] {
        let entry = pages.get(id).await.unwrap();
        let english = pages.translation(id, "en").await.unwrap();
        [entry.title, entry.fields.body, english.fields.body]
    }
}

#[tokio::test]
async fn visitors_see_the_entry_until_it_takes_its_copy_over() {
    let (site, id) = Site::new().await;
    let copy = site.copy(&id).await;
    let changed = Page {
        image: Some(IMAGE.to_string()),
        ..page("고친 본문")
    };
    site.change(&copy, "새 소개", changed, 0).await;
    site.translate(&site.copies, &copy, "New text").await;

    assert_eq!(site.texts(&site.pages, &id).await, ["소개", "본문", "Text"]);
    assert_eq!(site.pages.list(ContentQuery::default()).await.unwrap().total, 1);
    let progress = language_progress(&site.db, &site.collections, Trash::Kept).await.unwrap();
    assert_eq!((progress[0].collections.len(), progress[0].collections[0].total), (1, 1));
    // The library tells of the entry before someone deletes the image.
    let uses = media_uses(&site.db, IMAGE).await.unwrap();
    assert_eq!(uses.len(), 1);
    assert_eq!((uses[0].collection.as_str(), &uses[0].id), ("pages", &id));

    let transaction = site.events.begin().await.unwrap();
    let again = copy_entry(transaction.connection(), &id).await;
    assert!(matches!(again, Err(ContentError::DuplicateSlug(_))));
    take_over_copy(transaction.connection(), &copy).await.unwrap();
    transaction.commit().await.unwrap();
    assert_eq!(site.texts(&site.pages, &id).await, ["새 소개", "고친 본문", "New text"]);
    let entry = site.pages.get(&id).await.unwrap();
    assert_eq!((entry.slug.as_str(), entry.status), ("about", ContentStatus::Published));
    assert!(entry.published_at.is_some());
    // Whoever has the old text open hears of the change.
    assert_eq!(entry.content_edit.revision, 1);
    assert!(find_copies(&site.db, "pages", &[id]).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_copy_can_be_unfinished_and_dropped() {
    let (site, id) = Site::new().await;
    let copy = site.copy(&id).await;
    site.change(&copy, "새 소개", page(""), 0).await;
    let checked = site.copies.check_complete(&site.db, &copy).await;
    assert!(matches!(checked, Err(ContentError::Incomplete(missing)) if missing == ["body"]));
    site.pages.check_complete(&site.db, &id).await.unwrap();

    let transaction = site.events.begin().await.unwrap();
    drop_copy(transaction.connection(), &copy).await.unwrap();
    transaction.commit().await.unwrap();
    assert_eq!(site.texts(&site.pages, &id).await, ["소개", "본문", "Text"]);
    assert!(matches!(site.copies.get(&copy).await, Err(ContentError::NotFound)));
}

/// It says the same in the language that is the default one now, as far as there is a text.
#[tokio::test]
async fn copies_follow_the_default_language() {
    let (site, id) = Site::new().await;
    let copy = site.copy(&id).await;
    site.change(&copy, "새 소개", page("고친 본문"), 0).await;

    let before = ContentLanguages::load(&site.db).await.unwrap();
    let mut after = before.clone();
    after.default = "en".to_string();
    after.others[0].code = "ko".to_string();
    let mut transaction = site.events.begin().await.unwrap();
    change_languages(&mut transaction, &site.collections, Trash::Kept, &before, &after)
        .await
        .unwrap();
    transaction.commit().await.unwrap();

    let moved = site.copies.get(&copy).await.unwrap();
    assert_eq!((moved.title.as_str(), moved.fields.body.as_str()), ("About", "Text"));
}
