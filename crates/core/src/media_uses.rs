//! Where content refers to a file of the media library.

use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, QueryTrait,
};
use serde::Serialize;
use vespera::Schema;

use crate::{
    contains,
    content_copies::copied_collection,
    models::{content_entries, content_translations},
};

/// An entry that refers to a file in any of its languages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MediaUse {
    pub collection: String,
    pub id: String,
    /// In the default language. Empty for a draft without one.
    pub title: String,
}

/// Every entry with the reference, such as `media:0123…`, in one of its fields.
pub async fn media_uses(
    db: &impl ConnectionTrait,
    reference: &str,
) -> Result<Vec<MediaUse>, DbErr> {
    let translated = content_translations::Entity::find()
        .select_only()
        .column(content_translations::Column::EntryId)
        .filter(contains(content_translations::Column::Fields, reference))
        .into_query();
    let found: Vec<(String, String, String, String)> = content_entries::Entity::find()
        .select_only()
        .columns([
            content_entries::Column::Collection,
            content_entries::Column::Id,
            content_entries::Column::Slug,
            content_entries::Column::Title,
        ])
        .filter(
            Condition::any()
                .add(contains(content_entries::Column::Fields, reference))
                .add(content_entries::Column::Id.in_subquery(translated)),
        )
        .order_by_asc(content_entries::Column::Collection)
        .order_by_asc(content_entries::Column::Title)
        .into_tuple()
        .all(db)
        .await?;
    let mut uses: Vec<MediaUse> = vec![];
    for (collection, id, slug, title) in found {
        // People know the entry, not the copy of it that they work on.
        let (collection, id) = match copied_collection(&collection) {
            Some(copied) => (copied.to_string(), slug),
            None => (collection, id),
        };
        if uses.iter().all(|known| known.id != id) {
            uses.push(MediaUse { collection, id, title });
        }
    }
    Ok(uses)
}
