//! Changing the languages of a site that has content already.

use rstest::rstest;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, FromQueryResult, Statement};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use yeollin_core::{
    change_languages, language_progress, migrate_core, restore_content, take_from_trash,
    ContentCollectionRegistration, ContentCollections, ContentError, ContentFields,
    ContentLanguages, ContentPatch, ContentRepository, EventBus, Images, LanguageState,
    NewContent, Trash, TranslationInput, CONTENT_LANGUAGES_CHANGED_EVENT,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Page {
    body: String,
    image: Option<String>,
}

impl ContentFields for Page {
    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }

    fn text(&self) -> Result<Value, serde_json::Error> {
        Ok(json!(self.body))
    }

    fn media(&self) -> Option<&str> {
        self.image.as_deref()
    }

    fn share_media(&mut self, source: &Self) {
        self.image.clone_from(&source.image);
    }
}

fn page(body: &str) -> Page {
    Page { body: body.to_string(), image: Some("media:a".to_string()) }
}

/// Korean first. English is public, and Japanese is not.
fn languages(default: &str, others: Value) -> ContentLanguages {
    serde_json::from_value(json!({ "defaultLocale": default, "languages": others })).unwrap()
}

fn korean() -> ContentLanguages {
    languages("ko", json!([{ "code": "en", "public": true }, { "code": "ja", "public": false }]))
}

struct Site {
    db: DatabaseConnection,
    pages: ContentRepository<Page>,
    events: EventBus,
    collections: ContentCollections,
}

impl Site {
    async fn new() -> Self {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let shape = ContentCollectionRegistration::new::<Page>("pages", "Pages", 0, json!({})).shape();
        let site = Self {
            pages: ContentRepository::new(db.clone(), "pages"),
            events: EventBus::new(db.clone(), std::iter::empty()).unwrap(),
            collections: ContentCollections::new([shape], Images::Served),
            db,
        };
        site.set(&korean()).await;
        site
    }

    async fn set(&self, languages: &ContentLanguages) {
        let others: Vec<_> = languages
            .others
            .iter()
            .map(|language| json!({ "code": language.code, "public": language.public }))
            .collect();
        let value = json!({
            "defaultLocale": languages.default,
            "languages": others,
            "missingTranslation": languages.missing_translation,
        });
        self.run("DELETE FROM settings", vec![]).await;
        self.run("INSERT INTO settings (plugin_name, value) VALUES ('site', ?)", vec![value.to_string()])
            .await;
    }

    async fn run(&self, sql: &str, values: Vec<String>) {
        let values: Vec<sea_orm::Value> = values.into_iter().map(Into::into).collect();
        self.db
            .execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite, sql, values))
            .await
            .unwrap();
    }

    /// A page in Korean, and in English if there is a text for it.
    async fn page(&self, slug: &str, english: Option<&str>, published: bool) -> String {
        let input = NewContent {
            title: format!("{slug} 제목"),
            slug: slug.to_string(),
            fields: page("본문"),
        };
        let id = self.pages.create(&self.events, "kim", input).await.unwrap().id;
        if let Some(body) = english {
            self.translate(&id, "en", body, true).await;
        }
        if published {
            self.pages.publish(&self.events, "kim", &id).await.unwrap();
        }
        id
    }

    async fn translate(&self, id: &str, locale: &str, body: &str, complete: bool) {
        let input = TranslationInput {
            title: format!("{locale} title"),
            fields: page(body),
            complete,
            source_revision: None,
            revision: None,
        };
        self.pages.save_translation(&self.events, "lee", id, locale, input).await.unwrap();
    }

    /// As the settings do it: the content first, then the languages.
    async fn change(&self, trash: Trash, after: &ContentLanguages) -> Result<(), ContentError> {
        let mut transaction = self.events.begin().await.unwrap();
        let before = ContentLanguages::load(transaction.connection()).await?;
        change_languages(&mut transaction, &self.collections, trash, &before, after).await?;
        transaction.commit().await.unwrap();
        self.set(after).await;
        Ok(())
    }

    /// Everything that the site keeps of its content.
    async fn stored(&self) -> Vec<Value> {
        let mut rows = vec![];
        for table in ["content_entries", "content_translations", "events"] {
            let sql = format!("SELECT * FROM {table} ORDER BY 1, 2");
            let sql = Statement::from_string(DbBackend::Sqlite, sql);
            rows.extend(Value::find_by_statement(sql).all(&self.db).await.unwrap());
        }
        rows
    }

    /// Slugs of the entries that were told to look different.
    async fn told(&self) -> Vec<String> {
        let sql = format!(
            "SELECT json_extract(payload, '$.content.slug') AS slug FROM events \
             WHERE name = '{CONTENT_LANGUAGES_CHANGED_EVENT}' ORDER BY slug"
        );
        let rows = self.db.query_all_raw(Statement::from_string(DbBackend::Sqlite, sql)).await.unwrap();
        rows.iter().map(|row| row.try_get("", "slug").unwrap()).collect()
    }

    async fn shows(&self, slug: &str, locale: Option<&str>) -> (String, String) {
        let shown = self.pages.published(slug, locale).await.unwrap();
        (shown.record.title, shown.record.fields.body)
    }
}

fn text(title: &str, body: &str) -> (String, String) {
    (title.to_string(), body.to_string())
}

#[tokio::test]
async fn another_default_language_changes_places_with_the_old_one() {
    let site = Site::new().await;
    let id = site.page("about", Some("Body"), true).await;
    site.translate(&id, "ja", "本文", false).await;
    let before = site.pages.get(&id).await.unwrap();
    let after = languages(
        "en",
        json!([{ "code": "ko", "public": true }, { "code": "ja", "public": false }]),
    );
    site.change(Trash::Kept, &after).await.unwrap();

    // Visitors get the same texts, whichever language they ask for.
    assert_eq!(site.shows("about", None).await, text("en title", "Body"));
    assert_eq!(site.shows("about", Some("en")).await, text("en title", "Body"));
    assert_eq!(site.shows("about", Some("ko")).await, text("about 제목", "본문"));

    let entry = site.pages.get(&id).await.unwrap();
    let states: Vec<_> =
        entry.languages.iter().map(|language| (language.locale.as_str(), language.state)).collect();
    assert_eq!(
        states,
        [("en", LanguageState::Complete), ("ko", LanguageState::Complete), ("ja", LanguageState::Draft)],
        "nobody has changed a text, so none is outdated"
    );
    assert_eq!(entry.status, before.status);
    assert_eq!((entry.updated_at, entry.updated_by), (before.updated_at, before.updated_by));
    assert_eq!(entry.fields.image, before.fields.image);

    // Whoever still has the Korean text open cannot save it over the English one.
    let base = serde_json::from_value(json!({ "content": before.content_edit.revision })).unwrap();
    let stale = ContentPatch {
        title: Some("소개".to_string()),
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: None,
        fields_to_save: Default::default(),
        base,
    };
    let refused = site.pages.update(&site.events, "kim", &id, stale).await.unwrap_err();
    assert!(matches!(refused, ContentError::Conflict(_)), "{refused}");

    // And back again.
    site.change(Trash::Kept, &korean()).await.unwrap();
    let entry = site.pages.get(&id).await.unwrap();
    assert_eq!((entry.title, entry.fields), (before.title, before.fields));
    assert_eq!(site.shows("about", Some("en")).await, text("en title", "Body"));
}

#[rstest]
#[case::missing(None, true)]
#[case::unfinished(Some(false), false)]
#[tokio::test]
async fn every_entry_has_to_be_finished_first(#[case] english: Option<bool>, #[case] published: bool) {
    let site = Site::new().await;
    site.page("ready", Some("Body"), true).await;
    let id = site.page("about", None, published).await;
    if let Some(complete) = english {
        site.translate(&id, "en", "Body", complete).await;
    }
    let before = site.stored().await;
    let after = languages("en", json!([{ "code": "ko", "public": true }]));
    let refused = site.change(Trash::Kept, &after).await.unwrap_err();
    assert!(matches!(refused, ContentError::DefaultLanguageIncomplete { entries: 1, in_trash: 0 }));
    assert_eq!(site.stored().await, before);
}

#[tokio::test]
async fn a_translation_that_is_older_than_its_source_is_not_finished() {
    let site = Site::new().await;
    let id = site.page("about", Some("Body"), true).await;
    let newer = serde_json::from_value::<Page>(json!({ "body": "새 본문", "image": "media:a" })).unwrap();
    let patch = ContentPatch {
        title: None,
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: Some(newer),
        fields_to_save: Default::default(),
        base: Default::default(),
    };
    site.pages.update(&site.events, "kim", &id, patch).await.unwrap();
    let after = languages("en", json!([{ "code": "ko", "public": true }]));
    assert!(matches!(
        site.change(Trash::Kept, &after).await,
        Err(ContentError::DefaultLanguageIncomplete { entries: 1, in_trash: 0 })
    ));

    // It still shows on the site, so it counts among the finished ones.
    let progress = language_progress(&site.db, &site.collections, Trash::Kept).await.unwrap();
    let english = progress.iter().find(|language| language.code == "en").unwrap();
    let [pages] = &english.collections[..] else { panic!("one collection") };
    assert_eq!((pages.name.as_str(), pages.complete, pages.incomplete), ("pages", 1, 1));
    assert_eq!(english.incomplete, 1);
}

#[tokio::test]
async fn entries_in_the_trash_count_as_long_as_they_can_come_back() {
    let site = Site::new().await;
    let id = site.page("gone", None, false).await;
    site.pages.delete(&site.events, Trash::Kept, "kim", &id).await.unwrap();
    let after = languages("en", json!([{ "code": "ko", "public": true }]));
    assert!(matches!(
        site.change(Trash::Kept, &after).await,
        Err(ContentError::DefaultLanguageIncomplete { entries: 0, in_trash: 1 })
    ));
    site.change(Trash::Skipped, &after).await.unwrap();
}

#[tokio::test]
async fn entries_from_the_trash_fit_the_languages_of_today() {
    let site = Site::new().await;
    let finished = site.page("finished", Some("Body"), true).await;
    let korean_only = site.page("korean", None, true).await;
    for id in [&finished, &korean_only] {
        site.pages.delete(&site.events, Trash::Kept, "kim", id).await.unwrap();
    }
    // Without the plugin that brings them back they do not stand in the way.
    let after = languages("en", json!([{ "code": "ko", "public": true }]));
    site.change(Trash::Skipped, &after).await.unwrap();

    for (id, title, states) in [
        (&finished, "en title", [LanguageState::Complete, LanguageState::Complete]),
        (&korean_only, "", [LanguageState::Missing, LanguageState::Complete]),
    ] {
        let mut transaction = site.events.begin().await.unwrap();
        let item = take_from_trash(transaction.connection(), id).await.unwrap().unwrap();
        restore_content(&mut transaction, &site.collections, "kim", &item, None).await.unwrap();
        transaction.commit().await.unwrap();
        let entry = site.pages.get(id).await.unwrap();
        assert_eq!(entry.title, title);
        assert_eq!(entry.languages.iter().map(|other| other.state).collect::<Vec<_>>(), states);
        assert_eq!(entry.fields.image.as_deref(), Some("media:a"), "every language shares it");
        let korean = site.pages.translation(id, "ko").await.unwrap();
        assert_eq!(korean.fields.body, "본문");
    }
}

/// With many entries it would be hard to put right by hand.
#[tokio::test]
async fn nothing_moves_if_one_entry_fails() {
    let site = Site::new().await;
    let mut ids = vec![];
    for number in 0..1_100 {
        ids.push(site.page(&format!("page-{number}"), Some("Body"), number % 2 == 0).await);
    }
    let before = site.stored().await;
    assert!(before.iter().any(|row| row["title"] == "page-1099 제목"));
    // The database gives up at the very last one.
    let last = ids.last().unwrap();
    site.run(
        &format!(
            "CREATE TRIGGER fail BEFORE INSERT ON content_translations \
             WHEN NEW.entry_id = '{last}' AND NEW.locale = 'ko' \
             BEGIN SELECT RAISE(ABORT, 'disk full'); END"
        ),
        vec![],
    )
    .await;
    let after = languages("en", json!([{ "code": "ko", "public": true }]));
    let failed = site.change(Trash::Kept, &after).await.unwrap_err();
    assert!(failed.to_string().contains("disk full"), "{failed}");
    assert!(site.stored().await == before, "entries, translations, and events stay as they were");
    assert_eq!(site.shows("page-0", None).await, text("page-0 제목", "본문"));

    site.run("DROP TRIGGER fail", vec![]).await;
    site.change(Trash::Kept, &after).await.unwrap();
    assert_eq!(site.shows("page-1098", None).await, text("en title", "Body"));
    assert_eq!(site.told().await.len(), ids.len());
}

#[rstest]
#[case::now_public(json!([{ "code": "en", "public": true }, { "code": "ja", "public": true }]), &["both"])]
#[case::now_private(json!([{ "code": "en", "public": false }, { "code": "ja", "public": false }]), &["both", "english"])]
#[case::removed(json!([{ "code": "ja", "public": false }]), &["both", "english"])]
#[case::another_order(json!([{ "code": "ja", "public": false }, { "code": "en", "public": true }]), &[])]
#[case::private_from_the_start(json!([{ "code": "en", "public": true }, { "code": "ja", "public": false }, { "code": "fr", "public": false }]), &[])]
#[tokio::test]
async fn only_entries_that_look_different_are_told(#[case] others: Value, #[case] expected: &[&str]) {
    let site = Site::new().await;
    let both = site.page("both", Some("Body"), true).await;
    site.translate(&both, "ja", "本文", true).await;
    site.page("english", Some("Body"), true).await;
    site.page("korean", None, true).await;
    let draft = site.page("draft", Some("Body"), false).await;
    site.translate(&draft, "ja", "本文", true).await;

    site.change(Trash::Kept, &languages("ko", others)).await.unwrap();
    assert_eq!(site.told().await, expected);
}

#[tokio::test]
async fn an_entry_can_come_without_a_text_instead_of_the_default_language() {
    let site = Site::new().await;
    site.page("english", Some("Body"), true).await;
    site.page("korean", None, true).await;
    let empty: ContentLanguages = serde_json::from_value(json!({
        "defaultLocale": "ko",
        "languages": [{ "code": "en", "public": true }, { "code": "ja", "public": false }],
        "missingTranslation": "empty",
    }))
    .unwrap();
    assert_eq!(site.shows("korean", Some("en")).await, text("korean 제목", "본문"));
    site.change(Trash::Kept, &empty).await.unwrap();
    // Japanese is not public, but someone may ask for it.
    assert_eq!(site.told().await, ["english", "korean"]);

    assert_eq!(site.shows("korean", Some("en")).await, text("", ""));
    assert_eq!(site.shows("korean", None).await, text("korean 제목", "본문"));
    assert_eq!(site.shows("english", Some("en")).await, text("en title", "Body"));
    let shown = site.pages.published("korean", Some("en")).await.unwrap();
    assert_eq!((shown.translated, shown.locale.as_str()), (false, "en"));
}

#[tokio::test]
async fn progress_tells_what_the_screen_warns_about() {
    let site = Site::new().await;
    let id = site.page("both", Some("Body"), true).await;
    site.translate(&id, "ja", "本文", false).await;
    site.page("english", Some("Body"), false).await;
    let gone = site.page("gone", None, false).await;
    site.pages.delete(&site.events, Trash::Kept, "kim", &gone).await.unwrap();
    site.set(&languages("ko", json!([{ "code": "en", "public": true }]))).await;

    let progress = language_progress(&site.db, &site.collections, Trash::Kept).await.unwrap();
    let told: Vec<_> = progress
        .iter()
        .map(|language| {
            let [pages] = &language.collections[..] else { panic!("one collection") };
            assert_eq!(pages.total, 2);
            (
                language.code.as_str(),
                pages.complete,
                language.written,
                language.published,
                language.incomplete,
                language.incomplete_in_trash,
            )
        })
        .collect();
    // Japanese is not a language of the site any more, and its text is still there.
    assert_eq!(told, [("ko", 2, 2, 1, 0, 0), ("en", 2, 2, 1, 0, 1), ("ja", 0, 1, 0, 2, 1)]);
}
