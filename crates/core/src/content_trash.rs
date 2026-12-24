//! Content entries on their way into the trash and back.

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseTransaction, DbErr, EntityTrait,
    IntoActiveModel, ModelTrait, PaginatorTrait, QueryFilter, Select,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    content::{ensure_slug_available, first_published_at},
    content_copies::{copied_collection, COPY_SUFFIX},
    language_change::relocate,
    models::{content_deletions, content_entries, content_old_slugs, content_translations, trash},
    normalize_slug, numbered_slug, ContentCollections, ContentError, ContentLanguages, ContentRestored, ContentStatus, Discarded,
    EventTransaction, Trash,
};

/// Sets collections apart from the kinds that plugins name themselves.
const KIND_PREFIX: &str = "content.";

/// What the trash calls the entries of a collection.
pub fn content_trash_kind(collection: &str) -> String {
    format!("{KIND_PREFIX}{collection}")
}

/// Everything that belongs to an entry.
///
/// Items wait here for up to 30 days, so an upgrade may find what the version
/// before it has written. A new column of these tables must have a default here.
#[derive(Serialize, Deserialize)]
struct EntryInTrash {
    /// Language of the entry itself, which was the default one.
    locale: String,
    entry: content_entries::Model,
    old_slugs: Vec<content_old_slugs::Model>,
    translations: Vec<content_translations::Model>,
    /// What a plugin keeps about its own content.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    own: Value,
}

/// What [`ContentRepository::delete_in`](crate::ContentRepository::delete_in) got as
/// `own`. Null if it was nothing.
pub fn own_part_in_trash(item: &Discarded) -> Value {
    item.data["own"].clone()
}

/// Move an entry into the trash. Others may use its slugs from now on.
pub(crate) async fn discard_entry(
    db: &impl ConnectionTrait,
    trash: Trash,
    actor: &str,
    entry: content_entries::Model,
    own: Value,
    parent: Option<String>,
) -> Result<(), ContentError> {
    let old_slugs = content_old_slugs::Entity::find()
        .filter(content_old_slugs::Column::EntryId.eq(&entry.id))
        .all(db)
        .await?;
    let translations = content_translations::Entity::find()
        .filter(content_translations::Column::EntryId.eq(&entry.id))
        .all(db)
        .await?;
    content_old_slugs::Entity::delete_many()
        .filter(content_old_slugs::Column::EntryId.eq(&entry.id))
        .exec(db)
        .await?;
    content_translations::Entity::delete_many()
        .filter(content_translations::Column::EntryId.eq(&entry.id))
        .exec(db)
        .await?;
    entry.clone().delete(db).await?;
    let item = Discarded {
        id: entry.id.clone(),
        kind: content_trash_kind(&entry.collection),
        name: entry.title.clone(),
        storage: None,
        size_bytes: 0,
        data: serde_json::to_value(EntryInTrash {
            locale: ContentLanguages::load(db).await?.default,
            entry,
            old_slugs,
            translations,
            own,
        })?,
        parent,
    };
    trash.discard(db, actor, item).await?;
    Ok(())
}

/// Write an entry back as a draft, under another `slug` if someone chose one.
///
/// Old slugs that lead to another entry by now stay with that one. Fails with
/// [`ContentError::DuplicateSlug`] or [`ContentError::OldSlug`] if the slug of the
/// entry itself is taken.
pub async fn restore_content(
    transaction: &mut EventTransaction,
    collections: &ContentCollections,
    actor: &str,
    item: &Discarded,
    slug: Option<&str>,
) -> Result<(), ContentError> {
    let db = transaction.connection();
    let mut found = unpack(db, collections, item, slug).await?;
    let entry = &mut found.entry;
    entry.first_published_at = first_published_at(entry);
    entry.status = ContentStatus::Draft.as_str().to_string();
    entry.published_at = None;
    entry.updated_at = chrono::Utc::now().into();
    entry.updated_by = Some(actor.to_string());
    let entry = write_back(db, found).await?;
    transaction
        .emit(&ContentRestored {
            actor: actor.to_string(),
            content: entry.try_into()?,
        })
        .await?;
    Ok(())
}

/// Write an entry back that came into the trash as a part of something else, just as it
/// was. Whoever brings that back tells others.
pub async fn restore_content_part(
    db: &DatabaseTransaction,
    collections: &ContentCollections,
    part: &Discarded,
) -> Result<(), ContentError> {
    let found = unpack(db, collections, part, None).await?;
    write_back(db, found).await?;
    Ok(())
}

/// An entry of the trash, in the languages that the site has now.
async fn unpack(
    db: &DatabaseTransaction,
    collections: &ContentCollections,
    item: &Discarded,
    slug: Option<&str>,
) -> Result<EntryInTrash, ContentError> {
    let mut found: EntryInTrash = serde_json::from_value(item.data.clone())?;
    let entry = &mut found.entry;
    if let Some(slug) = slug {
        entry.slug = normalize_slug(slug)?;
    }
    ensure_slug_available(db, &entry.collection, &entry.slug, None).await?;
    // The site may have another default language by now.
    let default = ContentLanguages::load(db).await?.default;
    if found.locale != default {
        let collection = copied_collection(&entry.collection).unwrap_or(&entry.collection);
        let shape = collections.get(collection).ok_or(ContentError::NotFound)?;
        relocate(shape, entry, &mut found.translations, &found.locale, &default)?;
    }
    Ok(found)
}

async fn write_back(
    db: &DatabaseTransaction,
    EntryInTrash { entry, old_slugs, translations, .. }: EntryInTrash,
) -> Result<content_entries::Model, ContentError> {
    content_deletions::Entity::delete_by_id(&entry.id).exec(db).await?;
    let entry = entry.into_active_model().reset_all().insert(db).await?;
    for translation in translations {
        translation.into_active_model().reset_all().insert(db).await?;
    }
    for old in old_slugs {
        match ensure_slug_available(db, &old.collection, &old.slug, None).await {
            Ok(()) => {
                old.into_active_model().reset_all().insert(db).await?;
            }
            Err(ContentError::DuplicateSlug(_) | ContentError::OldSlug { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(entry)
}

/// The slug of an item with the first number that nobody uses, such as `about-2`.
pub async fn suggest_slug(
    transaction: &EventTransaction,
    item: &Discarded,
) -> Result<String, ContentError> {
    let EntryInTrash { entry, .. } = serde_json::from_value(item.data.clone())?;
    for number in 2.. {
        let slug = numbered_slug(&entry.slug, number);
        match ensure_slug_available(transaction.connection(), &entry.collection, &slug, None).await
        {
            Ok(()) => return Ok(slug),
            Err(ContentError::DuplicateSlug(_) | ContentError::OldSlug { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    unreachable!("there are more numbers than entries")
}

/// Without copies, which may be unfinished in every language.
fn in_trash() -> Select<trash::Entity> {
    trash::Entity::find()
        .filter(trash::Column::Kind.starts_with(KIND_PREFIX))
        .filter(trash::Column::Kind.not_like(format!("%{COPY_SUFFIX}")))
}

/// How many entries wait in the trash, whatever their collection.
pub async fn count_content_in_trash(db: &impl ConnectionTrait) -> Result<u64, DbErr> {
    in_trash().count(db).await
}

/// Every entry in the trash with its translations, and the language that was the
/// default one then.
pub(crate) async fn entries_in_trash(
    db: &impl ConnectionTrait,
) -> Result<Vec<(String, content_entries::Model, Vec<content_translations::Model>)>, ContentError> {
    in_trash()
        .all(db)
        .await?
        .into_iter()
        .map(|item| {
            let EntryInTrash { locale, entry, translations, .. } = serde_json::from_value(item.data)?;
            Ok((locale, entry, translations))
        })
        .collect()
}
