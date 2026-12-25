//! Search API, mounted at `/api/search`.

use axum::{extract::Query, Extension, Json};
use sea_orm::{prelude::DateTimeWithTimeZone, ConnectionTrait, DatabaseConnection, Value};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        content_index::{places, statement, update, words_of, TEXTS},
        content_texts, ContentCollections, ContentError, ContentLanguages,
    },
    Authorize, ContentStatus, CurrentUser, PluginError, PluginResult,
};

use crate::excerpt::excerpt;

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 50;

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    /// Words of 2 to 200 letters in all. Each one may be a part of a longer word.
    pub q: String,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub status: Option<ContentStatus>,
    /// Code of a language of the site, to look in that one only.
    pub language: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub id: String,
    pub collection: String,
    /// Empty for a draft without a title.
    pub title: String,
    /// Plain text around what was found, or the beginning if only the title has it.
    pub excerpt: String,
    /// Languages that have every word, in the order of the site. The title and the
    /// excerpt are in the first one.
    pub languages: Vec<String>,
    pub status: ContentStatus,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

/// Find entries with every word in their title or text, in any language of the site.
///
/// Those with the words in the title come first, and the ones changed last among them.
/// What only administrators can open is left out for everyone else.
#[vespera::route(get, tags = ["search"])]
pub async fn search(
    Extension(db): Extension<DatabaseConnection>,
    Extension(collections): Extension<ContentCollections>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<SearchResponse>, PluginError> {
    current.require_staff()?;
    let is_admin = current.require_role("admin").is_ok();
    Ok(Json(find(&db, &collections, is_admin, query).await?))
}

/// An entry with the words, before its text is read.
struct Found {
    id: String,
    collection: String,
    status: String,
    updated_at: DateTimeWithTimeZone,
    /// Place of the language in the site, and whether the title has every word.
    languages: Vec<(usize, bool)>,
}

async fn find(
    db: &DatabaseConnection,
    collections: &ContentCollections,
    is_admin: bool,
    query: SearchQuery,
) -> PluginResult<SearchResponse> {
    let words = words_of(&query.q)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let site = ContentLanguages::load(db).await?;
    let mut languages = site.codes();
    if let Some(wanted) = query.language.filter(|code| !code.is_empty()) {
        languages.retain(|code| *code == wanted);
        if languages.is_empty() {
            return Err(ContentError::UnknownLanguage(wanted).into());
        }
    }

    update(db, collections, &site.default).await?;
    let names: Vec<_> = collections
        .iter()
        .filter(|shape| shape.searched && (is_admin || !shape.admin_only))
        .map(|shape| shape.name)
        .collect();
    let found = matches(db, &names, &site.default, &languages, &words, query.status).await?;
    let total = found.len() as u64;
    let skipped = usize::try_from((page - 1).saturating_mul(page_size)).unwrap_or(usize::MAX);
    let shown: Vec<_> = found.into_iter().skip(skipped).take(page_size as usize).collect();

    let ids: Vec<_> = shown.iter().map(|found| found.id.clone()).collect();
    let texts = content_texts(db, collections, &ids).await?;
    let results = shown
        .into_iter()
        .filter_map(|found| {
            let codes: Vec<_> =
                found.languages.iter().map(|(place, _)| languages[*place].clone()).collect();
            // Nothing if someone has just deleted it.
            let text = texts
                .iter()
                .find(|text| text.entry_id == found.id && text.locale == codes[0])?;
            Some(found.status.parse().map(|status| SearchResult {
                id: found.id,
                collection: found.collection,
                title: text.title.clone(),
                excerpt: excerpt(&text.words, &words),
                languages: codes,
                status,
                updated_at: found.updated_at.to_rfc3339(),
            }))
        })
        .collect::<Result<_, ContentError>>()?;
    Ok(SearchResponse { results, total, page, page_size })
}

async fn matches(
    db: &DatabaseConnection,
    collections: &[&str],
    default: &str,
    languages: &[String],
    words: &[String],
    status: Option<ContentStatus>,
) -> PluginResult<Vec<Found>> {
    let all_in = |column: &str| vec![format!("instr({column}, ?) > 0"); words.len()].join(" AND ");
    // The words narrow it down first. Left to itself, SQLite compares every version with
    // every other one.
    let mut sql = format!(
        "WITH found AS MATERIALIZED (
             SELECT entry_id, locale, version, ({}) AS in_title
             FROM search_documents
             WHERE {} AND locale IN ({})
         )
         SELECT entry.id, entry.collection, entry.status, entry.updated_at, found.locale,
             found.in_title
         FROM found
         JOIN {TEXTS} text ON text.entry_id = found.entry_id
             AND text.locale = found.locale AND text.version = found.version
         JOIN content_entries entry ON entry.id = found.entry_id
         WHERE entry.collection IN ({})",
        all_in("title"),
        all_in("words"),
        places(languages.len()),
        places(collections.len()),
    );
    let mut values: Vec<Value> = words
        .iter()
        .chain(words)
        .chain(languages)
        .map(String::as_str)
        .chain([default])
        .chain(collections.iter().copied())
        .map(Value::from)
        .collect();
    if let Some(status) = status {
        sql.push_str(" AND entry.status = ?");
        values.push(status.as_str().into());
    }
    sql.push_str(" ORDER BY entry.updated_at DESC, entry.id");

    let mut found: Vec<Found> = vec![];
    for row in db.query_all_raw(statement(sql, values)).await? {
        let id: String = row.try_get("", "id")?;
        let locale: String = row.try_get("", "locale")?;
        let place = languages.iter().position(|code| *code == locale).unwrap_or_default();
        let language = (place, row.try_get("", "in_title")?);
        match found.last_mut().filter(|last| last.id == id) {
            Some(entry) => entry.languages.push(language),
            None => found.push(Found {
                id,
                collection: row.try_get("", "collection")?,
                status: row.try_get("", "status")?,
                updated_at: row.try_get("", "updated_at")?,
                languages: vec![language],
            }),
        }
    }
    for entry in &mut found {
        entry.languages.sort_unstable();
    }
    // What people see is the first language. The sort keeps the order by time.
    found.sort_by_key(|entry| !entry.languages[0].1);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::Database;
    use serde_json::{json, Value as Json};
    use yeollin_plugin::{
        yeollin_core::{
            change_languages, content_index::create, migrate_core, restore_content,
            take_from_trash, Images, RichText, TranslationInput,
        },
        ContentCollectionRegistration, ContentFields, ContentRepository, EventBus, NewContent,
        Trash,
    };

    use super::*;

    #[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
    struct Page {
        excerpt: String,
        body: RichText,
        image: Option<String>,
    }

    impl ContentFields for Page {
        fn text(&self) -> Result<Json, serde_json::Error> {
            Ok(json!([self.excerpt, self.body]))
        }
    }

    struct Site {
        db: DatabaseConnection,
        events: EventBus,
        pages: ContentRepository<Page>,
        collections: ContentCollections,
    }

    impl Site {
        /// Korean first, then English and Japanese.
        async fn new() -> Self {
            let db = Database::connect("sqlite::memory:").await.unwrap();
            migrate_core(&db).await.unwrap();
            create(db.clone()).await.unwrap();
            let shape = ContentCollectionRegistration::new::<Page>("pages", "Pages", 0, json!({})).shape();
            let site = Self {
                events: EventBus::new(db.clone(), []).unwrap(),
                pages: ContentRepository::new(db.clone(), "pages"),
                collections: ContentCollections::new([shape], Images::Served),
                db,
            };
            site.languages("ko", &["en", "ja"]).await;
            site
        }

        async fn languages(&self, default: &str, others: &[&str]) {
            let others: Vec<_> =
                others.iter().map(|code| json!({ "code": code, "public": true })).collect();
            let after = json!({ "defaultLocale": default, "languages": others });
            let mut transaction = self.events.begin().await.unwrap();
            let before = ContentLanguages::load(transaction.connection()).await.unwrap();
            let next = serde_json::from_value(after.clone()).unwrap();
            change_languages(&mut transaction, &self.collections, Trash::Kept, &before, &next)
                .await
                .unwrap();
            transaction
                .connection()
                .execute_raw(statement(
                    "INSERT OR REPLACE INTO settings (plugin_name, value) VALUES ('site', ?)".to_string(),
                    vec![after.to_string().into()],
                ))
                .await
                .unwrap();
            transaction.commit().await.unwrap();
        }

        async fn page(&self, slug: &str, title: &str, body: &str) -> String {
            let fields = page(body);
            let input = NewContent { title: title.to_string(), slug: slug.to_string(), fields };
            self.pages.create(&self.events, "kim", input).await.unwrap().id
        }

        async fn translate(&self, id: &str, locale: &str, title: &str, body: &str) {
            let input = TranslationInput {
                title: title.to_string(),
                fields: page(body),
                complete: true,
                source_revision: None,
                revision: None,
            };
            self.pages.save_translation(&self.events, "lee", id, locale, input).await.unwrap();
        }

        async fn find(&self, query: SearchQuery) -> PluginResult<SearchResponse> {
            find(&self.db, &self.collections, true, query).await
        }

        /// Titles with the languages that they were found in, such as `안내 ko,en`.
        async fn titles(&self, q: &str, language: Option<&str>) -> Vec<String> {
            let query = SearchQuery {
                q: q.to_string(),
                language: language.map(str::to_string),
                ..Default::default()
            };
            let found = self.find(query).await.unwrap();
            assert_eq!(found.total, found.results.len() as u64);
            found
                .results
                .iter()
                .map(|result| format!("{} {}", result.title, result.languages.join(",")))
                .collect()
        }
    }

    fn page(body: &str) -> Page {
        Page {
            excerpt: String::new(),
            body: RichText::from_html(body),
            image: Some("media:0123".to_string()),
        }
    }

    #[rstest]
    #[case::part_of_a_word("축제", None, &["시민 문화축제 ko", "오시는 길 ko"])]
    #[case::title_before_text("문화축제", None, &["시민 문화축제 ko"])]
    #[case::every_word_somewhere("앞마당  문화", None, &["시민 문화축제 ko"])]
    #[case::words_of_two_pages("앞마당 주차", None, &[])]
    #[case::capitals("FESTIVAL", None, &["Civic Festival en", "Directions en"])]
    #[case::found_in_two_languages("2026", None, &["시민 문화축제 ko,en"])]
    #[case::one_language("2026", Some("en"), &["Civic Festival en"])]
    #[case::default_language("2026", Some("ko"), &["시민 문화축제 ko"])]
    #[case::not_in_that_language("축제", Some("en"), &[])]
    #[case::across_formatting("한글날", None, &["시민 문화축제 ko"])]
    #[case::tags("strong", None, &[])]
    #[case::files("media", None, &[])]
    #[case::wildcards("%%", None, &[])]
    #[tokio::test]
    async fn words_are_found_in_every_language(
        #[case] q: &str,
        #[case] language: Option<&str>,
        #[case] titles: &[&str],
    ) {
        let site = Site::new().await;
        let festival =
            site.page("festival", "시민 문화축제", "<p>2026 한<strong>글</strong>날, 앞마당</p>").await;
        site.translate(&festival, "en", "Civic Festival", "<p>2026, in the yard</p>").await;
        // Changed later, so it would come first if the title did not count.
        let way = site.page("way", "오시는 길", "<p>축제 기간에는 주차할 수 없습니다</p>").await;
        site.translate(&way, "en", "Directions", "<p>No parking during the festival</p>").await;
        assert_eq!(site.titles(q, language).await, titles);
    }

    #[rstest]
    #[case::one_letter("축")]
    #[case::one_letter_between_spaces(" 축 ")]
    #[case::nothing("")]
    #[case::too_long(&"가".repeat(201))]
    #[tokio::test]
    async fn too_little_or_too_much_is_refused(#[case] q: &str) {
        let site = Site::new().await;
        let query = SearchQuery { q: q.to_string(), ..Default::default() };
        assert!(site.find(query).await.is_err());
    }

    #[tokio::test]
    async fn a_search_sees_every_change_at_once() {
        let site = Site::new().await;
        let id = site.page("a", "가을 행사", "<p>본문</p>").await;
        site.translate(&id, "en", "Autumn event", "<p>text</p>").await;
        site.translate(&id, "ja", "秋の行事", "<p>text</p>").await;
        assert_eq!(site.titles("행사", None).await, ["가을 행사 ko"]);

        // Another edit of a translation.
        site.translate(&id, "en", "Winter event", "<p>text</p>").await;
        assert_eq!(site.titles("autumn", None).await, Vec::<String>::new());
        assert_eq!(site.titles("winter", None).await, ["Winter event en"]);

        // A language that is removed keeps its texts, but nobody sees them.
        site.languages("ko", &["en"]).await;
        assert_eq!(site.titles("行事", None).await, Vec::<String>::new());
        let query = SearchQuery {
            q: "行事".to_string(),
            language: Some("ja".to_string()),
            ..Default::default()
        };
        assert!(site.find(query).await.is_err());
        site.languages("ko", &["en", "ja"]).await;
        assert_eq!(site.titles("行事", None).await, ["秋の行事 ja"]);

        // Another default language moves the texts.
        site.languages("en", &["ko", "ja"]).await;
        assert_eq!(site.titles("text", None).await, ["Winter event en,ja"]);
        assert_eq!(site.titles("행사", None).await, ["가을 행사 ko"]);

        // The trash, and back from it under another default language.
        site.pages.delete(&site.events, Trash::Kept, "kim", &id).await.unwrap();
        assert_eq!(site.titles("행사", None).await, Vec::<String>::new());
        site.languages("ko", &["en", "ja"]).await;
        let mut transaction = site.events.begin().await.unwrap();
        let item = take_from_trash(transaction.connection(), &id).await.unwrap().unwrap();
        restore_content(&mut transaction, &site.collections, "kim", &item, None).await.unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(site.titles("행사", None).await, ["가을 행사 ko"]);
        assert_eq!(site.titles("text", None).await, ["Winter event en,ja"]);
    }

    #[tokio::test]
    async fn conditions_and_pages_count_the_same_entries() {
        let site = Site::new().await;
        for number in 0..5 {
            let id = site.page(&format!("p{number}"), &format!("안내 {number}"), "<p>글</p>").await;
            if number % 2 == 0 {
                site.pages.publish(&site.events, "kim", &id).await.unwrap();
            }
        }
        let query = |page, status| SearchQuery {
            q: "안내".to_string(),
            page: Some(page),
            page_size: Some(2),
            status,
            language: None,
        };
        let mut seen = vec![];
        for page in 1..=3 {
            let found = site.find(query(page, None)).await.unwrap();
            assert_eq!(found.total, 5);
            seen.extend(found.results.into_iter().map(|result| result.title));
        }
        assert_eq!(seen, ["안내 4", "안내 3", "안내 2", "안내 1", "안내 0"]);
        let published = site.find(query(1, Some(ContentStatus::Published))).await.unwrap();
        assert_eq!(published.total, 3);
        assert!(published.results.iter().all(|result| result.status == ContentStatus::Published));
    }

    #[tokio::test]
    async fn content_of_a_plugin_that_was_left_out_is_not_found() {
        let site = Site::new().await;
        site.page("a", "남은 글", "<p>글</p>").await;
        let query = SearchQuery { q: "남은".to_string(), ..Default::default() };
        let found = find(&site.db, &ContentCollections::default(), true, query).await.unwrap();
        assert_eq!(found.total, 0);
        assert_eq!(site.titles("남은", None).await, ["남은 글 ko"]);
    }

    #[rstest]
    #[case::administrators(true, 1)]
    #[case::everyone_else(false, 0)]
    #[tokio::test]
    async fn only_administrators_find_what_only_they_can_open(
        #[case] is_admin: bool,
        #[case] total: u64,
    ) {
        let site = Site::new().await;
        site.page("a", "이용약관 v1", "<p>글</p>").await;
        let mut shape =
            ContentCollectionRegistration::new::<Page>("pages", "Pages", 0, json!({})).shape();
        shape.admin_only = true;
        let collections = ContentCollections::new([shape], Images::Served);
        let query = SearchQuery { q: "약관".to_string(), ..Default::default() };
        let found = find(&site.db, &collections, is_admin, query).await.unwrap();
        assert_eq!((found.total, found.results.len() as u64), (total, total));
    }

    #[tokio::test]
    async fn an_upgrade_replaces_the_index_of_older_versions() {
        let site = Site::new().await;
        for statement in [
            "DROP TABLE search_documents",
            "CREATE TABLE search_documents (id INTEGER PRIMARY KEY, title TEXT, body TEXT)",
            "CREATE VIRTUAL TABLE search_documents_fts USING fts5(title, body, content = 'search_documents', content_rowid = 'id')",
            "CREATE TRIGGER search_documents_after_insert AFTER INSERT ON search_documents BEGIN INSERT INTO search_documents_fts(rowid, title, body) VALUES (new.id, new.title, new.body); END",
            "INSERT INTO search_documents (title, body) VALUES ('old', 'old')",
        ] {
            site.db.execute_unprepared(statement).await.unwrap();
        }
        create(site.db.clone()).await.unwrap();
        site.page("a", "새 글", "<p>글</p>").await;
        assert_eq!(site.titles("새 글", None).await, ["새 글 ko"]);
    }
}
