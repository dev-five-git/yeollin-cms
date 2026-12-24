//! When visitors can see a banner, and telling others when that changes.

use std::{future::Future, pin::Pin, time::Duration};

use chrono::NaiveDate;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DatabaseTransaction, EntityTrait, QueryFilter};
use site::Clock;
use yeollin_plugin::{
    yeollin_core::{ContentSeenChanged, OwnContentState},
    ContentError, JobContext, PluginError, PluginResult, Showing,
};

use crate::{
    banner::{address, repository, showing, Banner},
    models::{banners, positions},
};

/// Between two looks at the banners. Others are told at most this much later that a day
/// has begun or is over.
pub(crate) const PAUSE: Duration = Duration::from_secs(10);

/// Banners that are where [`Showing`] says on this day.
pub(crate) fn only(showing: Showing, today: NaiveDate) -> Condition {
    let goes_on = banners::Column::StoppedAt.is_null();
    let is_over = banners::Column::EndsOn.lt(today);
    let stays = Condition::any()
        .add(banners::Column::EndsOn.is_null())
        .add(banners::Column::EndsOn.gte(today));
    match showing {
        Showing::Planned => {
            Condition::all().add(goes_on).add(banners::Column::StartsOn.gt(today)).add(stays)
        }
        Showing::Shown => {
            Condition::all().add(goes_on).add(banners::Column::StartsOn.lte(today)).add(stays)
        }
        Showing::Ended => {
            Condition::any().add(banners::Column::StoppedAt.is_not_null()).add(is_over)
        }
    }
}

/// IDs of banners that others know something else about.
async fn changed(db: &impl ConnectionTrait, clock: &Clock) -> PluginResult<Vec<String>> {
    let shown = only(Showing::Shown, clock.today());
    let found = banners::Entity::find()
        .filter(
            Condition::any()
                .add(shown.clone().add(banners::Column::Seen.eq(false)))
                .add(Condition::all().add(shown.not()).add(banners::Column::Seen.eq(true))),
        )
        .all(db)
        .await?;
    Ok(found.into_iter().map(|own| own.entry_id).collect())
}

/// Runs now and then, so that others hear of banners in time. After the server was off,
/// it tells what has changed in the meantime.
pub(crate) async fn watch(context: JobContext) -> anyhow::Result<()> {
    let failed = |error: PluginError| anyhow::anyhow!("{error:?}");
    let clock = Clock::read(&context.db).await.map_err(failed)?;
    if changed(&context.db, &clock).await.map_err(failed)?.is_empty() {
        return Ok(());
    }
    let mut transaction = context.events.begin().await?;
    let repository = repository(context.db, context.images);
    for id in changed(transaction.connection(), &clock).await.map_err(failed)? {
        let db = transaction.connection();
        let (mut banner, record) = Banner::open(db, &repository, &id).await.map_err(failed)?;
        let seen = showing(&banner.own, &clock) == Showing::Shown;
        let content = banner.tell(repository.snapshot(&record)?, seen);
        banner.save(db).await.map_err(failed)?;
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// What webhooks need when the languages of the site change what a banner shows.
pub(crate) fn state<'a>(
    db: &'a DatabaseTransaction,
    id: &'a str,
) -> Pin<Box<dyn Future<Output = Result<Option<OwnContentState>, ContentError>> + Send + 'a>> {
    Box::pin(async move {
        let Some(own) = banners::Entity::find_by_id(id).one(db).await? else {
            return Ok(None);
        };
        let position = positions::Entity::find_by_id(&own.position_id).one(db).await?;
        Ok(position.map(|position| OwnContentState {
            seen_before: own.seen,
            seen: own.seen,
            address: address(&position),
        }))
    })
}
