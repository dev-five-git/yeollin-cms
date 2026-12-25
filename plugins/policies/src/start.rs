//! Versions whose day has come.

use std::time::Duration;

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction,
    EntityTrait, IntoActiveModel, QueryFilter,
};
use site::Clock;
use yeollin_plugin::{
    names::unreadable,
    yeollin_core::{retire_entry, ContentLanguages, ContentSeenChanged, Images},
    EventBus, JobContext, PluginError, PluginResult,
};

use crate::{
    kind::{find_kind, Versions},
    models::versions,
    policy::{finished_in, tell, Texts},
};

/// Between two looks at the versions. Requests look by themselves, so this is only for
/// webhooks.
pub(crate) const PAUSE: Duration = Duration::from_secs(10);

async fn due(db: &impl ConnectionTrait, clock: &Clock) -> PluginResult<Vec<versions::Model>> {
    Ok(versions::Entity::find()
        .filter(versions::Column::StartedAt.is_null())
        .filter(versions::Column::EffectiveOn.lte(clock.today()))
        .all(db)
        .await?)
}

/// Let a version take the place of the one in force, whose last day is the one before.
pub(crate) async fn start(
    db: &DatabaseTransaction,
    texts: &Texts,
    clock: &Clock,
    own: &mut versions::Model,
) -> PluginResult<()> {
    let first_day = own.effective_on.ok_or_else(PluginError::internal)?;
    if let Some(mut last) = Versions::load(db, &own.kind_id).await?.in_force {
        last.ended_on = first_day.pred_opt();
        let site = ContentLanguages::load(db).await?;
        let mut shown = finished_in(&texts.live.get_in(db, &last.entry_id).await?.languages);
        shown.retain(|code| site.shows(code));
        last.shown_in = Some(serde_json::to_value(shown).map_err(unreadable)?);
        retire_entry(db, &last.entry_id).await?;
        last.into_active_model().reset_all().update(db).await?;
    }
    own.started_at = Some(clock.now.into());
    own.clone().into_active_model().reset_all().update(db).await?;
    Ok(())
}

/// Every request does this first, so that nobody gets yesterday's version.
pub(crate) async fn catch_up(
    db: &DatabaseConnection,
    events: &EventBus,
    images: Images,
) -> PluginResult<()> {
    let clock = Clock::read(db).await?;
    if due(db, &clock).await?.is_empty() {
        return Ok(());
    }
    let texts = Texts::new(db.clone(), images);
    let mut transaction = events.begin().await?;
    for mut own in due(transaction.connection(), &clock).await? {
        let db = transaction.connection();
        start(db, &texts, &clock, &mut own).await?;
        let kind = find_kind(db, &own.kind_id).await?;
        let record = texts.live.get_in(db, &own.entry_id).await?;
        let content = tell(texts.live.snapshot(&record)?, &kind, &own, [true, true]);
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub(crate) async fn watch(context: JobContext) -> anyhow::Result<()> {
    catch_up(&context.db, &context.events, context.images)
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))
}
