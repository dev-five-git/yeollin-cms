//! Conditions for plugins that list their [`OwnContent`](crate::OwnContent) by what they
//! keep about it, to use in [`ContentQuery`](crate::ContentQuery).

use chrono::{DateTime, Utc};
use sea_orm::{
    prelude::DateTimeWithTimeZone,
    sea_query::{SelectStatement, SimpleExpr},
    ColumnTrait, Condition, EntityTrait, QueryFilter, QuerySelect, QueryTrait,
};

use crate::{
    contains,
    models::{content_entries::Column, content_translations},
};

/// Entries whose ID is one of those that `ids` selects.
pub fn entry_in(ids: SelectStatement) -> SimpleExpr {
    Column::Id.in_subquery(ids)
}

/// Entries with the text in the title, for content whose slug nobody sees.
pub fn entry_title_contains(text: &str) -> SimpleExpr {
    contains(Column::Title, text)
}

/// Entries that visitors could see at some time, or those that nobody ever could.
pub fn entry_was_published(was: bool) -> SimpleExpr {
    let times = [Column::FirstPublishedAt, Column::PublishedAt];
    match was {
        true => times.into_iter().fold(Condition::any(), |any, time| any.add(time.is_not_null())),
        false => times.into_iter().fold(Condition::all(), |all, time| all.add(time.is_null())),
    }
    .into()
}

/// Published entries whose time has come, or those that are still planned.
pub fn entry_published_by(now: DateTime<Utc>, has_come: bool) -> SimpleExpr {
    let now = DateTimeWithTimeZone::from(now);
    match has_come {
        true => Column::PublishedAt.lte(now),
        false => Column::PublishedAt.gt(now),
    }
}

/// Entries with a finished translation into the language.
pub fn entry_translated_into(locale: &str) -> SimpleExpr {
    let translated = content_translations::Entity::find()
        .select_only()
        .column(content_translations::Column::EntryId)
        .filter(content_translations::Column::Locale.eq(locale))
        .filter(content_translations::Column::Complete.eq(true));
    Column::Id.in_subquery(translated.into_query())
}
