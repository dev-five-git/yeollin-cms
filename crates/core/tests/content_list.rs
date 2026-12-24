//! Searching, filtering, and sorting a collection.

use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde::{Deserialize, Serialize};
use yeollin_core::{
    entry_title_contains, entry_was_published, migrate_core, ContentError, ContentFields, ContentQuery, ContentRepository, ContentSort,
    ContentStatus, EventBus, NewContent, SortOrder, TranslationInput,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Page {
    body: String,
}

impl ContentFields for Page {
    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }
}

fn page(body: &str) -> Page {
    Page {
        body: body.to_string(),
    }
}

struct Site {
    pages: ContentRepository<Page>,
    events: EventBus,
}

impl Site {
    /// Korean by default, with English that is not public yet.
    async fn new() -> Self {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let settings = serde_json::json!({
            "defaultLocale": "ko",
            "languages": [{ "code": "en", "public": false }],
            "name": "",
        });
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT OR REPLACE INTO settings (plugin_name, value) VALUES ('site', ?)",
            [settings.into()],
        ))
        .await
        .unwrap();
        let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
        let pages = ContentRepository::new(db, "pages");
        Self { pages, events }
    }

    async fn add(&self, title: &str, slug: &str, body: &str) -> String {
        let input = NewContent {
            title: title.to_string(),
            slug: slug.to_string(),
            fields: page(body),
        };
        let added = self.pages.create(&self.events, "admin", input).await;
        added.unwrap().id
    }

    async fn translate(&self, id: &str, complete: bool) {
        let input = TranslationInput {
            title: "Title".to_string(),
            fields: page("Body"),
            complete,
            source_revision: None,
            revision: None,
        };
        self.pages
            .save_translation(&self.events, "admin", id, "en", input)
            .await
            .unwrap();
    }

    /// Slugs on the page and the total.
    async fn list(&self, query: ContentQuery) -> (Vec<String>, u64) {
        let found = self.pages.list(query).await.unwrap();
        let slugs = found.entries.into_iter().map(|entry| entry.slug);
        (slugs.collect(), found.total)
    }
}

fn by_title() -> ContentQuery {
    ContentQuery {
        page: 1,
        page_size: 20,
        sort: ContentSort::Title,
        order: SortOrder::Asc,
        ..ContentQuery::default()
    }
}

#[tokio::test]
async fn search_looks_at_titles_and_slugs() {
    let site = Site::new().await;
    site.add("A 기관 소개", "about", "본문").await;
    site.add("B About us", "company", "본문").await;
    site.add("C 할인 50%", "sale", "본문").await;
    let search = |text: &str| ContentQuery {
        search: Some(text.to_string()),
        ..by_title()
    };
    assert_eq!(site.list(search(" ABOUT ")).await.0, ["about", "company"]);
    assert_eq!(site.list(search("소개")).await.0, ["about"]);
    assert_eq!(site.list(search("%")).await.0, ["sale"]);
    assert_eq!(site.list(search("_")).await.1, 0);
    assert_eq!(site.list(search("  ")).await.1, 3);
}

#[tokio::test]
async fn unfinished_languages_are_found_across_the_collection() {
    let site = Site::new().await;
    let done = site.add("A", "done", "본문").await;
    let outdated = site.add("B", "outdated", "본문").await;
    let started = site.add("C", "started", "본문").await;
    site.add("D", "missing", "").await;
    site.translate(&done, true).await;
    site.translate(&outdated, true).await;
    site.translate(&started, false).await;
    let edit = yeollin_core::ContentPatch {
        title: None,
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: Some(page("새 본문")),
        fields_to_save: Default::default(),
        base: Default::default(),
    };
    site.pages
        .update(&site.events, "admin", &outdated, edit)
        .await
        .unwrap();
    for id in [&done, &outdated] {
        site.pages.publish(&site.events, "admin", id).await.unwrap();
    }

    let incomplete = |code: &str| ContentQuery {
        incomplete: Some(code.to_string()),
        ..by_title()
    };
    let (slugs, total) = site.list(incomplete("en")).await;
    assert_eq!((slugs, total), (vec!["outdated".into(), "started".into(), "missing".into()], 3));
    assert_eq!(site.list(incomplete("ko")).await.0, ["missing"]);

    let published = ContentQuery {
        status: Some(ContentStatus::Published),
        ..incomplete("en")
    };
    assert_eq!(site.list(published).await, (vec!["outdated".into()], 1));

    let second = ContentQuery {
        page: 2,
        page_size: 2,
        ..incomplete("en")
    };
    assert_eq!(site.list(second).await, (vec!["missing".into()], 3));

    let unknown = site.pages.list(incomplete("fr")).await.unwrap_err();
    assert!(matches!(unknown, ContentError::UnknownLanguage(code) if code == "fr"));
}

#[tokio::test]
async fn the_latest_edit_comes_first_by_default() {
    let site = Site::new().await;
    site.add("A", "first", "본문").await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    site.add("B", "second", "본문").await;
    let latest = ContentQuery {
        page_size: 20,
        ..ContentQuery::default()
    };
    assert_eq!(site.list(latest).await.0, ["second", "first"]);
    assert_eq!(site.list(by_title()).await.0, ["first", "second"]);
}

#[tokio::test]
async fn entries_that_never_were_published_are_sorted_by_their_creation() {
    let site = Site::new().await;
    let first = site.add("A", "a", "본문").await;
    site.add("B", "b", "본문").await;
    site.add("C", "c", "본문").await;
    let by_time = || ContentQuery {
        sort: ContentSort::PublishedAt,
        order: SortOrder::Desc,
        ..by_title()
    };
    assert_eq!(site.list(by_time()).await.0, ["c", "b", "a"]);
    site.pages.publish(&site.events, "admin", &first).await.unwrap();
    assert_eq!(site.list(by_time()).await.0, ["a", "c", "b"]);
    site.pages.unpublish(&site.events, "admin", &first).await.unwrap();
    assert_eq!(site.list(by_time()).await.0, ["a", "c", "b"], "it was published before");

    for (was, slugs) in [(true, vec!["a"]), (false, vec!["c", "b"])] {
        let only = ContentQuery {
            only: vec![entry_was_published(was)],
            ..by_time()
        };
        assert_eq!(site.list(only).await.0, slugs);
    }
    let pinned = ContentQuery {
        first: Some(entry_title_contains("b")),
        ..by_time()
    };
    assert_eq!(site.list(pinned).await.0, ["b", "a", "c"]);
}
