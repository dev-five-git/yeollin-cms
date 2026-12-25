//! A second version of an entry, which people work on while visitors still see the first.
//!
//! A copy is a draft in a collection of its own, such as `posts.copy`. Its slug is the ID
//! of the entry, so there is at most one. Nothing lists, counts, or finds copies, and they
//! may be unfinished in every language.

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseTransaction, EntityTrait,
    IntoActiveModel, QueryFilter, Set,
};

use crate::{
    content::{random_id, source_revision},
    language_change::load,
    models::{content_entries, content_translations},
    ContentError, ContentStatus,
};

pub(crate) const COPY_SUFFIX: &str = ".copy";

/// The collection whose entries have their copies in this one.
pub(crate) fn copied_collection(collection: &str) -> Option<&str> {
    collection.strip_suffix(COPY_SUFFIX)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentCopy {
    /// What [`ContentRepository::of_copies`](crate::ContentRepository::of_copies) finds it by.
    pub id: String,
    /// ID of the entry that it is a copy of.
    pub of: String,
    /// Last edit.
    pub updated_at: String,
    /// Username. Nothing for entries from before this was kept.
    pub updated_by: Option<String>,
}

impl From<content_entries::Model> for ContentCopy {
    fn from(copy: content_entries::Model) -> Self {
        Self {
            id: copy.id,
            of: copy.slug,
            updated_at: copy.updated_at.to_rfc3339(),
            updated_by: copy.updated_by,
        }
    }
}

/// Copies of those entries of a collection that have one.
pub async fn find_copies(
    db: &impl ConnectionTrait,
    collection: &str,
    entries: &[String],
) -> Result<Vec<ContentCopy>, ContentError> {
    let found = content_entries::Entity::find()
        .filter(content_entries::Column::Collection.eq(format!("{collection}{COPY_SUFFIX}")))
        .filter(content_entries::Column::Slug.is_in(entries))
        .all(db)
        .await?;
    Ok(found.into_iter().map(ContentCopy::from).collect())
}

/// Copy an entry in every language. Fails with [`ContentError::DuplicateSlug`] if it has a
/// copy already.
pub async fn copy_entry(
    db: &DatabaseTransaction,
    entry: &str,
) -> Result<ContentCopy, ContentError> {
    let (entry, translations) = read(db, entry).await?;
    let collection = format!("{}{COPY_SUFFIX}", entry.collection);
    if !find_copies(db, &entry.collection, std::slice::from_ref(&entry.id)).await?.is_empty() {
        return Err(ContentError::DuplicateSlug(entry.id));
    }
    let id = random_id();
    let copy = content_entries::Model {
        id: id.clone(),
        collection,
        slug: entry.id.clone(),
        status: ContentStatus::Draft.as_str().to_string(),
        published_at: None,
        ..entry
    };
    let copy = copy.into_active_model().reset_all().insert(db).await?;
    move_translations(db, translations, &id).await?;
    Ok(copy.into())
}

/// Let the entry say what its copy does, in every language, and forget the copy. Whether
/// visitors may see it like that is up to whoever calls this.
pub async fn take_over_copy(db: &DatabaseTransaction, copy: &str) -> Result<(), ContentError> {
    let (copy, translations) = read(db, copy).await?;
    let (entry, _) = read(db, &copy.slug).await?;
    let id = entry.id.clone();
    forget(db, &copy.id).await?;
    content_translations::Entity::delete_many()
        .filter(content_translations::Column::EntryId.eq(&id))
        .exec(db)
        .await?;
    // The numbers of edits go on where the entry had them when it was copied.
    let entry = content_entries::Model {
        title: copy.title,
        fields: copy.fields,
        updated_at: copy.updated_at,
        updated_by: copy.updated_by,
        text_revision: copy.text_revision,
        text_changed_at: copy.text_changed_at,
        media_revision: copy.media_revision,
        media_changed_at: copy.media_changed_at,
        content_edit: copy.content_edit,
        content_edited_at: copy.content_edited_at,
        content_edited_by: copy.content_edited_by,
        media_edit: copy.media_edit,
        media_edited_at: copy.media_edited_at,
        media_edited_by: copy.media_edited_by,
        ..entry
    };
    entry.into_active_model().reset_all().update(db).await?;
    move_translations(db, translations, &id).await
}

/// Forget what was changed in a copy.
pub async fn drop_copy(db: &DatabaseTransaction, copy: &str) -> Result<(), ContentError> {
    let (copy, _) = read(db, copy).await?;
    forget(db, &copy.id).await
}

/// Keep an entry only for the record, such as an old version of something. It has the same
/// ID among the copies from then on: nothing lists it, and it need not be finished when
/// the site gets another default language. What it says stays in every language, and so
/// do its images.
pub async fn retire_entry(db: &DatabaseTransaction, entry: &str) -> Result<(), ContentError> {
    let (entry, _) = read(db, entry).await?;
    let collection = format!("{}{COPY_SUFFIX}", entry.collection);
    let slug = entry.id.clone();
    let mut active = entry.into_active_model();
    active.collection = Set(collection);
    active.slug = Set(slug);
    active.update(db).await?;
    Ok(())
}

/// Give an entry the translations of another one that says the same in the default
/// language. Those that were older than that still are. If someone names the finished ones,
/// nobody has declared the others complete yet.
pub async fn copy_translations(
    db: &DatabaseTransaction,
    from: &str,
    to: &str,
    finished: Option<&[String]>,
) -> Result<(), ContentError> {
    let (source, translations) = read(db, from).await?;
    let (entry, _) = read(db, to).await?;
    let (old, now) = (source_revision(&source), source_revision(&entry));
    let translations = translations
        .into_iter()
        .map(|translation| content_translations::Model {
            source_revision: if translation.source_revision < old { now - 1 } else { now },
            complete: translation.complete
                && finished.is_none_or(|finished| finished.contains(&translation.locale)),
            ..translation
        })
        .collect();
    move_translations(db, translations, to).await
}

/// Call an entry something else whose title only tells administrators what it is. No
/// translation is older for it, and nobody's edit is in the way.
pub async fn rename_entry(
    db: &DatabaseTransaction,
    entry: &str,
    title: &str,
) -> Result<(), ContentError> {
    let (entry, translations) = read(db, entry).await?;
    let mut active = entry.into_active_model();
    active.title = Set(title.to_string());
    active.updated_at = Set(chrono::Utc::now().into());
    active.update(db).await?;
    for translation in translations {
        let mut active = translation.into_active_model();
        active.title = Set(title.to_string());
        active.update(db).await?;
    }
    Ok(())
}

type Entry = (content_entries::Model, Vec<content_translations::Model>);

async fn read(db: &DatabaseTransaction, id: &str) -> Result<Entry, ContentError> {
    load(db, &[id.to_string()]).await?.pop().ok_or(ContentError::NotFound)
}

async fn move_translations(
    db: &DatabaseTransaction,
    translations: Vec<content_translations::Model>,
    entry: &str,
) -> Result<(), ContentError> {
    for translation in translations {
        let translation = content_translations::Model {
            entry_id: entry.to_string(),
            ..translation
        };
        translation.into_active_model().reset_all().insert(db).await?;
    }
    Ok(())
}

async fn forget(db: &DatabaseTransaction, id: &str) -> Result<(), ContentError> {
    content_translations::Entity::delete_many()
        .filter(content_translations::Column::EntryId.eq(id))
        .exec(db)
        .await?;
    content_entries::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}
