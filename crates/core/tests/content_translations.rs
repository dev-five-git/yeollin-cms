//! Rules for content in several languages.

use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde::{Deserialize, Serialize};
use serde_json::json;
use yeollin_core::{
    media_uses, migrate_core, AuditFilter, ContentError, ContentFields, ContentBase, FieldsToSave, ContentPatch, ContentRepository, EventBus,
    LanguageState, NewContent, TranslationInput, Trash,
};
use LanguageState::{Complete, Draft, Missing, Outdated};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Page {
    body: String,
    image: Option<String>,
    alt: String,
}

impl ContentFields for Page {
    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }

    fn missing_media_text(&self) -> Vec<&'static str> {
        (self.image.is_some() && self.alt.is_empty())
            .then_some("alt")
            .into_iter()
            .collect()
    }

    fn text(&self) -> Result<serde_json::Value, serde_json::Error> {
        Ok(json!(self.body))
    }

    fn media(&self) -> Option<&str> {
        self.image.as_deref()
    }

    fn share_media(&mut self, source: &Self) {
        self.image.clone_from(&source.image);
    }

    fn clear_media_text(&mut self) {
        self.alt.clear();
    }
}

fn page(body: &str, image: Option<&str>, alt: &str) -> Page {
    Page {
        body: body.to_string(),
        image: image.map(String::from),
        alt: alt.to_string(),
    }
}

struct Site {
    db: DatabaseConnection,
    pages: ContentRepository<Page>,
    events: EventBus,
    id: String,
}

impl Site {
    /// A published Korean page on a site that is also in English and Japanese.
    /// Japanese is not public.
    async fn new(fields: Page) -> Self {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
        let pages = ContentRepository::new(db.clone(), "pages");
        let input = NewContent {
            title: "소개".to_string(),
            slug: "about".to_string(),
            fields,
        };
        let id = pages.create(&events, "admin", input).await.unwrap().id;
        let site = Self {
            db,
            pages,
            events,
            id,
        };
        site.set_languages("ko", &[("en", true), ("ja", false)]).await;
        site.pages.publish(&site.events, "admin", &site.id).await.unwrap();
        site
    }

    async fn set_languages(&self, default: &str, others: &[(&str, bool)]) {
        let languages: Vec<_> = others
            .iter()
            .map(|(code, public)| json!({ "code": code, "public": public }))
            .collect();
        let value = json!({ "defaultLocale": default, "languages": languages, "name": "" });
        self.set("site", value).await;
    }

    async fn set(&self, plugin: &str, value: serde_json::Value) {
        self.db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT OR REPLACE INTO settings (plugin_name, value) VALUES (?, ?)",
                [plugin.into(), value.into()],
            ))
            .await
            .unwrap();
    }

    async fn write(&self, title: Option<&str>, fields: Option<Page>) -> Result<(), ContentError> {
        let patch = ContentPatch {
            fields_to_save: FieldsToSave::All,
            base: ContentBase::default(),
            title: title.map(String::from),
            slug: title.is_none().then(|| "about".to_string()),
            remember_old_slug: false,
            old_slugs: None,
            fields,
        };
        self.pages
            .update(&self.events, "editor", &self.id, patch)
            .await
            .map(|_| ())
    }

    async fn translate(
        &self,
        locale: &str,
        fields: Page,
        complete: bool,
    ) -> Result<LanguageState, ContentError> {
        let input = TranslationInput {
            revision: None,
            title: "About".to_string(),
            fields,
            complete,
            source_revision: None,
        };
        self.pages
            .save_translation(&self.events, "translator", &self.id, locale, input)
            .await
            .map(|translation| translation.state)
    }

    async fn states(&self) -> Vec<LanguageState> {
        let record = self.pages.get(&self.id).await.unwrap();
        record.languages.iter().map(|language| language.state).collect()
    }

    /// Body, language, and whether it is the one asked for.
    async fn public(&self, locale: Option<&str>) -> (String, String, bool) {
        let content = self.pages.published("about", locale).await.unwrap();
        (content.record.fields.body, content.locale, content.translated)
    }
}

fn served(body: &str, locale: &str, translated: bool) -> (String, String, bool) {
    (body.to_string(), locale.to_string(), translated)
}

#[tokio::test]
async fn only_a_translation_that_someone_declared_complete_is_public() {
    let site = Site::new(page("본문", None, "")).await;
    assert_eq!(site.states().await, [Complete, Missing, Missing]);
    assert_eq!(site.public(Some("en")).await, served("본문", "ko", false));

    // Every text is there, but nobody has said that it is done.
    assert_eq!(site.translate("en", page("Body", None, ""), false).await.unwrap(), Draft);
    assert_eq!(site.public(Some("en")).await, served("본문", "ko", false));

    assert_eq!(site.translate("en", page("Body", None, ""), true).await.unwrap(), Complete);
    assert_eq!(site.public(Some("en")).await, served("Body", "en", true));
    assert_eq!(site.public(None).await, served("본문", "ko", true));
    assert_eq!(site.public(Some("fr")).await, served("본문", "ko", false));

    site.translate("ja", page("本文", None, ""), true).await.unwrap();
    assert_eq!(
        site.public(Some("ja")).await,
        served("본문", "ko", false),
        "the language itself is not public"
    );

    site.translate("en", page("Body", None, ""), false).await.unwrap();
    assert_eq!(site.public(Some("en")).await, served("본문", "ko", false));
}

#[tokio::test]
async fn an_incomplete_text_cannot_be_declared_complete() {
    let site = Site::new(page("본문", None, "")).await;
    let refused = site.translate("en", page("", None, ""), true).await.unwrap_err();
    assert!(matches!(&refused, ContentError::Incomplete(missing) if missing == &["body"]));
    assert_eq!(site.translate("en", page("", None, ""), false).await.unwrap(), Draft);
    assert!(matches!(
        site.translate("fr", page("Corps", None, ""), false).await,
        Err(ContentError::UnknownLanguage(_))
    ));
}

#[tokio::test]
async fn a_changed_source_outdates_complete_translations_until_they_are_saved() {
    let site = Site::new(page("본문", None, "")).await;
    site.translate("en", page("Body", None, ""), true).await.unwrap();
    site.translate("ja", page("本文", None, ""), false).await.unwrap();

    // Saving the same text again, or only the slug, is not a change.
    site.write(Some("소개"), Some(page("본문", None, ""))).await.unwrap();
    site.write(None, None).await.unwrap();
    assert_eq!(site.states().await, [Complete, Complete, Draft]);

    site.write(None, Some(page("새 본문", None, ""))).await.unwrap();
    assert_eq!(site.states().await, [Complete, Outdated, Draft]);
    assert_eq!(site.public(Some("en")).await, served("Body", "en", true));
    let outdated = site.pages.translation(&site.id, "en").await.unwrap();
    assert!(outdated.text_changed_at.is_some() && outdated.media_changed_at.is_none());

    // Nothing to correct: saving it as it is will do.
    site.translate("en", page("Body", None, ""), true).await.unwrap();
    assert_eq!(site.states().await, [Complete, Complete, Draft]);

    site.write(Some("기관 소개"), None).await.unwrap();
    assert_eq!(site.states().await[1], Outdated, "the title counts as well");
}

#[tokio::test]
async fn a_translator_who_has_not_seen_the_new_source_does_not_clear_the_mark() {
    let site = Site::new(page("본문", None, "")).await;
    site.translate("en", page("Body", None, ""), true).await.unwrap();
    let on_screen = site.pages.translation(&site.id, "en").await.unwrap();
    site.write(None, Some(page("새 본문", None, ""))).await.unwrap();

    let input = TranslationInput {
        revision: None,
        title: "About us".to_string(),
        fields: page("Body", None, ""),
        complete: true,
        source_revision: Some(on_screen.source_revision),
    };
    let saved = site
        .pages
        .save_translation(&site.events, "translator", &site.id, "en", input)
        .await
        .unwrap();
    assert_eq!(saved.state, Outdated);
}

#[tokio::test]
async fn descriptions_of_images_are_optional_if_the_site_says_so() {
    let site = Site::new(page("본문", Some("media:a"), "본관")).await;
    let without = || page("본문", Some("media:a"), "");
    let refused = site.write(None, Some(without())).await.unwrap_err();
    assert!(matches!(&refused, ContentError::Incomplete(missing) if missing == &["alt"]));

    site.set("media", json!({ "altTextRequired": false })).await;
    site.write(None, Some(without())).await.unwrap();
    let state = site.translate("en", page("Body", None, ""), true).await.unwrap();
    assert_eq!(state, Complete);
    let refused = site.write(None, Some(page("", Some("media:a"), ""))).await.unwrap_err();
    assert!(
        matches!(&refused, ContentError::Incomplete(missing) if missing == &["body"]),
        "the text itself is still required"
    );

    site.set("media", json!({ "altTextRequired": true })).await;
    assert!(site.write(None, Some(without())).await.is_err());
}

#[tokio::test]
async fn a_file_is_in_use_while_any_language_shows_it() {
    let site = Site::new(page("본문", Some("media:a"), "본관")).await;
    site.translate("en", page("media:b", None, "Main building"), true).await.unwrap();
    let uses = async |reference: &str| -> Vec<String> {
        let found = media_uses(&site.db, reference).await.unwrap();
        found.into_iter().map(|entry| entry.title).collect()
    };
    assert_eq!(uses("media:a").await, ["소개"], "once, although both languages show it");
    assert_eq!(uses("media:b").await, ["소개"], "only the translation shows it");

    site.write(None, Some(page("본문", Some("media:c"), "정문"))).await.unwrap();
    assert_eq!(uses("media:c").await, ["소개"]);
    assert!(uses("media:a").await.is_empty(), "translations let go of it as well");
}

#[tokio::test]
async fn another_image_empties_its_descriptions_and_outdates_translations() {
    let site = Site::new(page("본문", Some("media:a"), "본관")).await;
    let refused = site.translate("en", page("Body", None, ""), true).await.unwrap_err();
    assert!(matches!(&refused, ContentError::Incomplete(missing) if missing == &["alt"]));

    // A translation cannot bring an image of its own.
    site.translate("en", page("Body", Some("media:x"), "Main building"), true)
        .await
        .unwrap();
    let saved = site.pages.translation(&site.id, "en").await.unwrap();
    assert_eq!(saved.fields, page("Body", Some("media:a"), "Main building"));

    site.write(None, Some(page("본문", Some("media:b"), "정문"))).await.unwrap();
    assert_eq!(site.states().await[1], Outdated);
    let outdated = site.pages.translation(&site.id, "en").await.unwrap();
    assert_eq!(outdated.fields, page("Body", Some("media:b"), ""));
    assert!(outdated.complete, "the translation stays public");
    assert!(outdated.text_changed_at.is_none() && outdated.media_changed_at.is_some());
    let public = site.pages.published("about", Some("en")).await.unwrap();
    assert!(public.translated && public.record.fields.alt.is_empty());

    assert!(site.translate("en", page("Body", None, ""), true).await.is_err());
    site.translate("en", page("Body", None, "Gate"), true).await.unwrap();
    assert_eq!(site.states().await[1], Complete);

    site.write(None, Some(page("본문", None, ""))).await.unwrap();
    assert_eq!(site.states().await[1], Complete, "an image that is gone needs no words");
}

#[tokio::test]
async fn the_default_language_must_be_complete_to_be_public() {
    let site = Site::new(page("본문", None, "")).await;
    for (title, fields, missing) in [
        (Some(""), None, "title"),
        (None, Some(page("", None, "")), "body"),
        (None, Some(page("본문", Some("media:a"), "")), "alt"),
    ] {
        let refused = site.write(title, fields).await.unwrap_err();
        assert!(matches!(&refused, ContentError::Incomplete(names) if names == &[missing]));
    }

    site.pages.unpublish(&site.events, "editor", &site.id).await.unwrap();
    site.write(Some(""), Some(page("", None, ""))).await.unwrap();
    assert_eq!(site.states().await[0], Missing);
    assert!(matches!(
        site.pages.publish(&site.events, "editor", &site.id).await,
        Err(ContentError::Incomplete(_))
    ));
}

/// Webhooks tell a site to read an entry again only when it shows the change.
#[tokio::test]
async fn a_saved_translation_tells_whether_the_site_shows_it() {
    let site = Site::new(page("본문", None, "")).await;
    let shows = async |locale: &str, complete: bool| {
        site.translate(locale, page("Body", None, ""), complete).await.unwrap();
        let filter = AuditFilter {
            names: vec!["content.translation_saved".to_string()],
            ..Default::default()
        };
        let (saved, _) = site.events.audited_events(0, 1, &filter).await.unwrap();
        saved[0].payload.get("published").map(|entry| entry["title"].clone())
    };
    let shown = Some(json!("소개"));
    assert_eq!(shows("en", false).await, None, "nobody sees unfinished work");
    assert_eq!(shows("en", true).await, shown);
    assert_eq!(shows("en", false).await, shown, "it is gone from the site");
    assert_eq!(shows("ja", true).await, None, "the language is not public");
    site.pages.unpublish(&site.events, "editor", &site.id).await.unwrap();
    assert_eq!(shows("en", true).await, None, "the entry is a draft");
}

#[tokio::test]
async fn an_entry_knows_who_changed_it_and_who_published_it_first() {
    let site = Site::new(page("본문", None, "")).await;
    site.translate("en", page("Body", None, ""), false).await.unwrap();
    let first = site.pages.get(&site.id).await.unwrap();
    assert_eq!(first.updated_by, "translator");
    site.pages.unpublish(&site.events, "editor", &site.id).await.unwrap();
    let again = site.pages.publish(&site.events, "editor", &site.id).await.unwrap();
    assert_eq!(again.first_published_by.as_deref(), Some("admin"));
    assert_eq!(again.first_published_at, first.first_published_at);

    site.pages.delete(&site.events, Trash::Kept, "admin", &site.id).await.unwrap();
    let left = site
        .db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT entry_id FROM content_translations",
        ))
        .await
        .unwrap();
    assert!(left.is_empty());
}
