//! Compile-time typed content collections and their shared persistence layer.

use std::{collections::HashMap, marker::PhantomData, str::FromStr};

use chrono::{DateTime, Utc};
use sea_orm::{
    prelude::DateTimeWithTimeZone,
    sea_query::{Expr, Func, LikeExpr, SimpleExpr},
    Condition, ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection,
    DatabaseTransaction, EntityTrait, IntoActiveModel, Order, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{Map, Value};
use vespera::Schema;

use crate::{
    rich_text::{is_media_reference, RichText},
    content_copies::copied_collection,
    content_trash::{discard_entry, count_content_in_trash},
    models::{
        content_deletions, content_entries, content_old_slugs, content_translations, settings,
        trash,
    },
    ContentCollectionInfo, ContentLanguage, ContentLanguages, ContentShape, Event, EventBus,
    LanguageState, LanguageStatus, MissingTranslation, Trash,
};

pub const DEFAULT_CONTENT_PAGE_SIZE: u64 = 20;
pub const MAX_CONTENT_PAGE_SIZE: u64 = 100;
pub const CONTENT_CREATED_EVENT: &str = "content.created";
pub const CONTENT_UPDATED_EVENT: &str = "content.updated";
pub const CONTENT_PUBLISHED_EVENT: &str = "content.published";
pub const CONTENT_UNPUBLISHED_EVENT: &str = "content.unpublished";
pub const CONTENT_DELETED_EVENT: &str = "content.deleted";
pub const CONTENT_RESTORED_EVENT: &str = "content.restored";
pub const CONTENT_OLD_SLUGS_CHANGED_EVENT: &str = "content.old_slugs_changed";
pub const CONTENT_TRANSLATION_SAVED_EVENT: &str = "content.translation_saved";
pub const CONTENT_LANGUAGES_CHANGED_EVENT: &str = "content.languages_changed";
pub const CONTENT_SEEN_CHANGED_EVENT: &str = "content.seen_changed";

/// Fields supplied by a collection author.
///
/// Implementations are concrete Rust types, so request decoding, validation,
/// and OpenAPI remain compile-time checked even though the shared table stores
/// the fields as JSON.
pub trait ContentFields: Serialize + DeserializeOwned + Clone + Send + Sync + 'static {
    /// Whether the title is for visitors, so that every language needs one of its own.
    /// Otherwise it only tells administrators what it is, such as the name of a banner.
    /// Every language has the same then, and changing it outdates no translation.
    fn has_title() -> bool {
        true
    }

    /// Refuse values that may never be stored. Runs on every write, so leave
    /// texts that a draft may lack to [`Self::missing_text`].
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }

    /// JSON names of required texts that are still empty. An entry with any
    /// cannot be published, and a translation cannot be complete.
    fn missing_text(&self) -> Vec<&'static str> {
        vec![]
    }

    /// Like [`Self::missing_text`], for descriptions of [`Self::media`]. Sites
    /// can make them optional.
    fn missing_media_text(&self) -> Vec<&'static str> {
        vec![]
    }

    /// What translators work from. Translations are outdated once it changes.
    fn text(&self) -> Result<Value, serde_json::Error> {
        serde_json::to_value(self)
    }

    /// Image that every language shows. Replacing it outdates translations.
    fn media(&self) -> Option<&str> {
        None
    }

    /// Take the values that every language shares from the default language.
    fn share_media(&mut self, _source: &Self) {}

    /// Drop the description of an image that is no longer there.
    fn clear_media_text(&mut self) {}

    /// The same without its images, for applications that cannot serve them.
    fn without_images(mut self) -> Result<Self, serde_json::Error> {
        self.clear_media_text();
        let mut fields = serde_json::to_value(self)?;
        drop_images(&mut fields);
        serde_json::from_value(fields)
    }
}

/// Whether a plugin of the application serves the images that content refers to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Images {
    #[default]
    Served,
    /// What refers to images keeps doing so, but the public does not get to see it.
    Missing,
}

/// The only two publication states exposed by the reusable workflow.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "lowercase")]
pub enum ContentStatus {
    #[default]
    Draft,
    Published,
}

impl ContentStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
        }
    }
}

impl FromStr for ContentStatus {
    type Err = ContentError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "draft" => Ok(Self::Draft),
            "published" => Ok(Self::Published),
            other => Err(ContentError::InvalidStoredStatus(other.to_string())),
        }
    }
}

/// The last edit of one part of an entry. Send `revision` back when saving, so
/// nobody overwrites an edit that they have not seen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ContentEdit {
    pub revision: i32,
    /// Absent until someone changes the part after its creation.
    pub edited_at: Option<String>,
    pub edited_by: Option<String>,
}

/// Parts of an entry that are compared on their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "lowercase")]
pub enum ContentPart {
    /// Title and fields of one language.
    Content,
    /// Slug and old slugs, which every language shares.
    Slug,
    /// The image, which every language shares.
    Media,
}

/// An edit that the caller had not seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ContentConflict {
    pub part: ContentPart,
    pub edit: ContentEdit,
}

/// Revisions that the caller had on screen. A part left out is not checked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ContentBase {
    pub content: Option<i32>,
    pub slug: Option<i32>,
    pub media: Option<i32>,
}

/// Which of the sent fields to store. The rest stays as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "lowercase")]
pub enum FieldsToSave {
    #[default]
    All,
    /// Everything but the image.
    Content,
    /// Only the image.
    Media,
}

/// A slug that an entry had before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct OldSlug {
    pub slug: String,
    /// When the entry got another one.
    pub used_until: String,
}

/// One typed entry returned by a collection repository.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentRecord<T> {
    pub id: String,
    pub collection: String,
    pub title: String,
    pub slug: String,
    /// Slugs that still lead here, oldest first.
    pub old_slugs: Vec<OldSlug>,
    pub status: ContentStatus,
    pub author: String,
    pub fields: T,
    pub created_at: String,
    pub updated_at: String,
    pub updated_by: String,
    pub published_at: Option<String>,
    /// Stays when the entry goes back to draft.
    pub first_published_at: Option<String>,
    pub first_published_by: Option<String>,
    /// The default language first, then the others in the order of the site.
    pub languages: Vec<LanguageStatus>,
    /// Last edit of the title and the fields in the default language.
    pub content_edit: ContentEdit,
    /// Last edit of the slug or the old slugs.
    pub slug_edit: ContentEdit,
    /// Last edit of the image.
    pub media_edit: ContentEdit,
    /// State of the texts and the image that translations are made from.
    pub source_revision: i32,
}

/// An entry in one of the other languages.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentTranslation<T> {
    pub locale: String,
    pub state: LanguageState,
    pub title: String,
    pub fields: T,
    /// Declared complete by a person. Only then is it public.
    pub complete: bool,
    /// State of the default language now. Send it back when saving.
    pub source_revision: i32,
    /// Set while the texts of the default language are newer.
    pub text_changed_at: Option<String>,
    /// Set while the image is newer.
    pub media_changed_at: Option<String>,
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
    /// Zero until someone writes the translation. Send it back when saving.
    pub revision: i32,
}

/// Input shared by generated translation handlers.
pub struct TranslationInput<T> {
    pub title: String,
    pub fields: T,
    pub complete: bool,
    /// State of the default language that the translator had on screen.
    pub source_revision: Option<i32>,
    /// Revision of the translation that was on screen. Not checked if absent.
    pub revision: Option<i32>,
}

/// What the public API serves for a slug.
#[derive(Clone, Debug)]
pub struct PublishedContent<T> {
    pub record: ContentRecord<T>,
    pub locale: String,
    /// False when the default language stands in for the one asked for.
    pub translated: bool,
}

/// Column that a list is ordered by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum ContentSort {
    Title,
    #[default]
    UpdatedAt,
    /// When it was published. Those that never were are in between by their creation.
    PublishedAt,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "lowercase")]
pub enum SortOrder {
    Asc,
    #[default]
    Desc,
}

/// Which entries to list. Conditions apply together, to the whole collection.
#[derive(Clone, Debug, Default)]
pub struct ContentQuery {
    pub page: u64,
    pub page_size: u64,
    pub status: Option<ContentStatus>,
    /// Part of the title or the slug.
    pub search: Option<String>,
    /// Language in which the entry is not complete, or complete but outdated.
    pub incomplete: Option<String>,
    pub sort: ContentSort,
    pub order: SortOrder,
    /// What a plugin knows about its own content, such as
    /// [`entry_in`](crate::entry_in).
    pub only: Vec<SimpleExpr>,
    /// Entries that come before all others.
    pub first: Option<SimpleExpr>,
}

/// Paginated typed collection result.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentPage<T> {
    pub entries: Vec<ContentRecord<T>>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

/// Input shared by generated create handlers.
pub struct NewContent<T> {
    pub title: String,
    pub slug: String,
    pub fields: T,
}

/// Input shared by generated update handlers.
pub struct ContentPatch<T> {
    pub title: Option<String>,
    pub slug: Option<String>,
    /// Keep leading people from the current slug to the new one.
    pub remember_old_slug: bool,
    /// Old slugs to keep. The entry forgets the others.
    pub old_slugs: Option<Vec<String>>,
    pub fields: Option<T>,
    pub fields_to_save: FieldsToSave,
    pub base: ContentBase,
}

/// Compile-time collection metadata retained for routing and prebuild.
#[derive(Clone, Debug)]
pub struct ContentCollectionRegistration {
    name: &'static str,
    label: &'static str,
    label_ko: Option<&'static str>,
    order: i32,
    schema: Value,
    default_value: Value,
    shape: ContentShape,
    plugin_name: Option<&'static str>,
    api_path: Option<String>,
    page_path: Option<String>,
    public_api_path: Option<String>,
}

impl ContentCollectionRegistration {
    pub fn new<T>(name: &'static str, label: &'static str, order: i32, schema: Value) -> Self
    where
        T: ContentFields + Default,
    {
        assert_valid_collection_name(name);
        assert!(
            !label.trim().is_empty(),
            "content collection label must not be empty"
        );

        Self {
            name,
            label,
            label_ko: None,
            order,
            schema,
            default_value: serde_json::to_value(T::default())
                .expect("content collection Default must serialize as JSON"),
            shape: ContentShape::new::<T>(name, label),
            plugin_name: None,
            api_path: None,
            page_path: None,
            public_api_path: None,
        }
    }

    /// Name the collection in Korean for the admin menu.
    #[must_use]
    pub fn with_label_ko(mut self, label: &'static str) -> Self {
        self.label_ko = Some(label);
        self.shape.label_ko = Some(label);
        self
    }

    /// Bind the collection to the plugin namespace that declared it.
    #[must_use]
    pub fn for_plugin(mut self, plugin_name: &'static str, api_prefix: &'static str) -> Self {
        let api_path = format!("{api_prefix}/{}", self.name);
        self.plugin_name = Some(plugin_name);
        self.page_path = Some(format!("/{plugin_name}/{}", self.name));
        self.public_api_path = Some(format!("{api_path}/published"));
        self.api_path = Some(api_path);
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// What works on its entries without their type.
    pub fn shape(&self) -> ContentShape {
        self.shape
    }

    pub fn label(&self) -> &'static str {
        self.label
    }

    pub fn label_ko(&self) -> Option<&'static str> {
        self.label_ko
    }

    pub fn order(&self) -> i32 {
        self.order
    }

    pub fn plugin_name(&self) -> &'static str {
        self.plugin_name
            .expect("content collection must be assigned to a plugin")
    }

    pub fn api_path(&self) -> &str {
        self.api_path
            .as_deref()
            .expect("content collection must be assigned to a plugin")
    }

    pub fn page_path(&self) -> &str {
        self.page_path
            .as_deref()
            .expect("content collection must be assigned to a plugin")
    }

    pub fn public_api_path(&self) -> &str {
        self.public_api_path
            .as_deref()
            .expect("content collection must be assigned to a plugin")
    }

    pub fn export_info(&self) -> ContentCollectionInfo {
        ContentCollectionInfo {
            name: self.name.to_string(),
            label: self.label.to_string(),
            label_ko: self.label_ko.map(String::from),
            order: self.order,
            schema: self.schema.clone(),
            default_value: self.default_value.clone(),
            api_path: self.api_path().to_string(),
            page_path: self.page_path().to_string(),
            public_api_path: self.public_api_path().to_string(),
        }
    }
}

pub(crate) fn assert_valid_collection_name(name: &str) {
    let valid = !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    assert!(
        valid,
        "content collection names must be 1-64 lowercase kebab-case characters"
    );
}

/// How many entries of a collection are in the given state.
pub async fn count_content(
    db: &DatabaseConnection,
    collection: &str,
    status: ContentStatus,
) -> Result<u64, sea_orm::DbErr> {
    content_entries::Entity::find()
        .filter(content_entries::Column::Collection.eq(collection))
        .filter(content_entries::Column::Status.eq(status.as_str()))
        .count(db)
        .await
}

/// Whether any collection has an entry, published or not, or one that can come back
/// from the trash.
pub async fn has_content(db: &impl ConnectionTrait) -> Result<bool, sea_orm::DbErr> {
    let stored = content_entries::Entity::find().one(db).await?.is_some();
    Ok(stored || count_content_in_trash(db).await? > 0)
}

/// Whether an entry is published, for the state of [`OwnContent`](crate::OwnContent) that
/// visitors see for as long as it is.
pub async fn is_published(db: &impl ConnectionTrait, id: &str) -> Result<bool, sea_orm::DbErr> {
    let entry = content_entries::Entity::find_by_id(id).one(db).await?;
    Ok(entry.is_some_and(|entry| entry.status == ContentStatus::Published.as_str()))
}

/// Shared CRUD implementation used by concrete generated collection handlers.
#[derive(Clone)]
pub struct ContentRepository<T> {
    db: DatabaseConnection,
    collection: &'static str,
    images: Images,
    fields: PhantomData<fn() -> T>,
}

impl<T> ContentRepository<T>
where
    T: ContentFields,
{
    pub fn new(db: DatabaseConnection, collection: &'static str) -> Self {
        assert_valid_collection_name(collection);
        debug_assert_eq!(
            content_entries::COMPOSITE_UNIQUES,
            &[&["collection", "slug"] as &[&str]],
            "the content repository relies on collection-scoped unique slugs"
        );
        Self {
            db,
            collection,
            images: Images::default(),
            fields: PhantomData,
        }
    }

    /// For the copies of the entries of a collection, which are called `posts.copy` for
    /// `posts`. [`copy_entry`](crate::copy_entry) makes one.
    pub fn of_copies(db: DatabaseConnection, collection: &'static str) -> Self {
        let copied = copied_collection(collection);
        Self {
            collection,
            ..Self::new(db, copied.expect("the name of a collection of copies"))
        }
    }

    #[must_use]
    pub fn with_images(mut self, images: Images) -> Self {
        self.images = images;
        self
    }

    /// The fields as visitors get them.
    fn shown(&self, fields: T) -> Result<T, ContentError> {
        Ok(match self.images {
            Images::Served => fields,
            Images::Missing => fields.without_images()?,
        })
    }

    /// The entry for events, which webhooks pass on to other sites. A plugin adds
    /// [`ContentSnapshot::own`] to its own content.
    pub fn snapshot(&self, record: &ContentRecord<T>) -> Result<ContentSnapshot, ContentError> {
        let mut snapshot = ContentSnapshot::from_record(record)?;
        if self.images == Images::Missing {
            snapshot.fields = serde_json::to_value(self.shown(record.fields.clone())?)?;
        }
        Ok(snapshot)
    }

    /// Fails with [`ContentError::Incomplete`] if publishing the entry would.
    pub async fn check_complete(
        &self,
        db: &impl ConnectionTrait,
        id: &str,
    ) -> Result<(), ContentError> {
        let model = find_entry(db, self.collection, id).await?;
        self.ensure_complete(db, &model.title, &serde_json::from_value(model.fields)?).await
    }

    /// Refuse what visitors would see as unfinished.
    async fn ensure_complete(
        &self,
        db: &impl ConnectionTrait,
        title: &str,
        fields: &T,
    ) -> Result<(), ContentError> {
        ensure_complete(db, title, &self.shown(fields.clone())?).await
    }

    pub async fn list(&self, query: ContentQuery) -> Result<ContentPage<T>, ContentError> {
        let page = query.page.max(1);
        let page_size = query.page_size.clamp(1, MAX_CONTENT_PAGE_SIZE);
        let order = match query.order {
            SortOrder::Asc => Order::Asc,
            SortOrder::Desc => Order::Desc,
        };
        let mut found = content_entries::Entity::find()
            .filter(content_entries::Column::Collection.eq(self.collection));
        if let Some(status) = query.status {
            found = found.filter(content_entries::Column::Status.eq(status.as_str()));
        }
        let search = query.search.as_deref().map(str::trim).unwrap_or_default();
        if !search.is_empty() {
            found = found.filter(
                Condition::any()
                    .add(contains(content_entries::Column::Title, search))
                    .add(contains(content_entries::Column::Slug, search)),
            );
        }
        for condition in query.only {
            found = found.filter(condition);
        }
        if let Some(first) = query.first {
            found = found.order_by(first, Order::Desc);
        }
        let found = match query.sort {
            ContentSort::Title => found.order_by(content_entries::Column::Title, order),
            ContentSort::UpdatedAt => found.order_by(content_entries::Column::UpdatedAt, order),
            ContentSort::PublishedAt => {
                let times = [
                    content_entries::Column::PublishedAt,
                    content_entries::Column::FirstPublishedAt,
                    content_entries::Column::CreatedAt,
                ];
                let time = Func::coalesce(times.map(Expr::col));
                found.order_by(Expr::expr(time), order)
            }
        }
        // Keeps entries with equal values from moving between pages.
        .order_by(content_entries::Column::Id, Order::Asc);

        let languages = ContentLanguages::load(&self.db).await?;
        let Some(incomplete) = query.incomplete else {
            let paginator = found.paginate(&self.db, page_size);
            let total = paginator.num_items().await?;
            let models = paginator.fetch_page(page - 1).await?;
            return Ok(ContentPage {
                entries: self.decode_all(models, &languages).await?,
                total,
                page,
                page_size,
            });
        };

        // Only the collection knows which of its fields have to be filled in,
        // so the database cannot answer this.
        if incomplete != languages.default && languages.other(&incomplete).is_none() {
            return Err(ContentError::UnknownLanguage(incomplete));
        }
        let mut entries = self
            .decode_all(found.all(&self.db).await?, &languages)
            .await?;
        entries.retain(|entry| {
            entry.languages.iter().any(|language| {
                language.locale == incomplete && language.state != LanguageState::Complete
            })
        });
        let total = entries.len() as u64;
        let skipped = usize::try_from((page - 1).saturating_mul(page_size)).unwrap_or(usize::MAX);
        Ok(ContentPage {
            entries: entries
                .into_iter()
                .skip(skipped)
                .take(page_size as usize)
                .collect(),
            total,
            page,
            page_size,
        })
    }

    /// Published entries as the public reads them in `locale`, in the same order.
    ///
    /// Without a complete translation the default language stands in for it, or the
    /// entry comes without a text if the site prefers that.
    pub async fn shown_in(
        &self,
        records: Vec<ContentRecord<T>>,
        locale: Option<&str>,
    ) -> Result<Vec<PublishedContent<T>>, ContentError>
    where
        T: Default,
    {
        let languages = ContentLanguages::load(&self.db).await?;
        let mut translations = HashMap::new();
        let public = locale
            .and_then(|locale| languages.other(locale))
            .filter(|language| language.public);
        if let Some(language) = public {
            let ids = records.iter().map(|record| record.id.clone());
            let found = content_translations::Entity::find()
                .filter(content_translations::Column::EntryId.is_in(ids))
                .filter(content_translations::Column::Locale.eq(&language.code))
                .filter(content_translations::Column::Complete.eq(true))
                .all(&self.db)
                .await?;
            translations.extend(found.into_iter().map(|own| (own.entry_id.clone(), own)));
        }
        let is_default = locale.is_none_or(|locale| locale == languages.default);
        records
            .into_iter()
            .map(|mut record| {
                if let Some(translation) = translations.remove(&record.id) {
                    let mut fields: T = serde_json::from_value(translation.fields)?;
                    fields.share_media(&record.fields);
                    record.title = translation.title;
                    record.fields = self.shown(fields)?;
                    return Ok(PublishedContent {
                        record,
                        locale: translation.locale,
                        translated: true,
                    });
                }
                if !is_default && languages.missing_translation == MissingTranslation::Empty {
                    record.title.clear();
                    record.fields = T::default();
                    return Ok(PublishedContent {
                        record,
                        translated: false,
                        locale: locale.unwrap_or(&languages.default).to_string(),
                    });
                }
                record.fields = self.shown(record.fields)?;
                Ok(PublishedContent {
                    record,
                    translated: is_default,
                    locale: languages.default.clone(),
                })
            })
            .collect()
    }

    async fn decode_all(
        &self,
        models: Vec<content_entries::Model>,
        languages: &ContentLanguages,
    ) -> Result<Vec<ContentRecord<T>>, ContentError> {
        let mut attached = HashMap::new();
        // Databases limit how many values one statement may name.
        for some in models.chunks(500) {
            let ids = some.iter().map(|model| model.id.clone());
            attached.extend(Attached::load_all(&self.db, ids).await?);
        }
        models
            .into_iter()
            .map(|model| {
                let attached = attached.remove(&model.id).unwrap_or_default();
                decode_record(model, attached, languages)
            })
            .collect()
    }

    pub async fn get(&self, id: &str) -> Result<ContentRecord<T>, ContentError> {
        let model = find_entry(&self.db, self.collection, id).await?;
        let languages = ContentLanguages::load(&self.db).await?;
        decode_record(model, Attached::load(&self.db, id).await?, &languages)
    }

    /// The published entry with this slug, or [`ContentError::Moved`] when a
    /// published entry used to have it.
    ///
    /// Without a complete translation into `locale` the default language stands
    /// in for it, or the entry comes without a text if the site prefers that.
    pub async fn published(
        &self,
        slug: &str,
        locale: Option<&str>,
    ) -> Result<PublishedContent<T>, ContentError>
    where
        T: Default,
    {
        let slug = normalize_slug(slug)?;
        let published = content_entries::Entity::find()
            .filter(content_entries::Column::Collection.eq(self.collection))
            .filter(content_entries::Column::Status.eq(ContentStatus::Published.as_str()));
        if let Some(model) = published
            .clone()
            .filter(content_entries::Column::Slug.eq(&slug))
            .one(&self.db)
            .await?
        {
            let languages = ContentLanguages::load(&self.db).await?;
            let attached = Attached::load(&self.db, &model.id).await?;
            let record = decode_record(model, attached, &languages)?;
            let shown = self.shown_in(vec![record], locale).await?.pop();
            return shown.ok_or(ContentError::NotFound);
        }

        let old = content_old_slugs::Entity::find_by_id((self.collection.to_string(), slug))
            .one(&self.db)
            .await?
            .ok_or(ContentError::NotFound)?;
        let moved = published
            .filter(content_entries::Column::Id.eq(old.entry_id))
            .one(&self.db)
            .await?
            .ok_or(ContentError::NotFound)?;
        Err(ContentError::Moved(moved.slug))
    }

    pub async fn create(
        &self,
        events: &EventBus,
        actor: &str,
        input: NewContent<T>,
    ) -> Result<ContentRecord<T>, ContentError> {
        let mut transaction = events.begin().await?;
        transaction.expect_new(self.collection, actor).await?;
        let record = self.create_in(transaction.connection(), actor, input).await?;
        transaction.made(self.collection, actor, &record.id).await?;
        transaction
            .emit(&ContentCreated {
                actor: actor.to_string(),
                content: self.snapshot(&record)?,
            })
            .await?;
        transaction.commit().await?;
        Ok(record)
    }

    /// [`Self::create`] as part of something larger, which has to tell others of it.
    pub async fn create_in(
        &self,
        db: &DatabaseTransaction,
        actor: &str,
        input: NewContent<T>,
    ) -> Result<ContentRecord<T>, ContentError> {
        let title = normalize_title(&input.title)?;
        let slug = normalize_slug(&input.slug)?;
        input.fields.validate().map_err(ContentError::Invalid)?;
        let fields = serde_json::to_value(&input.fields)?;
        let now = chrono::Utc::now();

        ensure_slug_available(db, self.collection, &slug, None).await?;
        let stored = content_entries::ActiveModel {
            id: Set(random_id()),
            collection: Set(self.collection.to_string()),
            title: Set(title),
            slug: Set(slug),
            status: Set(ContentStatus::Draft.as_str().to_string()),
            author: Set(actor.to_string()),
            fields: Set(fields),
            created_at: Set(now.into()),
            updated_at: Set(now.into()),
            published_at: Set(None),
            updated_by: Set(Some(actor.to_string())),
            first_published_at: Set(None),
            first_published_by: Set(None),
            text_revision: Set(0),
            text_changed_at: Set(None),
            media_revision: Set(0),
            media_changed_at: Set(None),
            content_edit: Set(0),
            content_edited_at: Set(None),
            content_edited_by: Set(None),
            slug_edit: Set(0),
            slug_edited_at: Set(None),
            slug_edited_by: Set(None),
            media_edit: Set(0),
            media_edited_at: Set(None),
            media_edited_by: Set(None),
        }
        .insert(db)
        .await?;
        let languages = ContentLanguages::load(db).await?;
        decode_record(stored, Attached::default(), &languages)
    }

    pub async fn update(
        &self,
        events: &EventBus,
        actor: &str,
        id: &str,
        patch: ContentPatch<T>,
    ) -> Result<ContentRecord<T>, ContentError> {
        let mut transaction = events.begin().await?;
        let ContentUpdate { record, changes } = self
            .update_in(transaction.connection(), actor, id, patch)
            .await?;
        transaction
            .emit(&ContentUpdated {
                actor: actor.to_string(),
                content: self.snapshot(&record)?,
            })
            .await?;
        if !changes.is_empty() {
            transaction
                .emit(&ContentOldSlugsChanged {
                    actor: actor.to_string(),
                    content_id: record.id.clone(),
                    collection: record.collection.clone(),
                    title: record.title.clone(),
                    slug: record.slug.clone(),
                    added: changes.added,
                    removed: changes.removed,
                })
                .await?;
        }
        transaction.commit().await?;
        Ok(record)
    }

    /// [`Self::update`] as part of something larger, which has to tell others of it.
    pub async fn update_in(
        &self,
        db: &DatabaseTransaction,
        actor: &str,
        id: &str,
        patch: ContentPatch<T>,
    ) -> Result<ContentUpdate<T>, ContentError> {
        if patch.title.is_none()
            && patch.slug.is_none()
            && patch.old_slugs.is_none()
            && patch.fields.is_none()
        {
            return Err(ContentError::Invalid(
                "an update must include title, slug, oldSlugs, or fields".to_string(),
            ));
        }

        let model = find_entry(db, self.collection, id).await?;
        let current_slug = model.slug.clone();
        let mut attached = Attached::load(db, id).await?;
        let known: Vec<_> = attached.old_slugs.iter().map(|old| old.slug.clone()).collect();
        let mut old_slugs = known.clone();
        if let Some(keep) = &patch.old_slugs {
            old_slugs.retain(|slug| keep.contains(slug));
        }
        let before: T = serde_json::from_value(model.fields.clone())?;
        let title = match &patch.title {
            Some(title) => normalize_title(title)?,
            None => model.title.clone(),
        };
        let mut fields = patch.fields.unwrap_or_else(|| before.clone());
        match patch.fields_to_save {
            FieldsToSave::All => {}
            FieldsToSave::Content => fields.share_media(&before),
            FieldsToSave::Media => {
                let sent = std::mem::replace(&mut fields, before.clone());
                fields.share_media(&sent);
            }
        }
        let slug = patch.slug.as_deref().map(normalize_slug).transpose()?;
        let mut own_fields = fields.clone();
        own_fields.share_media(&before);
        let content_changed = title != model.title
            || serde_json::to_value(&own_fields)? != serde_json::to_value(&before)?;
        let media_changed = fields.media() != before.media();
        let slug_changed = slug.as_ref().is_some_and(|slug| *slug != current_slug)
            || old_slugs != known;
        let base = patch.base;
        let unseen: Vec<_> = [
            (ContentPart::Content, content_changed, base.content, content_edit(&model)),
            (ContentPart::Slug, slug_changed, base.slug, slug_edit(&model)),
            (ContentPart::Media, media_changed, base.media, media_edit(&model)),
        ]
        .into_iter()
        .filter(|(_, changed, seen, edit)| {
            *changed && seen.is_some_and(|seen| seen != edit.revision)
        })
        .map(|(part, _, _, edit)| ContentConflict { part, edit })
        .collect();
        if !unseen.is_empty() {
            return Err(ContentError::Conflict(unseen));
        }
        fields.validate().map_err(ContentError::Invalid)?;
        if ContentStatus::from_str(&model.status)? == ContentStatus::Published {
            self.ensure_complete(db, &title, &fields).await?;
        }
        let now = chrono::Utc::now();
        let next_revision = source_revision(&model) + 1;
        let title_changed = title != model.title;
        let text_changed =
            (title_changed && T::has_title()) || fields.text()? != before.text()?;
        if title_changed && !T::has_title() {
            attached.rename(db, id, &title).await?;
        }
        let next_content = model.content_edit + 1;
        let next_slug = model.slug_edit + 1;
        let next_media = model.media_edit + 1;
        let mut active = model.into_active_model();
        if content_changed {
            active.content_edit = Set(next_content);
            active.content_edited_at = Set(Some(now.into()));
            active.content_edited_by = Set(Some(actor.to_string()));
        }
        if slug_changed {
            active.slug_edit = Set(next_slug);
            active.slug_edited_at = Set(Some(now.into()));
            active.slug_edited_by = Set(Some(actor.to_string()));
        }
        if media_changed {
            active.media_edit = Set(next_media);
            active.media_edited_at = Set(Some(now.into()));
            active.media_edited_by = Set(Some(actor.to_string()));
        }
        if text_changed {
            active.text_revision = Set(next_revision);
            active.text_changed_at = Set(Some(now.into()));
        }
        if fields.media() != before.media() {
            attached
                .replace_media(db, &fields)
                .await?;
            if fields.media().is_some() {
                active.media_revision = Set(next_revision);
                active.media_changed_at = Set(Some(now.into()));
            }
        }
        active.title = Set(title);
        active.fields = Set(serde_json::to_value(&fields)?);
        if let Some(slug) = slug {
            ensure_slug_available(db, self.collection, &slug, Some(id))
                .await?;
            if slug != current_slug {
                // Going back to an earlier slug makes it the current one again.
                old_slugs.retain(|old| *old != slug);
                if patch.remember_old_slug {
                    old_slugs.push(current_slug);
                }
            }
            active.slug = Set(slug);
        }
        active.updated_at = Set(now.into());
        active.updated_by = Set(Some(actor.to_string()));
        let stored = active.update(db).await?;
        let changes = OldSlugChanges::between(&known, &old_slugs);
        changes
            .store(db, self.collection, id, now)
            .await?;
        attached.old_slugs = old_slugs
            .into_iter()
            .map(|slug| {
                let before = attached.old_slugs.iter().find(|old| old.slug == slug);
                before.cloned().unwrap_or(OldSlug {
                    slug,
                    used_until: now.to_rfc3339(),
                })
            })
            .collect();
        let languages = ContentLanguages::load(db).await?;
        Ok(ContentUpdate {
            record: decode_record(stored, attached, &languages)?,
            changes,
        })
    }

    pub async fn publish(
        &self,
        events: &EventBus,
        actor: &str,
        id: &str,
    ) -> Result<ContentRecord<T>, ContentError> {
        self.transition(events, actor, id, ContentStatus::Published)
            .await
    }

    pub async fn unpublish(
        &self,
        events: &EventBus,
        actor: &str,
        id: &str,
    ) -> Result<ContentRecord<T>, ContentError> {
        self.transition(events, actor, id, ContentStatus::Draft)
            .await
    }

    async fn transition(
        &self,
        events: &EventBus,
        actor: &str,
        id: &str,
        status: ContentStatus,
    ) -> Result<ContentRecord<T>, ContentError> {
        let mut transaction = events.begin().await?;
        let (record, changed) = self
            .transition_in(transaction.connection(), actor, id, status)
            .await?;
        if !changed {
            transaction.rollback().await?;
            return Ok(record);
        }
        let actor = actor.to_string();
        let content = self.snapshot(&record)?;
        match status {
            ContentStatus::Draft => {
                transaction.emit(&ContentUnpublished { actor, content }).await?;
            }
            ContentStatus::Published => {
                transaction.emit(&ContentPublished { actor, content }).await?;
            }
        }
        transaction.commit().await?;
        Ok(record)
    }

    /// Publish or unpublish as part of something larger, which has to tell others of
    /// it. Also answers whether the entry was different before.
    pub async fn transition_in(
        &self,
        db: &DatabaseTransaction,
        actor: &str,
        id: &str,
        status: ContentStatus,
    ) -> Result<(ContentRecord<T>, bool), ContentError> {
        let model = find_entry(db, self.collection, id).await?;
        let unchanged = ContentStatus::from_str(&model.status)? == status;
        self.change_status(db, actor, model, status, chrono::Utc::now(), unchanged).await
    }

    /// Publish as of `time`, which may be still to come. An entry that is published
    /// gets the other time. Whoever serves it to the public has to look at it.
    pub async fn publish_from(
        &self,
        db: &DatabaseTransaction,
        actor: &str,
        id: &str,
        time: DateTime<Utc>,
    ) -> Result<(ContentRecord<T>, bool), ContentError> {
        let model = find_entry(db, self.collection, id).await?;
        let unchanged = model.published_at.is_some_and(|published| published == time);
        self.change_status(db, actor, model, ContentStatus::Published, time, unchanged).await
    }

    async fn change_status(
        &self,
        db: &DatabaseTransaction,
        actor: &str,
        model: content_entries::Model,
        status: ContentStatus,
        time: DateTime<Utc>,
        unchanged: bool,
    ) -> Result<(ContentRecord<T>, bool), ContentError> {
        let attached = Attached::load(db, &model.id).await?;
        let languages = ContentLanguages::load(db).await?;
        if unchanged {
            return Ok((decode_record(model, attached, &languages)?, false));
        }
        if status == ContentStatus::Published {
            let fields: T = serde_json::from_value(model.fields.clone())?;
            self.ensure_complete(db, &model.title, &fields).await?;
        }

        let now = Utc::now();
        // One that was only planned does not count.
        let first_published_at = first_published_at(&model).filter(|first| *first <= now);
        let mut active = model.into_active_model();
        active.updated_by = Set(Some(actor.to_string()));
        if first_published_at.is_some() {
            // Entries from before this was kept only know the current period.
            active.first_published_at = Set(first_published_at);
        } else if status == ContentStatus::Published {
            active.first_published_at = Set(Some(time.into()));
            active.first_published_by = Set(Some(actor.to_string()));
        } else {
            active.first_published_at = Set(None);
            active.first_published_by = Set(None);
        }
        active.status = Set(status.as_str().to_string());
        active.updated_at = Set(now.into());
        active.published_at = Set(match status {
            ContentStatus::Draft => None,
            ContentStatus::Published => Some(time.into()),
        });
        let stored = active.update(db).await?;
        Ok((decode_record(stored, attached, &languages)?, true))
    }

    /// What an entry says in a language, also if the site does not have that one anymore.
    /// Nothing if nobody has finished it there, or if the default language is newer.
    pub async fn finished_text(
        &self,
        db: &impl ConnectionTrait,
        id: &str,
        locale: &str,
    ) -> Result<Option<T>, ContentError> {
        let model = find_entry(db, self.collection, id).await?;
        let source: T = serde_json::from_value(model.fields.clone())?;
        if locale == ContentLanguages::load(db).await?.default {
            let is_complete = source_state(&model.title, &source)? == LanguageState::Complete;
            return is_complete.then(|| self.shown(source)).transpose();
        }
        let found = content_translations::Entity::find_by_id((id.to_string(), locale.to_string()))
            .one(db)
            .await?
            .filter(|own| own.complete && own.source_revision >= source_revision(&model));
        let Some(translation) = found else { return Ok(None) };
        let mut fields: T = serde_json::from_value(translation.fields)?;
        fields.share_media(&source);
        Ok(Some(self.shown(fields)?))
    }

    /// The entry as a transaction sees it.
    pub async fn get_in(
        &self,
        db: &DatabaseTransaction,
        id: &str,
    ) -> Result<ContentRecord<T>, ContentError> {
        let model = find_entry(db, self.collection, id).await?;
        let languages = ContentLanguages::load(db).await?;
        decode_record(model, Attached::load(db, id).await?, &languages)
    }

    /// Delete an entry. If the trash keeps it, it can come back for a while.
    pub async fn delete(
        &self,
        events: &EventBus,
        trash: Trash,
        actor: &str,
        id: &str,
    ) -> Result<String, ContentError> {
        let mut transaction = events.begin().await?;
        let record = self
            .delete_in(transaction.connection(), trash, actor, id, Value::Null)
            .await?;
        transaction
            .emit(&ContentDeleted {
                actor: actor.to_string(),
                content: self.snapshot(&record)?,
            })
            .await?;
        transaction.commit().await?;
        Ok(record.id)
    }

    /// [`Self::delete`] as part of something larger, which has to tell others of it.
    ///
    /// The trash keeps `own` with the entry, which is what the plugin needs besides it
    /// to bring it back. [`own_part_in_trash`](crate::own_part_in_trash) reads it.
    pub async fn delete_in(
        &self,
        db: &DatabaseTransaction,
        trash: Trash,
        actor: &str,
        id: &str,
        own: Value,
    ) -> Result<ContentRecord<T>, ContentError> {
        self.discard_in(db, trash, actor, id, own, None).await
    }

    /// [`Self::delete_in`] with something larger that is deleted as well, which has the
    /// ID `parent` in the trash.
    /// [`restore_content_part`](crate::restore_content_part) brings it back.
    pub async fn delete_part_in(
        &self,
        db: &DatabaseTransaction,
        trash: Trash,
        actor: &str,
        id: &str,
        own: Value,
        parent: &str,
    ) -> Result<ContentRecord<T>, ContentError> {
        self.discard_in(db, trash, actor, id, own, Some(parent.to_string())).await
    }

    async fn discard_in(
        &self,
        db: &DatabaseTransaction,
        trash: Trash,
        actor: &str,
        id: &str,
        own: Value,
        parent: Option<String>,
    ) -> Result<ContentRecord<T>, ContentError> {
        let model = find_entry(db, self.collection, id).await?;
        let languages = ContentLanguages::load(db).await?;
        let record = decode_record(model.clone(), Attached::default(), &languages)?;
        discard_entry(db, trash, actor, model, own, parent).await?;
        content_deletions::ActiveModel {
            entry_id: Set(id.to_string()),
            deleted_by: Set(actor.to_string()),
            deleted_at: Set(chrono::Utc::now().into()),
        }
        .insert(db)
        .await?;
        Ok(record)
    }
}

impl<T> ContentRepository<T>
where
    T: ContentFields + Default,
{
    /// An entry in one of the other languages, empty until someone writes it.
    pub async fn translation(
        &self,
        id: &str,
        locale: &str,
    ) -> Result<ContentTranslation<T>, ContentError> {
        let entry = self.entry(&self.db, id).await?;
        let locale = other_language(&self.db, locale).await?.code;
        let stored = content_translations::Entity::find_by_id((id.to_string(), locale.clone()))
            .one(&self.db)
            .await?;
        decode_translation(&entry, locale, stored)
    }

    pub async fn save_translation(
        &self,
        events: &EventBus,
        actor: &str,
        id: &str,
        locale: &str,
        input: TranslationInput<T>,
    ) -> Result<ContentTranslation<T>, ContentError> {
        let mut transaction = events.begin().await?;
        let (translation, saved) = self
            .save_translation_in(transaction.connection(), actor, id, locale, input)
            .await?;
        transaction.emit(&saved).await?;
        transaction.commit().await?;
        Ok(translation)
    }

    /// [`Self::save_translation`] as part of something larger, which has to tell
    /// others of it. Comes with the event for that.
    pub async fn save_translation_in(
        &self,
        db: &DatabaseTransaction,
        actor: &str,
        id: &str,
        locale: &str,
        input: TranslationInput<T>,
    ) -> Result<(ContentTranslation<T>, ContentTranslationSaved), ContentError> {
        let entry = self.entry(db, id).await?;
        let language = other_language(db, locale).await?;
        let locale = language.code;
        let title = if T::has_title() {
            normalize_title(&input.title)?
        } else {
            entry.title.clone()
        };
        let mut fields = input.fields;
        fields.share_media(&serde_json::from_value(entry.fields.clone())?);
        fields.validate().map_err(ContentError::Invalid)?;
        if input.complete {
            self.ensure_complete(db, &title, &fields).await?;
        }

        let known = content_translations::Entity::find_by_id((id.to_string(), locale.clone()))
            .one(db)
            .await?;
        let edit = ContentEdit {
            revision: known.as_ref().map_or(0, |known| known.content_edit),
            edited_at: known.as_ref().map(|known| known.updated_at.to_rfc3339()),
            edited_by: known.as_ref().map(|known| known.updated_by.clone()),
        };
        if input.revision.is_some_and(|seen| seen != edit.revision) {
            return Err(ContentError::Conflict(vec![ContentConflict {
                part: ContentPart::Content,
                edit,
            }]));
        }

        let was_complete = known.as_ref().is_some_and(|known| known.complete);
        let now = chrono::Utc::now();
        let current = source_revision(&entry);
        let row = content_translations::ActiveModel {
            entry_id: Set(id.to_string()),
            locale: Set(locale.clone()),
            title: Set(title),
            fields: Set(serde_json::to_value(&fields)?),
            complete: Set(input.complete),
            // Someone who had an older text on screen has not seen the new one.
            source_revision: Set(input.source_revision.unwrap_or(current).min(current)),
            updated_by: Set(actor.to_string()),
            updated_at: Set(now.into()),
            content_edit: Set(known.as_ref().map_or(0, |known| known.content_edit) + 1),
        };
        let stored = match known {
            Some(_) => row.reset_all().update(db).await?,
            None => row.insert(db).await?,
        };
        let mut active = entry.into_active_model();
        active.updated_at = Set(now.into());
        active.updated_by = Set(Some(actor.to_string()));
        let entry = active.update(db).await?;
        let seen = ContentStatus::from_str(&entry.status)? == ContentStatus::Published
            && language.public
            && (was_complete || stored.complete);
        let mut published = seen
            .then(|| ContentSnapshot::try_from(entry.clone()))
            .transpose()?;
        if let Some(entry) = &mut published {
            let fields = serde_json::from_value(std::mem::take(&mut entry.fields))?;
            entry.fields = serde_json::to_value(self.shown(fields)?)?;
        }

        let saved = ContentTranslationSaved {
            actor: actor.to_string(),
            content_id: entry.id.clone(),
            collection: entry.collection.clone(),
            locale: locale.clone(),
            title: stored.title.clone(),
            complete: stored.complete,
            published,
        };
        Ok((decode_translation(&entry, locale, Some(stored))?, saved))
    }

    async fn entry(
        &self,
        db: &impl ConnectionTrait,
        id: &str,
    ) -> Result<content_entries::Model, ContentError> {
        find_entry(db, self.collection, id).await
    }
}

/// A condition for search boxes: the column has the text somewhere, in capital or
/// small letters.
pub fn contains(column: impl ColumnTrait, text: &str) -> SimpleExpr {
    let pattern = format!("%{}%", escape_like(&text.to_lowercase()));
    // Named in full, as importing it makes `i32::max` ambiguous.
    sea_orm::sea_query::ExprTrait::like(
        Expr::expr(Func::lower(Expr::col(column))),
        LikeExpr::new(pattern).escape('\\'),
    )
}

/// Makes the wildcards of `LIKE` stand for themselves.
fn escape_like(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        if matches!(letter, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(letter);
    }
    escaped
}

/// Says who deleted the entry if it is gone.
async fn find_entry(
    db: &impl ConnectionTrait,
    collection: &str,
    id: &str,
) -> Result<content_entries::Model, ContentError> {
    if let Some(entry) = content_entries::Entity::find_by_id(id)
        .filter(content_entries::Column::Collection.eq(collection))
        .one(db)
        .await?
    {
        return Ok(entry);
    }
    let Some(deletion) = content_deletions::Entity::find_by_id(id).one(db).await? else {
        return Err(ContentError::NotFound);
    };
    Err(ContentError::Deleted {
        by: deletion.deleted_by,
        at: deletion.deleted_at.to_rfc3339(),
        restorable: trash::Entity::find_by_id(id).count(db).await? > 0,
    })
}

fn content_edit(entry: &content_entries::Model) -> ContentEdit {
    ContentEdit {
        revision: entry.content_edit,
        edited_at: entry.content_edited_at.map(|time| time.to_rfc3339()),
        edited_by: entry.content_edited_by.clone(),
    }
}

fn slug_edit(entry: &content_entries::Model) -> ContentEdit {
    ContentEdit {
        revision: entry.slug_edit,
        edited_at: entry.slug_edited_at.map(|time| time.to_rfc3339()),
        edited_by: entry.slug_edited_by.clone(),
    }
}

fn media_edit(entry: &content_entries::Model) -> ContentEdit {
    ContentEdit {
        revision: entry.media_edit,
        edited_at: entry.media_edited_at.map(|time| time.to_rfc3339()),
        edited_by: entry.media_edited_by.clone(),
    }
}

async fn other_language(
    db: &impl ConnectionTrait,
    locale: &str,
) -> Result<ContentLanguage, ContentError> {
    ContentLanguages::load(db)
        .await?
        .other(locale)
        .cloned()
        .ok_or_else(|| ContentError::UnknownLanguage(locale.to_string()))
}

async fn ensure_complete(
    db: &impl ConnectionTrait,
    title: &str,
    fields: &impl ContentFields,
) -> Result<(), ContentError> {
    let mut missing: Vec<_> = title
        .is_empty()
        .then_some("title")
        .into_iter()
        .chain(fields.missing_text())
        .collect();
    let media_text = fields.missing_media_text();
    if !media_text.is_empty() && needs_media_text(db).await? {
        missing.extend(media_text);
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(ContentError::Incomplete(
            missing.into_iter().map(String::from).collect(),
        ))
    }
}

/// Whether an image needs a description before it is public. It does, unless
/// the settings of the `media` plugin say otherwise.
async fn needs_media_text(db: &impl ConnectionTrait) -> Result<bool, ContentError> {
    let row = settings::Entity::find_by_id("media").one(db).await?;
    Ok(row
        .and_then(|row| row.value.get("altTextRequired")?.as_bool())
        .unwrap_or(true))
}

/// Take out what refers to an image, in formatted text and in fields of its own.
fn drop_images(value: &mut Value) {
    match value {
        Value::String(text) if is_media_reference(text) => *value = Value::Null,
        Value::Object(fields) => {
            for (name, field) in fields {
                match field {
                    Value::String(html) if name == "html" => {
                        *html = RichText::from_html(html).without_images().as_html().to_string();
                    }
                    field => drop_images(field),
                }
            }
        }
        Value::Array(values) => values.iter_mut().for_each(drop_images),
        _ => {}
    }
}

/// Grows with every change that translators have to look at.
pub(crate) fn source_revision(entry: &content_entries::Model) -> i32 {
    entry.text_revision.max(entry.media_revision)
}

pub(crate) fn first_published_at(entry: &content_entries::Model) -> Option<DateTimeWithTimeZone> {
    entry.first_published_at.or(entry.published_at)
}

pub(crate) fn is_blank<T: ContentFields>(
    title: &str,
    fields: &T,
) -> Result<bool, serde_json::Error> {
    fn has_text(value: &Value) -> bool {
        match value {
            Value::String(text) => !text.trim().is_empty(),
            Value::Array(values) => values.iter().any(has_text),
            Value::Object(values) => values.values().any(has_text),
            _ => false,
        }
    }
    let titled = T::has_title() && !title.is_empty();
    Ok(!titled && !has_text(&fields.text()?))
}

pub(crate) fn source_state(
    title: &str,
    fields: &impl ContentFields,
) -> Result<LanguageState, ContentError> {
    Ok(if is_blank(title, fields)? {
        LanguageState::Missing
    } else if title.is_empty() || !fields.missing_text().is_empty() {
        LanguageState::Draft
    } else {
        LanguageState::Complete
    })
}

fn translation_state<T: ContentFields>(
    entry: &content_entries::Model,
    translation: &content_translations::Model,
) -> Result<LanguageState, ContentError> {
    if translation.complete {
        return Ok(if source_revision(entry) > translation.source_revision {
            LanguageState::Outdated
        } else {
            LanguageState::Complete
        });
    }
    let fields: T = serde_json::from_value(translation.fields.clone())?;
    Ok(if is_blank(&translation.title, &fields)? {
        LanguageState::Missing
    } else {
        LanguageState::Draft
    })
}

fn decode_translation<T: ContentFields + Default>(
    entry: &content_entries::Model,
    locale: String,
    stored: Option<content_translations::Model>,
) -> Result<ContentTranslation<T>, ContentError> {
    let state = match &stored {
        Some(stored) => translation_state::<T>(entry, stored)?,
        None => LanguageState::Missing,
    };
    let since = |revision: i32, changed_at: Option<DateTimeWithTimeZone>| {
        let seen = stored.as_ref().map_or(0, |stored| stored.source_revision);
        changed_at
            .filter(|_| state == LanguageState::Outdated && revision > seen)
            .map(|time| time.to_rfc3339())
    };
    let text_changed_at = since(entry.text_revision, entry.text_changed_at);
    let media_changed_at = since(entry.media_revision, entry.media_changed_at);
    let revision = stored.as_ref().map_or(0, |stored| stored.content_edit);
    let (title, mut fields, complete, updated) = match stored {
        Some(stored) => (
            stored.title,
            serde_json::from_value(stored.fields)?,
            stored.complete,
            Some((stored.updated_at.to_rfc3339(), stored.updated_by)),
        ),
        None => {
            let title = if T::has_title() { String::new() } else { entry.title.clone() };
            (title, T::default(), false, None)
        }
    };
    fields.share_media(&serde_json::from_value(entry.fields.clone())?);
    let (updated_at, updated_by) = updated.unzip();
    Ok(ContentTranslation {
        locale,
        state,
        title,
        fields,
        complete,
        source_revision: source_revision(entry),
        text_changed_at,
        media_changed_at,
        updated_at,
        updated_by,
        revision,
    })
}

/// What belongs to an entry but has a table of its own.
#[derive(Default)]
struct Attached {
    old_slugs: Vec<OldSlug>,
    translations: Vec<content_translations::Model>,
}

impl Attached {
    async fn load(db: &impl ConnectionTrait, id: &str) -> Result<Self, sea_orm::DbErr> {
        let mut all = Self::load_all(db, [id.to_string()]).await?;
        Ok(all.remove(id).unwrap_or_default())
    }

    async fn load_all(
        db: &impl ConnectionTrait,
        ids: impl IntoIterator<Item = String>,
    ) -> Result<HashMap<String, Self>, sea_orm::DbErr> {
        let ids: Vec<_> = ids.into_iter().collect();
        let mut all = HashMap::<String, Self>::new();
        let old_slugs = content_old_slugs::Entity::find()
            .filter(content_old_slugs::Column::EntryId.is_in(&ids))
            .order_by(content_old_slugs::Column::CreatedAt, Order::Asc)
            .all(db)
            .await?;
        for old in old_slugs {
            all.entry(old.entry_id)
                .or_default()
                .old_slugs
                .push(OldSlug {
                    slug: old.slug,
                    used_until: old.created_at.to_rfc3339(),
                });
        }
        let translations = content_translations::Entity::find()
            .filter(content_translations::Column::EntryId.is_in(&ids))
            .all(db)
            .await?;
        for translation in translations {
            all.entry(translation.entry_id.clone())
                .or_default()
                .translations
                .push(translation);
        }
        Ok(all)
    }

    fn translation(&self, locale: &str) -> Option<&content_translations::Model> {
        self.translations
            .iter()
            .find(|translation| translation.locale == locale)
    }

    /// Bring another name to every language that shares it.
    async fn rename(
        &mut self,
        db: &impl ConnectionTrait,
        id: &str,
        name: &str,
    ) -> Result<(), sea_orm::DbErr> {
        content_translations::Entity::update_many()
            .col_expr(content_translations::Column::Title, Expr::value(name))
            .filter(content_translations::Column::EntryId.eq(id))
            .exec(db)
            .await?;
        for translation in &mut self.translations {
            translation.title = name.to_string();
        }
        Ok(())
    }

    /// Bring the new image to every language. What people wrote about the one
    /// before no longer fits.
    async fn replace_media<T: ContentFields>(
        &mut self,
        db: &impl ConnectionTrait,
        source: &T,
    ) -> Result<(), ContentError> {
        for translation in &mut self.translations {
            let mut fields: T = serde_json::from_value(translation.fields.clone())?;
            fields.share_media(source);
            fields.clear_media_text();
            let mut active = translation.clone().into_active_model();
            active.fields = Set(serde_json::to_value(&fields)?);
            *translation = active.update(db).await?;
        }
        Ok(())
    }
}

pub(crate) async fn ensure_slug_available(
    db: &DatabaseTransaction,
    collection: &str,
    slug: &str,
    except_id: Option<&str>,
) -> Result<(), ContentError> {
    let mut query = content_entries::Entity::find()
        .filter(content_entries::Column::Collection.eq(collection))
        .filter(content_entries::Column::Slug.eq(slug));
    if let Some(id) = except_id {
        query = query.filter(content_entries::Column::Id.ne(id));
    }
    if query.one(db).await?.is_some() {
        return Err(ContentError::DuplicateSlug(slug.to_string()));
    }

    let old = content_old_slugs::Entity::find_by_id((collection.to_string(), slug.to_string()))
        .one(db)
        .await?
        .filter(|old| Some(old.entry_id.as_str()) != except_id);
    if let Some(old) = old {
        let owner = content_entries::Entity::find_by_id(old.entry_id)
            .one(db)
            .await?
            .ok_or(ContentError::NotFound)?;
        return Err(ContentError::OldSlug {
            slug: slug.to_string(),
            title: owner.title,
        });
    }
    Ok(())
}

/// An entry after a change, for whoever has to tell others of it.
pub struct ContentUpdate<T> {
    pub record: ContentRecord<T>,
    pub changes: OldSlugChanges,
}

/// Slugs that lead to an entry since a change, and those that no longer do.
pub struct OldSlugChanges {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

impl OldSlugChanges {
    fn between(before: &[String], after: &[String]) -> Self {
        let missing = |from: &[String], other: &[String]| {
            from.iter()
                .filter(|slug| !other.contains(slug))
                .cloned()
                .collect()
        };
        Self {
            added: missing(after, before),
            removed: missing(before, after),
        }
    }

    fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }

    async fn store(
        &self,
        db: &impl ConnectionTrait,
        collection: &str,
        entry_id: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), sea_orm::DbErr> {
        if !self.removed.is_empty() {
            content_old_slugs::Entity::delete_many()
                .filter(content_old_slugs::Column::EntryId.eq(entry_id))
                .filter(content_old_slugs::Column::Slug.is_in(&self.removed))
                .exec(db)
                .await?;
        }
        for slug in &self.added {
            content_old_slugs::ActiveModel {
                collection: Set(collection.to_string()),
                slug: Set(slug.clone()),
                entry_id: Set(entry_id.to_string()),
                created_at: Set(now.into()),
            }
            .insert(db)
            .await?;
        }
        Ok(())
    }
}

fn decode_record<T>(
    model: content_entries::Model,
    attached: Attached,
    languages: &ContentLanguages,
) -> Result<ContentRecord<T>, ContentError>
where
    T: ContentFields,
{
    let fields: T = serde_json::from_value(model.fields.clone())?;
    let mut states = vec![LanguageStatus {
        locale: languages.default.clone(),
        state: source_state(&model.title, &fields)?,
    }];
    for language in &languages.others {
        if language.code == languages.default {
            continue;
        }
        let state = match attached.translation(&language.code) {
            Some(translation) => translation_state::<T>(&model, translation)?,
            None => LanguageState::Missing,
        };
        states.push(LanguageStatus {
            locale: language.code.clone(),
            state,
        });
    }
    let first_published_at = first_published_at(&model).map(|time| time.to_rfc3339());
    Ok(ContentRecord {
        content_edit: content_edit(&model),
        slug_edit: slug_edit(&model),
        media_edit: media_edit(&model),
        source_revision: source_revision(&model),
        id: model.id,
        collection: model.collection,
        title: model.title,
        slug: model.slug,
        old_slugs: attached.old_slugs,
        status: ContentStatus::from_str(&model.status)?,
        updated_by: model.updated_by.unwrap_or_else(|| model.author.clone()),
        author: model.author,
        fields,
        created_at: model.created_at.to_rfc3339(),
        updated_at: model.updated_at.to_rfc3339(),
        published_at: model.published_at.map(|value| value.to_rfc3339()),
        first_published_at,
        first_published_by: model.first_published_by,
        languages: states,
    })
}

fn normalize_title(value: &str) -> Result<String, ContentError> {
    let value = value.trim();
    if value.chars().count() > 200 {
        return Err(ContentError::Invalid(
            "title must be at most 200 characters".to_string(),
        ));
    }
    Ok(value.to_string())
}

pub fn normalize_slug(value: &str) -> Result<String, ContentError> {
    let mut slug = String::new();
    let mut separator = false;
    for byte in value.trim().bytes() {
        let byte = byte.to_ascii_lowercase();
        if byte.is_ascii_lowercase() || byte.is_ascii_digit() {
            if separator && !slug.is_empty() {
                slug.push('-');
            }
            separator = false;
            slug.push(char::from(byte));
        } else if matches!(byte, b'-' | b'_' | b' ' | b'\t') {
            separator = true;
        } else {
            return Err(ContentError::Invalid(
                "slug may contain only ASCII letters, numbers, spaces, underscores, and hyphens"
                    .to_string(),
            ));
        }
    }
    if slug.is_empty() {
        return Err(ContentError::Invalid("slug must not be empty".to_string()));
    }
    if slug.len() > 100 {
        return Err(ContentError::Invalid(
            "slug must be at most 100 characters".to_string(),
        ));
    }
    Ok(slug)
}

/// A normalized slug with a number, such as `about-2`, that is not too long either.
pub fn numbered_slug(slug: &str, number: u32) -> String {
    let end = format!("-{number}");
    let kept = slug.len().min(100 - end.len());
    format!("{}{end}", slug[..kept].trim_end_matches('-'))
}

/// An ID that nobody can guess, such as entries have.
pub fn random_id() -> String {
    rand::random::<[u8; 16]>()
        .iter()
        .fold(String::with_capacity(32), |mut value, byte| {
            use std::fmt::Write;
            write!(value, "{byte:02x}").expect("writing to a String cannot fail");
            value
        })
}

/// Stable JSON shape consumed by audit and the search index. Webhooks send only
/// the public part of it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentSnapshot {
    pub id: String,
    pub collection: String,
    pub title: String,
    pub slug: String,
    pub status: ContentStatus,
    pub author: String,
    pub fields: Value,
    pub created_at: String,
    pub updated_at: String,
    pub published_at: Option<String>,
    /// For content that a plugin has its own API for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<OwnContentState>,
}

/// What only the plugin knows about an entry of its own content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnContentState {
    /// Whether visitors could see it until now.
    pub seen_before: bool,
    /// Whether they can from now on.
    pub seen: bool,
    /// What the public API finds it by, instead of its slug.
    pub address: Map<String, Value>,
}

impl ContentSnapshot {
    fn from_record<T>(record: &ContentRecord<T>) -> Result<Self, serde_json::Error>
    where
        T: Serialize,
    {
        Ok(Self {
            id: record.id.clone(),
            collection: record.collection.clone(),
            title: record.title.clone(),
            slug: record.slug.clone(),
            status: record.status,
            author: record.author.clone(),
            fields: serde_json::to_value(&record.fields)?,
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
            published_at: record.published_at.clone(),
            own: None,
        })
    }
}

impl TryFrom<content_entries::Model> for ContentSnapshot {
    type Error = ContentError;

    fn try_from(model: content_entries::Model) -> Result<Self, ContentError> {
        Ok(Self {
            id: model.id,
            collection: model.collection,
            title: model.title,
            slug: model.slug,
            status: ContentStatus::from_str(&model.status)?,
            author: model.author,
            fields: model.fields,
            created_at: model.created_at.to_rfc3339(),
            updated_at: model.updated_at.to_rfc3339(),
            published_at: model.published_at.map(|value| value.to_rfc3339()),
            own: None,
        })
    }
}

macro_rules! content_event {
    ($type_name:ident, $event_name:expr) => {
        #[derive(Clone, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct $type_name {
            pub actor: String,
            pub content: ContentSnapshot,
        }

        impl Event for $type_name {
            const NAME: &'static str = $event_name;
            const AUDIT: bool = true;

            fn actor(&self) -> Option<String> {
                Some(self.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                Some(self.content.title.clone())
            }
        }
    };
}

content_event!(ContentCreated, CONTENT_CREATED_EVENT);
content_event!(ContentUpdated, CONTENT_UPDATED_EVENT);
content_event!(ContentPublished, CONTENT_PUBLISHED_EVENT);
content_event!(ContentUnpublished, CONTENT_UNPUBLISHED_EVENT);
content_event!(ContentDeleted, CONTENT_DELETED_EVENT);
content_event!(ContentRestored, CONTENT_RESTORED_EVENT);

/// An entry shows other texts since the languages of the site have changed. Nobody
/// edited it, so the activity log only has the change of the settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContentLanguagesChanged {
    pub content: ContentSnapshot,
}

impl Event for ContentLanguagesChanged {
    const NAME: &'static str = CONTENT_LANGUAGES_CHANGED_EVENT;
}

/// Visitors can see an entry of [`OwnContent`](crate::OwnContent) since now, or no
/// longer, or in another place, although nobody has changed what it says. The snapshot
/// has `own`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContentSeenChanged {
    pub content: ContentSnapshot,
}

impl Event for ContentSeenChanged {
    const NAME: &'static str = CONTENT_SEEN_CHANGED_EVENT;
}

/// Someone saved an entry in one of the other languages.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentTranslationSaved {
    pub actor: String,
    pub content_id: String,
    pub collection: String,
    pub locale: String,
    pub title: String,
    pub complete: bool,
    /// The entry in the default language, if the change shows on the site: the
    /// translation is public now, or was until now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<ContentSnapshot>,
}

impl Event for ContentTranslationSaved {
    const NAME: &'static str = CONTENT_TRANSLATION_SAVED_EVENT;
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.title.clone())
    }
}

/// An entry started or stopped answering to slugs it had before.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentOldSlugsChanged {
    pub actor: String,
    pub content_id: String,
    pub collection: String,
    pub title: String,
    pub slug: String,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

impl Event for ContentOldSlugsChanged {
    const NAME: &'static str = CONTENT_OLD_SLUGS_CHANGED_EVENT;
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.title.clone())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("content is invalid: {0}")]
    Invalid(String),
    #[error("content entry was not found")]
    NotFound,
    #[error("content entry was deleted by `{by}` at {at}")]
    Deleted {
        by: String,
        at: String,
        /// Whether it is still in the trash.
        restorable: bool,
    },
    /// Carries the edits that the caller had not seen.
    #[error("content was changed by someone else in the meantime")]
    Conflict(Vec<ContentConflict>),
    #[error("slug `{0}` is already used by this collection")]
    DuplicateSlug(String),
    #[error("slug `{slug}` used to belong to `{title}` and still leads there")]
    OldSlug { slug: String, title: String },
    /// Carries the JSON names of the texts that are still empty.
    #[error("content is incomplete: {}", .0.join(", "))]
    Incomplete(Vec<String>),
    /// The new default language is not finished everywhere.
    #[error("{entries} entries and {in_trash} in the trash are not finished in the new default language")]
    DefaultLanguageIncomplete { entries: u64, in_trash: u64 },
    #[error("`{0}` is not one of the other languages of this site")]
    UnknownLanguage(String),
    /// Carries the slug that the entry has now.
    #[error("content entry moved to `{0}`")]
    Moved(String),
    #[error("persisted content has unknown status `{0}`")]
    InvalidStoredStatus(String),
    #[error(transparent)]
    Serialize(#[from] serde_json::Error),
    #[error(transparent)]
    Database(#[from] sea_orm::DbErr),
    #[error(transparent)]
    Event(#[from] crate::EventError),
}

#[cfg(test)]
mod tests {
    use sea_orm::{Database, EntityTrait, PaginatorTrait};

    use super::*;
    use crate::{migrate_core, models::events};

    #[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
    struct TestFields {
        body: String,
    }

    impl ContentFields for TestFields {
        fn validate(&self) -> Result<(), String> {
            if self.body.trim().is_empty() {
                return Err("body must not be empty".to_string());
            }
            Ok(())
        }
    }

    async fn repository() -> (ContentRepository<TestFields>, EventBus) {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
        (ContentRepository::new(db, "articles"), events)
    }

    #[test]
    fn collection_registration_is_bound_to_the_plugin_namespace() {
        let registration = ContentCollectionRegistration::new::<TestFields>(
            "articles",
            "Articles",
            30,
            serde_json::to_value(vespera::schema!(TestFields)).unwrap(),
        )
        .for_plugin("content", "/api/content");

        assert_eq!(registration.api_path(), "/api/content/articles");
        assert_eq!(registration.page_path(), "/content/articles");
        assert_eq!(
            registration.public_api_path(),
            "/api/content/articles/published"
        );
        assert_eq!(registration.export_info().default_value["body"], "");
    }

    #[test]
    #[should_panic(expected = "lowercase kebab-case")]
    fn invalid_collection_names_fail_registration() {
        ContentCollectionRegistration::new::<TestFields>(
            "Bad/Articles",
            "Articles",
            30,
            serde_json::json!({}),
        );
    }

    #[test]
    fn slugs_are_canonical_and_path_free() {
        assert_eq!(normalize_slug("  Hello_world  ").unwrap(), "hello-world");
        assert!(normalize_slug("../../secret").is_err());
        assert!(normalize_slug("한글").is_err());
    }

    #[tokio::test]
    async fn draft_publish_update_unpublish_and_delete_share_one_generic() {
        let (repository, events) = repository().await;
        let created = repository
            .create(
                &events,
                "admin",
                NewContent {
                    title: "First article".to_string(),
                    slug: "First Article".to_string(),
                    fields: TestFields {
                        body: "Draft body".to_string(),
                    },
                },
            )
            .await
            .unwrap();
        assert_eq!(created.status, ContentStatus::Draft);
        assert_eq!(created.slug, "first-article");
        assert!(repository.published(&created.slug, None).await.is_err());

        let published = repository
            .publish(&events, "publisher", &created.id)
            .await
            .unwrap();
        assert_eq!(published.status, ContentStatus::Published);
        assert!(published.published_at.is_some());
        assert_eq!(
            repository.published("first-article", None).await.unwrap().record.id,
            created.id
        );

        let updated = repository
            .update(
                &events,
                "editor",
                &created.id,
                ContentPatch {
                    fields_to_save: FieldsToSave::All,
                    base: ContentBase::default(),
                    title: Some("Renamed".to_string()),
                    slug: Some("renamed".to_string()),
                    remember_old_slug: false,
                    old_slugs: None,
                    fields: Some(TestFields {
                        body: "Published body".to_string(),
                    }),
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.fields.body, "Published body");
        assert_eq!(repository.list(ContentQuery { page_size: 1, ..ContentQuery::default() }).await.unwrap().total, 1);

        let draft = repository
            .unpublish(&events, "editor", &created.id)
            .await
            .unwrap();
        assert_eq!(draft.status, ContentStatus::Draft);
        assert!(repository.published("renamed", None).await.is_err());

        repository
            .delete(&events, Trash::Kept, "admin", &created.id)
            .await
            .unwrap();
        assert!(repository.get(&created.id).await.is_err());
        assert_eq!(
            events::Entity::find().count(&repository.db).await.unwrap(),
            5
        );
    }

    #[tokio::test]
    async fn invalid_fields_and_duplicate_slugs_are_refused() {
        let (repository, events) = repository().await;
        let invalid = repository
            .create(
                &events,
                "admin",
                NewContent {
                    title: "Invalid".to_string(),
                    slug: "invalid".to_string(),
                    fields: TestFields::default(),
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(invalid, ContentError::Invalid(_)));

        repository
            .create(
                &events,
                "admin",
                NewContent {
                    title: "One".to_string(),
                    slug: "same".to_string(),
                    fields: TestFields {
                        body: "body".to_string(),
                    },
                },
            )
            .await
            .unwrap();
        let duplicate = repository
            .create(
                &events,
                "admin",
                NewContent {
                    title: "Two".to_string(),
                    slug: "same".to_string(),
                    fields: TestFields {
                        body: "body".to_string(),
                    },
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(duplicate, ContentError::DuplicateSlug(_)));
    }

    async fn article(
        repository: &ContentRepository<TestFields>,
        events: &EventBus,
        slug: &str,
    ) -> Result<ContentRecord<TestFields>, ContentError> {
        let input = NewContent {
            title: format!("About {slug}"),
            slug: slug.to_string(),
            fields: TestFields {
                body: "body".to_string(),
            },
        };
        let created = repository.create(events, "admin", input).await?;
        repository.publish(events, "admin", &created.id).await
    }

    async fn rename(
        repository: &ContentRepository<TestFields>,
        events: &EventBus,
        id: &str,
        slug: &str,
    ) -> Result<ContentRecord<TestFields>, ContentError> {
        let patch = ContentPatch {
            fields_to_save: FieldsToSave::All,
            base: ContentBase::default(),
            title: None,
            slug: Some(slug.to_string()),
            remember_old_slug: true,
            old_slugs: None,
            fields: None,
        };
        repository.update(events, "editor", id, patch).await
    }

    async fn answer(repository: &ContentRepository<TestFields>, slug: &str) -> String {
        match repository.published(slug, None).await {
            Ok(found) => format!("found {}", found.record.slug),
            Err(ContentError::Moved(slug)) => format!("moved to {slug}"),
            Err(ContentError::NotFound) => "missing".to_string(),
            Err(error) => panic!("{error}"),
        }
    }

    fn slugs(old: &[OldSlug]) -> Vec<&str> {
        old.iter().map(|old| old.slug.as_str()).collect()
    }

    #[tokio::test]
    async fn old_slugs_lead_to_the_current_one() {
        let (repository, events) = repository().await;
        let id = article(&repository, &events, "a").await.unwrap().id;
        rename(&repository, &events, &id, "b").await.unwrap();
        let renamed = rename(&repository, &events, &id, "c").await.unwrap();
        assert_eq!(slugs(&renamed.old_slugs), ["a", "b"]);
        assert!(renamed.old_slugs[0].used_until <= renamed.old_slugs[1].used_until);
        assert_eq!(answer(&repository, "a").await, "moved to c");
        assert_eq!(answer(&repository, "b").await, "moved to c");
        assert_eq!(answer(&repository, "c").await, "found c");
        assert_eq!(answer(&repository, "d").await, "missing");

        let back = rename(&repository, &events, &id, "a").await.unwrap();
        assert_eq!(slugs(&back.old_slugs), ["b", "c"]);
        assert_eq!(answer(&repository, "a").await, "found a");
        assert_eq!(
            slugs(&repository.list(ContentQuery { page_size: 10, ..ContentQuery::default() }).await.unwrap().entries[0].old_slugs),
            ["b", "c"]
        );

        repository.unpublish(&events, "editor", &id).await.unwrap();
        assert_eq!(answer(&repository, "b").await, "missing");
    }

    #[tokio::test]
    async fn an_old_slug_stays_with_its_entry_until_it_is_let_go() {
        let (repository, events) = repository().await;
        let first = article(&repository, &events, "about").await.unwrap();
        rename(&repository, &events, &first.id, "company")
            .await
            .unwrap();
        let refused = article(&repository, &events, "about").await.unwrap_err();
        assert!(
            matches!(&refused, ContentError::OldSlug { title, .. } if title == "About about"),
            "{refused}"
        );

        let forget = ContentPatch {
            fields_to_save: FieldsToSave::All,
            base: ContentBase::default(),
            title: None,
            slug: None,
            remember_old_slug: false,
            old_slugs: Some(vec![]),
            fields: None,
        };
        let kept = repository
            .update(&events, "editor", &first.id, forget)
            .await
            .unwrap();
        assert!(kept.old_slugs.is_empty());
        assert_eq!(answer(&repository, "about").await, "missing");
        let second = article(&repository, &events, "about").await.unwrap();

        // The slugs of a deleted entry are free as well.
        rename(&repository, &events, &second.id, "history")
            .await
            .unwrap();
        repository
            .delete(&events, Trash::Kept, "admin", &second.id)
            .await
            .unwrap();
        article(&repository, &events, "about").await.unwrap();

        let changes = events::Entity::find()
            .filter(events::Column::Name.eq(CONTENT_OLD_SLUGS_CHANGED_EVENT))
            .all(&repository.db)
            .await
            .unwrap();
        assert_eq!(changes.len(), 3);
        assert!(changes.iter().all(|event| event.audit));
        assert_eq!(changes[0].payload["added"], serde_json::json!(["about"]));
        assert_eq!(changes[1].payload["removed"], serde_json::json!(["about"]));
    }

    #[tokio::test]
    async fn a_slug_is_only_remembered_on_request() {
        let (repository, events) = repository().await;
        let entry = article(&repository, &events, "typo").await.unwrap();
        let patch = ContentPatch {
            fields_to_save: FieldsToSave::All,
            base: ContentBase::default(),
            title: None,
            slug: Some("right".to_string()),
            remember_old_slug: false,
            old_slugs: None,
            fields: None,
        };
        repository
            .update(&events, "editor", &entry.id, patch)
            .await
            .unwrap();
        assert_eq!(answer(&repository, "typo").await, "missing");
    }
}
