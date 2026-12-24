//! When visitors can see a post, and telling others when that changes.

use std::{future::Future, pin::Pin, time::Duration};

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use sea_orm::{
    prelude::DateTimeWithTimeZone, ColumnTrait, ConnectionTrait, DatabaseTransaction, EntityTrait,
    QueryFilter, Statement, Value,
};
use serde::{Deserialize, Serialize};
use site::SiteSettings;
use vespera::Schema;
use yeollin_plugin::{
    days::{today, zone_named},
    yeollin_core::{ContentSeenChanged, OwnContentState},
    ContentError, ContentRecord, ContentRepository, ContentStatus, EventTransaction, JobContext,
    PluginError, PluginResult, SettingsStore,
};

use crate::{
    models::{boards, posts},
    post::{address, repository, Post, PostFields},
    review::ReviewState,
};

/// Between two looks at the posts. Planned ones are told at most this much later.
pub(crate) const PAUSE: Duration = Duration::from_secs(10);

/// Of a post, joined with its board and its entry. Needs the time and the day.
pub(crate) const VISIBLE: &str = "(board.public AND entry.status = 'published'
    AND entry.published_at <= ? AND (post.ends_on IS NULL OR post.ends_on >= ?))";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum PostStatus {
    Draft,
    /// It will be published at `publishedAt`.
    Scheduled,
    Published,
    /// It was published, and its last day is over.
    Ended,
    /// It was published before.
    Unpublished,
    /// Somebody has to approve it before visitors see it.
    InReview,
    /// Somebody has sent it back.
    Rejected,
}

/// Now, as the site sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    pub now: DateTime<Utc>,
    zone: Tz,
}

impl Clock {
    pub async fn read(db: &impl ConnectionTrait) -> PluginResult<Self> {
        let site = SettingsStore::read_persisted::<SiteSettings>(db, site::PLUGIN_NAME).await?;
        Ok(Self {
            now: Utc::now(),
            zone: zone_named(&site.time_zone),
        })
    }

    pub fn today(&self) -> NaiveDate {
        self.day_of(self.now)
    }

    pub fn day_of(&self, time: DateTime<Utc>) -> NaiveDate {
        today(time, self.zone)
    }

    /// A moment such as `2026-12-20T09:00:00+09:00`, or without an offset what clocks at
    /// the site show then.
    pub fn moment(&self, text: &str) -> Result<DateTime<Utc>, chrono::ParseError> {
        let Ok(local) = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M") else {
            return DateTime::parse_from_rfc3339(text).map(|time| time.to_utc());
        };
        // Clocks skip an hour in spring.
        let later = |quarters: i64| local + chrono::Duration::minutes(15 * quarters);
        let found = (0..=8).find_map(|more| self.zone.from_local_datetime(&later(more)).earliest());
        Ok(found.map_or_else(|| local.and_utc(), |time| time.to_utc()))
    }

    /// For [`VISIBLE`].
    pub fn values(&self) -> [Value; 2] {
        [DateTimeWithTimeZone::from(self.now).into(), self.today().into()]
    }

    pub fn status_of(&self, own: &posts::Model, record: &ContentRecord<PostFields>) -> PostStatus {
        if record.status == ContentStatus::Draft {
            return match ReviewState::of(own) {
                Some(ReviewState::Requested) => PostStatus::InReview,
                Some(ReviewState::Rejected) => PostStatus::Rejected,
                None if record.first_published_at.is_some() => PostStatus::Unpublished,
                None => PostStatus::Draft,
            };
        }
        let starts = record.published_at.as_deref().map(DateTime::parse_from_rfc3339);
        if starts.and_then(Result::ok).is_some_and(|starts| starts > self.now) {
            PostStatus::Scheduled
        } else if own.ends_on.is_some_and(|last| last < self.today()) {
            PostStatus::Ended
        } else {
            PostStatus::Published
        }
    }
}

/// Tell others of posts that visitors can see since the last time, or no longer: a
/// planned time has come, the last day is over, or someone has changed the board.
pub(crate) async fn tell_changes(
    transaction: &mut EventTransaction,
    repository: &ContentRepository<PostFields>,
    clock: &Clock,
) -> PluginResult<()> {
    for id in changed(transaction.connection(), clock).await? {
        let db = transaction.connection();
        let (mut post, record) = Post::open(db, repository, &id).await?;
        let seen = post.is_seen(clock.status_of(&post.own, &record));
        let content = post.tell(repository.snapshot(&record)?, seen);
        post.save(db).await?;
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    Ok(())
}

/// IDs of the entries of posts that others know something else about.
async fn changed(db: &impl ConnectionTrait, clock: &Clock) -> PluginResult<Vec<String>> {
    let sql = format!(
        "SELECT post.entry_id FROM boards_posts post
         JOIN boards_boards board ON board.id = post.board_id
         JOIN content_entries entry ON entry.id = post.entry_id
         WHERE post.seen <> COALESCE({VISIBLE}, FALSE)
         ORDER BY post.number"
    );
    let found = Statement::from_sql_and_values(db.get_database_backend(), sql, clock.values());
    let rows = db.query_all_raw(found).await?;
    Ok(rows
        .iter()
        .map(|row| row.try_get("", "entry_id"))
        .collect::<Result<_, _>>()?)
}

/// A post beside another one in its board.
pub(crate) struct Neighbor {
    pub entry: String,
    pub number: i32,
}

/// The posts that visitors see right before and right after another one, by the time when
/// they were published. Only those with a finished translation if there is a language.
pub(crate) async fn neighbors(
    db: &impl ConnectionTrait,
    clock: &Clock,
    post: &posts::Model,
    translated: Option<&str>,
) -> PluginResult<[Option<Neighbor>; 2]> {
    let translation = match translated {
        Some(_) => {
            "AND EXISTS (SELECT 1 FROM content_translations text
                 WHERE text.entry_id = entry.id AND text.locale = ? AND text.complete)"
        }
        None => "",
    };
    let mut found = [None, None];
    // Lists have posts of the same time in the order of their IDs.
    for (place, (than, by_time, by_id)) in
        [(("<", ">"), "DESC", "ASC"), ((">", "<"), "ASC", "DESC")].into_iter().enumerate()
    {
        let sql = format!(
            "SELECT entry.id, post.number FROM boards_posts post
             JOIN boards_boards board ON board.id = post.board_id
             JOIN content_entries entry ON entry.id = post.entry_id
             JOIN content_entries this ON this.id = ?
             WHERE post.board_id = ? AND {VISIBLE} {translation}
                 AND (entry.published_at {} this.published_at
                     OR (entry.published_at = this.published_at AND entry.id {} this.id))
             ORDER BY entry.published_at {by_time}, entry.id {by_id} LIMIT 1",
            than.0, than.1
        );
        let mut values: Vec<Value> = vec![post.entry_id.as_str().into(), post.board_id.as_str().into()];
        values.extend(clock.values());
        values.extend(translated.map(Value::from));
        let query = Statement::from_sql_and_values(db.get_database_backend(), sql, values);
        if let Some(row) = db.query_one_raw(query).await? {
            found[place] = Some(Neighbor {
                entry: row.try_get("", "id")?,
                number: row.try_get("", "number")?,
            });
        }
    }
    Ok(found)
}

/// Runs now and then, so that planned posts are told in time. After the server was
/// off, it tells what has changed in the meantime.
pub(crate) async fn watch(context: JobContext) -> anyhow::Result<()> {
    let failed = |error: PluginError| anyhow::anyhow!("{error:?}");
    let clock = Clock::read(&context.db).await.map_err(failed)?;
    if changed(&context.db, &clock).await.map_err(failed)?.is_empty() {
        return Ok(());
    }
    let mut transaction = context.events.begin().await?;
    let repository = repository(context.db, context.images);
    tell_changes(&mut transaction, &repository, &clock).await.map_err(failed)?;
    transaction.commit().await?;
    Ok(())
}

/// What webhooks need when the languages of the site change what a post says.
pub(crate) fn state<'a>(
    db: &'a DatabaseTransaction,
    id: &'a str,
) -> Pin<Box<dyn Future<Output = Result<Option<OwnContentState>, ContentError>> + Send + 'a>> {
    Box::pin(async move {
        let found = posts::Entity::find()
            .filter(posts::Column::EntryId.eq(id))
            .one(db)
            .await?;
        let Some(own) = found else { return Ok(None) };
        let board = boards::Entity::find_by_id(&own.board_id).one(db).await?;
        Ok(board.map(|board| OwnContentState {
            seen_before: own.seen,
            seen: own.seen,
            address: address(&board.slug, own.number),
        }))
    })
}
