//! Texts that were stored before they could have a format.

use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde::{Deserialize, Serialize};
use yeollin_core::{
    migrate_core, ContentError, ContentFields, ContentPatch, ContentRepository, EventBus,
    LanguageState, NewContent, RichText, TranslationInput,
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

fn page(html: &str) -> Page {
    Page {
        body: RichText::from_html(html),
    }
}

fn body(html: &str) -> ContentPatch<Page> {
    ContentPatch {
        title: None,
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: Some(page(html)),
        fields_to_save: Default::default(),
        base: Default::default(),
    }
}

struct Site {
    pages: ContentRepository<Page>,
    events: EventBus,
    id: String,
}

impl Site {
    /// A page whose body is still a plain string, with a complete translation.
    async fn new() -> Self {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        for (table, values) in [(
            "settings (plugin_name, value)",
            ["site", r#"{"defaultLocale":"ko","languages":[{"code":"en","public":true}]}"#],
        )] {
            db.execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                format!("INSERT INTO {table} VALUES (?, ?)"),
                values.map(Into::into),
            ))
            .await
            .unwrap();
        }
        let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
        let pages = ContentRepository::new(db.clone(), "pages");
        let input = NewContent {
            title: "소개".to_string(),
            slug: "about".to_string(),
            fields: page("<p>x</p>"),
        };
        let id = pages.create(&events, "admin", input).await.unwrap().id;
        let translation = TranslationInput {
            title: "About".to_string(),
            fields: page("<p>x</p>"),
            complete: true,
            source_revision: None,
            revision: None,
        };
        pages
            .save_translation(&events, "admin", &id, "en", translation)
            .await
            .unwrap();
        db.execute_unprepared(r#"UPDATE content_entries SET fields = '{"body":"1 < 2\nend"}'"#)
            .await
            .unwrap();
        Self { pages, events, id }
    }

    async fn save(&self, html: &str) -> Result<LanguageState, ContentError> {
        let saved = self
            .pages
            .update(&self.events, "admin", &self.id, body(html))
            .await?;
        Ok(saved.languages[1].state)
    }
}

#[tokio::test]
async fn a_text_from_before_keeps_its_characters_and_does_not_outdate_translations() {
    let site = Site::new().await;
    let opened = site.pages.get(&site.id).await.unwrap();
    assert_eq!(opened.fields.body.as_html(), "<p>1 &lt; 2<br>end</p>");

    let same = site.save(opened.fields.body.as_html()).await.unwrap();
    assert_eq!(same, LanguageState::Complete);
    let after = site.pages.get(&site.id).await.unwrap();
    assert_eq!(after.content_edit, opened.content_edit, "nothing changed");
    let changed = site.save("<p>1 &lt; 3</p>").await.unwrap();
    assert_eq!(changed, LanguageState::Outdated);
}

#[tokio::test]
async fn empty_paragraphs_cannot_be_published() {
    let site = Site::new().await;
    site.save("<p></p><p><br></p>").await.unwrap();
    let refused = site
        .pages
        .publish(&site.events, "admin", &site.id)
        .await
        .unwrap_err();
    assert!(matches!(refused, ContentError::Incomplete(missing) if missing == ["body"]));
}
