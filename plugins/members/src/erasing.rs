//! The day on which the rest of someone who left is erased.

use std::time::Duration;

use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use site::Clock;
use yeollin_plugin::{yeollin_core::DisposalReason, EventBus, JobContext, Mailer, PluginResult};

use crate::{
    disposing::erase_one,
    leaving::disposal,
    models::{accounts, barred, resets},
};

pub(crate) const PAUSE: Duration = Duration::from_secs(10 * 60);

pub(crate) async fn run(context: JobContext) -> anyhow::Result<()> {
    erase_due(&context.events, context.mailer)
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))
}

/// Everyone's time is over at three at night, by the clocks of the site. A server that was
/// off then does it once it is on again.
async fn erase_due(events: &EventBus, mailer: Mailer) -> PluginResult<()> {
    let db = events.database();
    let clock = Clock::read(db).await?;
    let due = accounts::Entity::find()
        .filter(accounts::Column::EraseAt.lte(clock.now))
        .all(db)
        .await?;
    for member in due {
        let transaction = events.begin().await?;
        // An administrator may have been faster.
        if erase_one(transaction.connection(), mailer, &member.id).await? {
            // One entry for the night.
            disposal(DisposalReason::Expired, None)
                .record_since(transaction.connection(), clock.now)
                .await?;
        }
        transaction.commit().await?;
    }
    // These are of no use anymore, and say that someone was here.
    barred::Entity::delete_many()
        .filter(barred::Column::Until.lte(clock.now))
        .exec(db)
        .await?;
    resets::Entity::delete_many()
        .filter(resets::Column::ExpiresAt.lte(clock.now - chrono::Duration::days(1)))
        .exec(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use yeollin_plugin::yeollin_core::disposals;

    use super::*;
    use crate::disposing::tests::{add, site};

    #[tokio::test]
    async fn everyone_whose_day_has_come_is_one_entry() {
        let db = site().await;
        let all = [
            ("first", Some(-1)),
            ("long-ago", Some(-9)),
            ("later", Some(1)),
            ("member", None),
        ];
        for (id, days) in all {
            add(&db, id, days).await;
        }
        let events = EventBus::new(db.clone(), []).unwrap();
        // The second time nobody is left.
        for _ in 0..2 {
            erase_due(&events, Mailer::default()).await.unwrap();
        }
        let left = accounts::Entity::find().all(&db).await.unwrap();
        let mut ids: Vec<_> = left.iter().map(|member| member.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["later", "member"]);
        let (entries, _) = disposals(&db, 1, 20).await.unwrap();
        let told: Vec<_> = entries.into_iter().map(|own| own.what).collect();
        let [own] = &told[..] else {
            panic!("one entry: {told:?}")
        };
        assert_eq!(
            (own.items, &own.reason, &own.actor),
            (2, &DisposalReason::Expired, &None)
        );
    }
}
