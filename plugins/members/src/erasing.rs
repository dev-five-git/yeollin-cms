//! The day on which the rest of someone who left is erased.

use std::time::Duration;

use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, TransactionTrait};
use site::Clock;
use yeollin_plugin::{yeollin_core::DisposalReason, JobContext, PluginResult};

use crate::{
    leaving::{disposal, erase, Leaving},
    models::{accounts, barred, resets},
};

pub(crate) const PAUSE: Duration = Duration::from_secs(10 * 60);

/// Everyone's time is over at three at night, by the clocks of the site. A server that was
/// off then does it once it is on again.
pub(crate) async fn run(context: JobContext) -> anyhow::Result<()> {
    let work = async {
        let clock = Clock::read(&context.db).await?;
        let due = accounts::Entity::find()
            .filter(accounts::Column::EraseAt.lte(clock.now))
            .all(&context.db)
            .await?;
        for member in due {
            let left_at = member.left_at.unwrap_or_else(|| clock.now.into());
            let transaction = context.db.begin().await?;
            let leaving = Leaving { left_at, erase_at: None, barred_until: None };
            erase(&transaction, context.mailer, &member.id, leaving).await?;
            // One entry for the night.
            disposal(DisposalReason::Expired, None).record_since(&transaction, clock.now).await?;
            transaction.commit().await?;
        }
        // These are of no use anymore, and say that someone was here.
        barred::Entity::delete_many()
            .filter(barred::Column::Until.lte(clock.now))
            .exec(&context.db)
            .await?;
        resets::Entity::delete_many()
            .filter(resets::Column::ExpiresAt.lte(clock.now - chrono::Duration::days(1)))
            .exec(&context.db)
            .await?;
        PluginResult::Ok(())
    };
    work.await.map_err(|error| anyhow::anyhow!("{error:?}"))
}
