//! Changes of content that are part of something larger.

use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde::{Deserialize, Serialize};
use yeollin_core::{
    migrate_core, ContentError, ContentFields, ContentPatch, ContentQuery, ContentRepository,
    ContentStatus, EventBus, NewContent, RichText,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Page {
    body: RichText,
}

impl ContentFields for Page {
    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }
}

fn page(slug: &str, text: &str) -> NewContent<Page> {
    NewContent {
        title: "소개".to_string(),
        slug: slug.to_string(),
        fields: Page {
            body: RichText::from_html(text),
        },
    }
}

async fn events_kept(db: &DatabaseConnection) -> usize {
    let all = Statement::from_string(DbBackend::Sqlite, "SELECT id FROM events");
    db.query_all_raw(all).await.unwrap().len()
}

#[tokio::test]
async fn everything_is_saved_at_once_and_nobody_hears_of_it() {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    migrate_core(&db).await.unwrap();
    let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
    let pages = ContentRepository::<Page>::new(db.clone(), "pages");

    let transaction = events.begin().await.unwrap();
    let tx = transaction.connection();
    let id = pages.create_in(tx, "admin", page("about", "<p>본문</p>")).await.unwrap().id;
    let patch = ContentPatch {
        title: Some("기관 소개".to_string()),
        slug: Some("us".to_string()),
        remember_old_slug: true,
        old_slugs: None,
        fields: None,
        fields_to_save: Default::default(),
        base: Default::default(),
    };
    let update = pages.update_in(tx, "admin", &id, patch).await.unwrap();
    assert_eq!(update.changes.added, ["about"]);
    let publish = pages.transition_in(tx, "admin", &id, ContentStatus::Published);
    assert!(publish.await.unwrap().1);
    let again = pages.transition_in(tx, "admin", &id, ContentStatus::Published);
    assert!(!again.await.unwrap().1, "it was published already");
    transaction.commit().await.unwrap();

    let entry = pages.get(&id).await.unwrap();
    assert_eq!((entry.title.as_str(), entry.slug.as_str()), ("기관 소개", "us"));
    assert_eq!(entry.status, ContentStatus::Published);
    assert_eq!(events_kept(&db).await, 0, "whoever does more has to tell of it");

    // One part fails, and nothing of the others stays.
    let transaction = events.begin().await.unwrap();
    let tx = transaction.connection();
    let empty = pages.create_in(tx, "admin", page("empty", "")).await.unwrap().id;
    let refused = pages.transition_in(tx, "admin", &empty, ContentStatus::Published).await;
    assert!(matches!(refused, Err(ContentError::Incomplete(_))));
    transaction.rollback().await.unwrap();
    assert_eq!(pages.list(ContentQuery::default()).await.unwrap().total, 1);
}
