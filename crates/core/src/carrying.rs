//! What has to outlive a restore.
//!
//! Going back to a backup must not take back who did what since then, or what was erased. The
//! database that was there before still has that, so it comes over from there.

use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, Duration, FixedOffset, Utc};
use sea_orm::{
    ActiveModelTrait, ActiveValue::NotSet, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr,
    EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, QuerySelect, Set, TransactionTrait,
};

use crate::models::{disposals, events};

/// SQLite takes only so many values in one statement.
const AT_ONCE: usize = 500;
/// The history adds to an entry for this long at most.
const GROWS_FOR: Duration = Duration::days(1);

/// The database that the site had until someone went back to a backup.
#[derive(Clone, Debug)]
pub struct Previous {
    pub db: DatabaseConnection,
    /// When the backup was made. Whatever is older is in there as well.
    pub since: DateTime<FixedOffset>,
    /// Whether this server has made the backup. If not, it knows nothing of what is in here.
    pub is_from_here: bool,
}

/// Bring the activity log over. Nobody hears of these events again.
pub async fn carry_activity(db: &DatabaseConnection, previous: &Previous) -> Result<(), DbErr> {
    let newer = events::Column::CreatedAt.gte(previous.since);
    let own = events::Entity::find().filter(newer.clone()).all(db).await?;
    // The backup may have some of the same moment, and the server may have begun with this
    // before.
    let known: HashSet<_> = own.iter().map(same_event).collect();
    let transaction = db.begin().await?;
    let mut last = 0;
    loop {
        // Nobody can get into the site meanwhile, so it must not begin at the first one again.
        let page = events::Entity::find()
            .filter(events::Column::Id.gt(last))
            .filter(events::Column::Audit.eq(true))
            .filter(newer.clone())
            .order_by_asc(events::Column::Id)
            .limit(AT_ONCE as u64)
            .all(&previous.db)
            .await?;
        let Some(end) = page.last() else { break };
        last = end.id;
        let left = page.into_iter().filter(|event| !known.contains(&same_event(event)));
        let rows: Vec<_> = left
            .map(|event| {
                let done = event.processed_at.unwrap_or_else(|| Utc::now().into());
                let mut row = event.into_active_model().reset_all();
                row.id = NotSet;
                row.processed_at = Set(Some(done));
                row
            })
            .collect();
        if !rows.is_empty() {
            events::Entity::insert_many(rows).exec_without_returning(&transaction).await?;
        }
    }
    transaction.commit().await
}

fn same_event(event: &events::Model) -> (i64, String, String) {
    let at = event.created_at.timestamp_micros();
    (at, event.name.clone(), event.payload.to_string())
}

/// Bring the history of what was erased over. Call it after plugins have erased it again, which
/// is no news.
pub async fn carry_disposals(db: &DatabaseConnection, previous: &Previous) -> Result<(), DbErr> {
    let all = disposals::Entity::find().order_by_asc(disposals::Column::Id);
    let theirs = all.clone().all(&previous.db).await?;
    let own = all.all(db).await?;
    let transaction = db.begin().await?;
    if previous.is_from_here {
        // It has everything that the backup has, unless it could not be brought over once.
        let by_id: BTreeMap<_, _> = theirs.iter().map(|entry| (entry.id, entry)).collect();
        let is_missing = |entry: &disposals::Model| {
            entry.created_at < previous.since
                && !by_id.get(&entry.id).is_some_and(|later| is_later_state(entry, later))
        };
        let missing: Vec<_> = own.into_iter().filter(is_missing).collect();
        disposals::Entity::delete_many().exec(&transaction).await?;
        add(&transaction, theirs, true).await?;
        add(&transaction, missing, false).await?;
    } else {
        let newer = theirs.into_iter().filter(|entry| entry.created_at >= previous.since);
        let known: HashSet<_> = own.iter().map(|entry| (entry.created_at, &entry.kind)).collect();
        let newer = newer.filter(|entry| !known.contains(&(entry.created_at, &entry.kind)));
        add(&transaction, newer.collect(), false).await?;
    }
    transaction.commit().await
}

/// Whether this is the same entry, perhaps after more was added to it.
fn is_later_state(entry: &disposals::Model, later: &disposals::Model) -> bool {
    let what = |own: &disposals::Model| {
        (own.kind.clone(), own.reason.clone(), own.detail.clone(), own.actor.clone())
    };
    let grown = later.created_at - entry.created_at;
    what(entry) == what(later)
        && later.items >= entry.items
        && (Duration::zero()..=GROWS_FOR).contains(&grown)
}

async fn add(
    db: &impl ConnectionTrait,
    entries: Vec<disposals::Model>,
    keeps_ids: bool,
) -> Result<(), DbErr> {
    for some in entries.chunks(AT_ONCE) {
        let rows = some.iter().cloned().map(|entry| {
            let mut row = entry.into_active_model().reset_all();
            if !keeps_ids {
                row.id = NotSet;
            }
            row
        });
        disposals::Entity::insert_many(rows).exec_without_returning(db).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::Database;
    use serde_json::json;

    use super::*;
    use crate::migrate_core;

    async fn site() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        db
    }

    fn at(hour: u32) -> DateTime<FixedOffset> {
        format!("2026-12-26T{hour:02}:00:00+00:00").parse().unwrap()
    }

    async fn event(db: &DatabaseConnection, hour: u32, name: &str, audit: bool, done: bool) {
        let row = events::ActiveModel {
            name: Set(name.to_string()),
            payload: Set(json!({ "name": name })),
            audit: Set(audit),
            audit_kind: Set("change".to_string()),
            created_at: Set(at(hour)),
            processed_at: Set(done.then(|| at(hour))),
            delivery_attempts: Set(0),
            available_at: Set(at(hour)),
            ..Default::default()
        };
        events::Entity::insert(row).exec_without_returning(db).await.unwrap();
    }

    async fn disposal(db: &DatabaseConnection, hour: u32, reason: &str, items: i32) {
        let row = disposals::ActiveModel {
            kind: Set("members".to_string()),
            items: Set(items),
            reason: Set(reason.to_string()),
            created_at: Set(at(hour)),
            ..Default::default()
        };
        disposals::Entity::insert(row).exec_without_returning(db).await.unwrap();
    }

    async fn history(db: &DatabaseConnection) -> Vec<(u32, String, i32)> {
        use chrono::Timelike;
        let all = disposals::Entity::find().order_by_asc(disposals::Column::CreatedAt);
        let all = all.all(db).await.unwrap().into_iter();
        all.map(|own| (own.created_at.hour(), own.reason, own.items)).collect()
    }

    #[tokio::test]
    async fn the_log_goes_on_and_nobody_hears_of_it_again() {
        let (db, before) = (site().await, site().await);
        for db in [&db, &before] {
            event(db, 1, "old", true, true).await;
            // In the moment of the backup.
            event(db, 5, "same", true, true).await;
        }
        event(&before, 6, "signed-in", true, true).await;
        event(&before, 7, "waits", true, false).await;
        event(&before, 8, "not-in-the-log", false, true).await;
        let previous = Previous { db: before, since: at(5), is_from_here: true };
        // The server may stop in between and begin again.
        for _ in 0..2 {
            carry_activity(&db, &previous).await.unwrap();
        }
        let all = events::Entity::find().order_by_asc(events::Column::Id).all(&db).await.unwrap();
        let names: Vec<_> = all.iter().map(|own| own.name.as_str()).collect();
        assert_eq!(names, ["old", "same", "signed-in", "waits"]);
        assert!(all.iter().all(|own| own.processed_at.is_some()), "nothing goes out again");
        assert_eq!(all[2].created_at, at(6));
    }

    /// Everyone who left on one day is one entry, which grows. What plugins erase again after
    /// the restore is no news.
    #[tokio::test]
    async fn the_history_is_what_it_was() {
        let (db, before) = (site().await, site().await);
        for db in [&db, &before] {
            disposal(db, 1, "expired", 4).await;
        }
        disposal(&db, 3, "left", 1).await;
        disposal(&before, 7, "left", 3).await;
        disposal(&before, 8, "request", 1).await;
        disposal(&db, 20, "expired", 2).await;
        let previous = Previous { db: before, since: at(5), is_from_here: true };
        for _ in 0..2 {
            carry_disposals(&db, &previous).await.unwrap();
        }
        let expected = [(1, "expired", 4), (7, "left", 3), (8, "request", 1)];
        assert_eq!(history(&db).await, expected.map(|(at, why, items)| (at, why.into(), items)));
    }

    #[rstest]
    #[case::something_got_lost_before(true, &[(1, 4), (2, 9), (8, 1)])]
    #[case::another_server_has_made_the_backup(false, &[(2, 9), (8, 1)])]
    #[tokio::test]
    async fn nothing_that_only_the_backup_has_is_lost(
        #[case] is_from_here: bool,
        #[case] expected: &[(u32, i32)],
    ) {
        let (db, before) = (site().await, site().await);
        disposal(&db, 2, "left", 9).await;
        disposal(&before, 1, "expired", 4).await;
        disposal(&before, 8, "expired", 1).await;
        let previous = Previous { db: before, since: at(5), is_from_here };
        for _ in 0..2 {
            carry_disposals(&db, &previous).await.unwrap();
        }
        let found: Vec<_> =
            history(&db).await.into_iter().map(|(at, _, items)| (at, items)).collect();
        assert_eq!(found, expected);
    }
}
