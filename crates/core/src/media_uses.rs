//! Where content refers to a file of the media library.

use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, DbErr, EntityTrait, FromQueryResult, QueryFilter,
    QueryOrder, QuerySelect, QueryTrait,
};
use serde::Serialize;
use vespera::Schema;

use crate::{
    contains,
    models::{content_entries, content_translations},
};

/// An entry that refers to a file in any of its languages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema, FromQueryResult)]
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
    content_entries::Entity::find()
        .select_only()
        .columns([
            content_entries::Column::Collection,
            content_entries::Column::Id,
            content_entries::Column::Title,
        ])
        .filter(
            Condition::any()
                .add(contains(content_entries::Column::Fields, reference))
                .add(content_entries::Column::Id.in_subquery(translated)),
        )
        .order_by_asc(content_entries::Column::Collection)
        .order_by_asc(content_entries::Column::Title)
        .into_model()
        .all(db)
        .await
}
