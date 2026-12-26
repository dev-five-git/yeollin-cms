//! What is still to do because someone went back to a backup.
//!
//! It has what was there when it was made: people who have left since then, sessions that are
//! over, and mails that have gone out. Each plugin puts its part right before the site opens.
//! One that is not installed does it once it is, so the database remembers who has. Later
//! backups have that as well.

use std::collections::BTreeSet;

use chrono::{DateTime, FixedOffset, Utc};
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait, IntoActiveModel,
    QueryOrder, Set,
};

use crate::{models::restores, Erasure, Restore};

/// Begin with what is to do. No plugin has done its part yet.
pub async fn note_restore(db: &impl ConnectionTrait, restore: &Restore) -> Result<(), DbErr> {
    let own = restores::ActiveModel {
        since: Set(restore.since.into()),
        asked_by: Set(restore.asked_by.clone()),
        restored_at: Set(Utc::now().into()),
        done: Set(serde_json::json!([])),
        ..Default::default()
    };
    own.insert(db).await?;
    Ok(())
}

/// When the backup was made that the site went back to last, and who wanted that.
pub async fn latest_restore(
    db: &impl ConnectionTrait,
) -> Result<Option<(DateTime<FixedOffset>, Option<String>)>, DbErr> {
    let latest = restores::Entity::find().order_by_desc(restores::Column::Id).one(db).await?;
    Ok(latest.map(|own| (own.since, own.asked_by)))
}

/// What this plugin still has to do: everything since then. Nothing if it is done.
pub async fn left_to_restore(
    db: &impl ConnectionTrait,
    plugin: &str,
) -> Result<Option<DateTime<FixedOffset>>, DbErr> {
    let all = restores::Entity::find().all(db).await?;
    let left = all.into_iter().filter(|own| !has_done(own, plugin));
    Ok(left.map(|own| own.since).min())
}

/// The plugin has done its part.
pub async fn finish_restore(db: &DatabaseConnection, plugin: &str) -> Result<(), DbErr> {
    for own in restores::Entity::find().all(db).await? {
        if has_done(&own, plugin) {
            continue;
        }
        let mut done = own.done.as_array().cloned().unwrap_or_default();
        done.push(plugin.into());
        let mut change = own.into_active_model();
        change.done = Set(done.into());
        change.update(db).await?;
    }
    Ok(())
}

fn has_done(own: &restores::Model, plugin: &str) -> bool {
    own.done.as_array().is_some_and(|done| done.iter().any(|name| name == plugin))
}

/// What a plugin has to erase again: everything about each record that something happened to
/// since then, also from before, in the order in which it happened.
pub fn erasures_since(
    all: &[Erasure],
    plugin: &str,
    since: DateTime<FixedOffset>,
) -> Vec<Erasure> {
    let own: Vec<_> = all.iter().filter(|erasure| erasure.owner == plugin).collect();
    let records: BTreeSet<_> =
        own.iter().filter(|own| own.at >= since).map(|own| own.record_id.as_str()).collect();
    own.into_iter().filter(|own| records.contains(own.record_id.as_str())).cloned().collect()
}
