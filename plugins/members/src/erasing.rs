//! The day on which the rest of someone who left is erased.

use std::{collections::BTreeMap, time::Duration};

use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use site::Clock;
use yeollin_plugin::{
    yeollin_core::{DisposalReason, Erasure},
    EventBus, JobContext, Mailer, PluginResult,
};

use crate::{
    digest::Digester,
    disposing::erase_one,
    leaving::{disposal, erase, leave, Leaving, Traces},
    models::{accounts, barred, resets, sessions},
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
        let mut transaction = events.begin().await?;
        // An administrator may have been faster.
        if erase_one(&mut transaction, mailer, &member.id).await? {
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

/// A backup brings back everyone who has left since it was made, as if they were members. It also
/// brings back where people were signed in, and a new password or a restriction may have ended that.
pub(crate) async fn end_again(context: JobContext, erased: Vec<Erasure>) -> anyhow::Result<()> {
    sessions::Entity::delete_many().exec(&context.db).await?;
    let mut all = BTreeMap::<String, Leaving>::new();
    for Erasure { record_id, note, .. } in erased {
        let next: Leaving = serde_json::from_value(note)?;
        all.entry(record_id)
            .and_modify(|own| {
                // The record of the day on which someone was erased no longer says until when
                // the person cannot join again. The one of leaving does.
                own.barred_until = own.barred_until.max(next.barred_until);
                own.erase_at = next.erase_at;
            })
            .or_insert(next);
    }
    if all.is_empty() {
        return Ok(());
    }
    let events = &context.events;
    let failed = |error| anyhow::anyhow!("{error:?}");
    let digester = Digester::of_site(&context.db).await.map_err(failed)?;
    for (id, leaving) in all {
        end_one(events, context.mailer, &digester, &id, leaving).await.map_err(failed)?;
    }
    Ok(())
}

async fn end_one(
    events: &EventBus,
    mailer: Mailer,
    digester: &Digester,
    id: &str,
    leaving: Leaving,
) -> PluginResult<()> {
    let db = events.database();
    let Some(member) = accounts::Entity::find_by_id(id).one(db).await? else {
        return Ok(());
    };
    let traces = Traces::of(db, digester, &member, &leaving).await?;
    let mut transaction = events.begin().await?;
    if member.left_at.is_none() {
        leave(&mut transaction, mailer, &member, leaving, traces, None).await?;
    } else if leaving.erase_at.is_none() {
        erase(&mut transaction, mailer, id, leaving).await?;
        let expired = disposal(DisposalReason::Expired, None);
        expired.record(transaction.connection()).await?;
    }
    transaction.commit().await?;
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
