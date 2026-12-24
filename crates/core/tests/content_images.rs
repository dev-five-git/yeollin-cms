//! Content that refers to images in an application without a plugin that serves them.

use sea_orm::{Database, DatabaseConnection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use yeollin_core::{
    migrate_core, AuditFilter, ContentError, ContentFields, ContentPatch, ContentRepository,
    EventBus, Images, NewContent, RichText,
};

const IMAGE: &str = "media:0123456789abcdef0123456789abcdef";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    body: RichText,
    hero_image: Option<String>,
    hero_alt: String,
}

impl ContentFields for Page {
    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }

    fn missing_media_text(&self) -> Vec<&'static str> {
        let missing = self.hero_image.is_some() && self.hero_alt.is_empty();
        missing.then_some("heroAlt").into_iter().collect()
    }

    fn media(&self) -> Option<&str> {
        self.hero_image.as_deref()
    }

    fn clear_media_text(&mut self) {
        self.hero_alt.clear();
    }
}

/// With an image in the text and one of its own.
fn page(text: &str, alt: &str) -> Page {
    Page {
        body: RichText::from_html(&format!(r#"{text}<img src="{IMAGE}" alt="정문">"#)),
        hero_image: Some(IMAGE.to_string()),
        hero_alt: alt.to_string(),
    }
}

struct Site {
    db: DatabaseConnection,
    events: EventBus,
    id: String,
}

impl Site {
    async fn new(fields: Page) -> Self {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
        let input = NewContent {
            title: "소개".to_string(),
            slug: "about".to_string(),
            fields,
        };
        let id = ContentRepository::new(db.clone(), "pages")
            .create(&events, "admin", input)
            .await
            .unwrap()
            .id;
        Self { db, events, id }
    }

    /// The same entries in an application with or without the plugin.
    fn pages(&self, images: Images) -> ContentRepository<Page> {
        ContentRepository::new(self.db.clone(), "pages").with_images(images)
    }

    async fn publish(&self, images: Images) -> Result<(), ContentError> {
        self.pages(images).publish(&self.events, "admin", &self.id).await.map(|_| ())
    }

    async fn published(&self, images: Images) -> Page {
        self.pages(images).published("about", None).await.unwrap().record.fields
    }
}

#[tokio::test]
async fn images_are_left_out_for_visitors_and_come_back_with_the_plugin() {
    let stored = page("<p>본문</p>", "본관");
    let site = Site::new(stored.clone()).await;
    site.publish(Images::Missing).await.unwrap();

    let shown = site.published(Images::Missing).await;
    assert_eq!(shown.body.as_html(), "<p>본문</p>");
    assert_eq!((shown.hero_image, shown.hero_alt.as_str()), (None, ""));
    let edited = site.pages(Images::Missing).get(&site.id).await.unwrap();
    assert_eq!(edited.fields, stored, "nothing is lost for whoever edits the page");
    assert_eq!(site.published(Images::Served).await, stored);

    // Webhooks pass on what the event has.
    let (records, _) = site.events.audited_events(0, 10, &AuditFilter::default()).await.unwrap();
    let event = records.iter().find(|record| record.name == "content.published").unwrap();
    assert_eq!(event.payload["content"]["fields"]["heroImage"], Value::Null);
    assert!(!event.payload.to_string().contains(IMAGE), "{}", event.payload);
}

#[tokio::test]
async fn descriptions_are_only_needed_where_the_image_shows() {
    let site = Site::new(page("<p>본문</p>", "")).await;
    let refused = site.publish(Images::Served).await.unwrap_err();
    assert!(matches!(&refused, ContentError::Incomplete(missing) if missing == &["heroAlt"]));
    site.publish(Images::Missing).await.unwrap();

    // Back with the plugin the page stays public, and the next change asks for it.
    assert_eq!(site.published(Images::Served).await.hero_alt, "");
    let change = |text: &str| ContentPatch {
        title: Some(text.to_string()),
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: None,
        fields_to_save: Default::default(),
        base: Default::default(),
    };
    let save = async |images: Images, title: &str| {
        site.pages(images).update(&site.events, "admin", &site.id, change(title)).await
    };
    assert!(save(Images::Missing, "기관 소개").await.is_ok());
    assert!(matches!(save(Images::Served, "재단 소개").await, Err(ContentError::Incomplete(_))));
}

#[tokio::test]
async fn a_text_of_images_alone_would_be_an_empty_page() {
    let site = Site::new(page("", "본관")).await;
    let refused = site.publish(Images::Missing).await.unwrap_err();
    assert!(matches!(&refused, ContentError::Incomplete(missing) if missing == &["body"]));
    site.publish(Images::Served).await.unwrap();
}
