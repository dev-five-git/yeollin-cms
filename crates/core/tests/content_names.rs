//! Content whose title only tells administrators what it is, such as banners.

use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde::{Deserialize, Serialize};
use serde_json::json;
use yeollin_core::{
    migrate_core, ContentBase, ContentFields, ContentPatch, ContentRepository, EventBus,
    FieldsToSave, LanguageState, NewContent, TranslationInput,
};
use LanguageState::{Complete, Draft, Missing, Outdated};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Banner {
    link: String,
}

impl ContentFields for Banner {
    fn has_title() -> bool {
        false
    }

    fn missing_text(&self) -> Vec<&'static str> {
        self.link.is_empty().then_some("link").into_iter().collect()
    }
}

#[tokio::test]
async fn every_language_shares_the_name() {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    migrate_core(&db).await.unwrap();
    let languages = json!({ "defaultLocale": "ko", "languages": [{ "code": "en", "public": true }] });
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "INSERT INTO settings (plugin_name, value) VALUES ('site', ?)",
        [languages.into()],
    ))
    .await
    .unwrap();
    let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
    let banners = ContentRepository::<Banner>::new(db, "banners");
    let link = |link: &str| Banner { link: link.to_string() };
    let input = NewContent {
        title: "축제".to_string(),
        slug: "festival".to_string(),
        fields: link("/ko"),
    };
    let id = banners.create(&events, "admin", input).await.unwrap().id;
    let english = async || {
        let translation = banners.translation(&id, "en").await.unwrap();
        (translation.title, translation.state)
    };
    let translate = async |fields: Banner, complete: bool| {
        let input = TranslationInput {
            revision: None,
            // Nobody writes one.
            title: String::new(),
            fields,
            complete,
            source_revision: None,
        };
        banners.save_translation(&events, "admin", &id, "en", input).await.unwrap();
    };
    let change = async |title: Option<&str>, fields: Option<Banner>| {
        let patch = ContentPatch {
            fields_to_save: FieldsToSave::All,
            base: ContentBase::default(),
            title: title.map(String::from),
            slug: None,
            remember_old_slug: false,
            old_slugs: None,
            fields,
        };
        banners.update(&events, "admin", &id, patch).await.unwrap();
    };
    let named = |name: &str, state| (name.to_string(), state);

    // The name alone is no translation, and a translation is complete without one.
    assert_eq!(english().await, named("축제", Missing));
    translate(link(""), false).await;
    assert_eq!(english().await, named("축제", Missing));
    translate(link("/en"), false).await;
    assert_eq!(english().await, named("축제", Draft));
    translate(link("/en"), true).await;
    assert_eq!(english().await, named("축제", Complete));

    // Another name is nothing that a translator has to look at.
    change(Some("가을 축제"), None).await;
    assert_eq!(english().await, named("가을 축제", Complete));
    change(None, Some(link("/ko/2"))).await;
    assert_eq!(english().await, named("가을 축제", Outdated));
}
