//! Two people who edit the same content at the same time.

use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde::{Deserialize, Serialize};
use yeollin_core::{
    migrate_core, ContentBase, ContentConflict, ContentError, ContentFields, ContentPart,
    ContentPatch, ContentRecord, ContentRepository, EventBus, FieldsToSave, NewContent,
    TranslationInput, Trash,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Page {
    body: String,
    image: Option<String>,
}

impl ContentFields for Page {
    fn media(&self) -> Option<&str> {
        self.image.as_deref()
    }

    fn share_media(&mut self, source: &Self) {
        self.image.clone_from(&source.image);
    }
}

fn page(body: &str, image: Option<&str>) -> Page {
    Page {
        body: body.to_string(),
        image: image.map(String::from),
    }
}

fn nothing() -> ContentPatch<Page> {
    ContentPatch {
        title: None,
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: None,
        fields_to_save: FieldsToSave::All,
        base: ContentBase::default(),
    }
}

fn seen(record: &ContentRecord<Page>) -> ContentBase {
    ContentBase {
        content: Some(record.content_edit.revision),
        slug: Some(record.slug_edit.revision),
        media: Some(record.media_edit.revision),
    }
}

struct Site {
    pages: ContentRepository<Page>,
    events: EventBus,
    /// The page as both people opened it.
    opened: ContentRecord<Page>,
}

impl Site {
    async fn new() -> Self {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let languages = r#"{"defaultLocale":"ko","languages":[{"code":"en","public":true}],"name":""}"#;
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT OR REPLACE INTO settings (plugin_name, value) VALUES ('site', ?)",
            [serde_json::from_str::<serde_json::Value>(languages).unwrap().into()],
        ))
        .await
        .unwrap();
        let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
        let pages = ContentRepository::new(db, "pages");
        let input = NewContent {
            title: "소개".to_string(),
            slug: "about".to_string(),
            fields: page("처음", Some("a")),
        };
        let opened = pages.create(&events, "admin", input).await.unwrap();
        Self {
            pages,
            events,
            opened,
        }
    }

    async fn save(
        &self,
        actor: &str,
        patch: ContentPatch<Page>,
    ) -> Result<ContentRecord<Page>, ContentError> {
        self.pages
            .update(&self.events, actor, &self.opened.id, patch)
            .await
    }

    async fn translate(&self, actor: &str, title: &str, revision: i32) -> Result<i32, ContentError> {
        let input = TranslationInput {
            title: title.to_string(),
            fields: page("", None),
            complete: false,
            source_revision: None,
            revision: Some(revision),
        };
        self.pages
            .save_translation(&self.events, actor, &self.opened.id, "en", input)
            .await
            .map(|saved| saved.revision)
    }
}

fn conflicts<T: std::fmt::Debug>(result: Result<T, ContentError>) -> Vec<ContentConflict> {
    match result {
        Err(ContentError::Conflict(conflicts)) => conflicts,
        other => panic!("expected a conflict, got {other:?}"),
    }
}

#[tokio::test]
async fn an_unseen_edit_is_not_overwritten() {
    let site = Site::new().await;
    let write = |body: &str, base| ContentPatch {
        fields: Some(page(body, Some("a"))),
        base,
        ..nothing()
    };
    let base = seen(&site.opened);
    site.save("lee", write("이도윤", base)).await.unwrap();

    let found = conflicts(site.save("kim", write("김하늘", base)).await);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].part, ContentPart::Content);
    assert_eq!(found[0].edit.edited_by.as_deref(), Some("lee"));
    assert!(found[0].edit.edited_at.is_some());
    let kept = site.pages.get(&site.opened.id).await.unwrap();
    assert_eq!(kept.fields.body, "이도윤");

    // Saving anyway names the edit that was shown, so a third one is caught.
    let shown = ContentBase {
        content: Some(found[0].edit.revision),
        ..base
    };
    site.save("park", write("박서준", shown)).await.unwrap();
    let again = conflicts(site.save("kim", write("김하늘", shown)).await);
    assert_eq!(again[0].edit.edited_by.as_deref(), Some("park"));
    let shown = ContentBase {
        content: Some(again[0].edit.revision),
        ..base
    };
    let saved = site.save("kim", write("김하늘", shown)).await.unwrap();
    assert_eq!(saved.fields.body, "김하늘");
}

#[tokio::test]
async fn different_values_do_not_get_in_each_others_way() {
    let site = Site::new().await;
    let base = seen(&site.opened);
    let slug = |slug: &str| ContentPatch {
        slug: Some(slug.to_string()),
        base,
        ..nothing()
    };
    let write = |fields, fields_to_save| ContentPatch {
        fields: Some(fields),
        fields_to_save,
        base,
        ..nothing()
    };
    site.save("lee", slug("company")).await.unwrap();
    let image = write(page("보낸 옛 본문", Some("b")), FieldsToSave::Media);
    let saved = site.save("park", image).await.unwrap();
    assert_eq!(saved.fields, page("처음", Some("b")));
    let text = write(page("새 본문", Some("a")), FieldsToSave::Content);
    let saved = site.save("kim", text).await.unwrap();
    assert_eq!(saved.fields, page("새 본문", Some("b")));
    assert_eq!(saved.slug, "company");

    let found = conflicts(site.save("kim", slug("us")).await);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].part, ContentPart::Slug);
    assert_eq!(found[0].edit.edited_by.as_deref(), Some("lee"));
    let image = write(page("", Some("c")), FieldsToSave::Media);
    let found = conflicts(site.save("kim", image).await);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].part, ContentPart::Media);
    assert_eq!(found[0].edit.edited_by.as_deref(), Some("park"));
}

#[tokio::test]
async fn languages_are_compared_on_their_own() {
    let site = Site::new().await;
    let english = site.translate("lee", "About", 0).await.unwrap();
    let korean = ContentPatch {
        title: Some("회사 소개".to_string()),
        base: seen(&site.opened),
        ..nothing()
    };
    site.save("kim", korean).await.unwrap();

    let found = conflicts(site.translate("kim", "About us", 0).await);
    assert_eq!(found[0].edit.edited_by.as_deref(), Some("lee"));
    assert_eq!(found[0].edit.revision, english);
    site.translate("kim", "About us", english).await.unwrap();
}

#[tokio::test]
async fn saving_what_is_already_there_is_no_conflict() {
    let site = Site::new().await;
    let rename = || ContentPatch {
        title: Some("회사 소개".to_string()),
        base: seen(&site.opened),
        ..nothing()
    };
    let first = site.save("lee", rename()).await.unwrap();
    let second = site.save("kim", rename()).await.unwrap();
    assert_eq!(first.content_edit, second.content_edit);
}

#[tokio::test]
async fn a_deleted_entry_says_who_deleted_it() {
    let site = Site::new().await;
    let id = &site.opened.id;
    site.pages.delete(&site.events, Trash::Kept, "lee", id).await.unwrap();
    let rename = ContentPatch {
        title: Some("회사 소개".to_string()),
        ..nothing()
    };
    for error in [
        site.save("kim", rename).await.unwrap_err(),
        site.translate("kim", "About", 0).await.unwrap_err(),
        site.pages.get(id).await.unwrap_err(),
    ] {
        let ContentError::Deleted { by, at, restorable } = error else {
            panic!("expected a deletion, got {error:?}");
        };
        assert_eq!((by.as_str(), restorable), ("lee", true));
        assert!(!at.is_empty());
    }
    let unknown = site.pages.get("missing").await.unwrap_err();
    assert!(matches!(unknown, ContentError::NotFound));
}
