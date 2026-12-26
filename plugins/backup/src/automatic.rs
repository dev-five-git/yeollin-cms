//! The backup of every night, and what goes after it.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use site::Clock;
use yeollin_plugin::{
    yeollin_core::{
        Aftermath, BackupError, BackupFailure, BackupKind, BackupWork, PreviousState, SiteBackups,
    },
    JobContext, PluginJob, PluginResult,
};

use crate::{schedule, settings::BackupSettings};

const PAUSE: Duration = Duration::from_secs(60);
/// How long a backup waits for personal data to go first. Something that cannot go must not
/// keep the site from having backups. If someone goes back to one, it goes then.
const PATIENCE: Duration = Duration::from_secs(60 * 60);

type Waiting = Arc<Mutex<Option<Instant>>>;

pub(crate) fn job() -> PluginJob {
    let waiting = Waiting::default();
    PluginJob::new("automatic backups", PAUSE, move |context| {
        let waiting = waiting.clone();
        async move {
            let Some(site) = context.backups.clone() else { return Ok(()) };
            let clock = Clock::read(&context.db).await.map_err(failed)?;
            run(&context, &site, &clock, &waiting).await
        }
    })
}

fn failed(error: impl std::fmt::Debug) -> anyhow::Error {
    anyhow::anyhow!("{error:?}")
}

async fn run(
    context: &JobContext,
    site: &SiteBackups,
    clock: &Clock,
    waiting: &Waiting,
) -> anyhow::Result<()> {
    let (backups, now) = (&site.backups, clock.now);
    if let Err(error) = site.forget_old_plan().await {
        tracing::warn!(%error, "Could not look for a restore that nobody has finished");
    }
    keep_previous(context, site, clock).await?;
    let record = backups.record().await?;
    if record.began.is_some() && backups.doing().is_none() {
        // The server has stopped in the middle of the last one.
        backups
            .note(|record| {
                record.began = None;
                record.has_failed(BackupFailure::Other);
            })
            .await?;
    }
    let Some(looked_at) = record.looked_at else {
        // The first one is due the next night, and not while someone sets the site up.
        backups.note(move |record| record.looked_at = Some(now)).await?;
        return Ok(());
    };
    if looked_at >= schedule::latest_due(clock) {
        return Ok(());
    }
    if has_something_to_erase(context, clock).await.map_err(failed)? {
        let since = *waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(Instant::now);
        if since.elapsed() < PATIENCE {
            return Ok(());
        }
        tracing::warn!("Personal data that should be gone will be in a backup");
    }
    // Someone else is at it. There is another chance in a minute.
    let Some(_working) = backups.begin(BackupWork::Making) else { return Ok(()) };
    *waiting.lock().unwrap_or_else(PoisonError::into_inner) = None;
    let settings = BackupSettings::read(&context.db).await.map_err(failed)?;
    backups
        .note(move |record| {
            record.looked_at = Some(now);
            record.began = settings.automatic.then_some(now);
        })
        .await?;
    let made = if settings.automatic { make(context, site).await } else { forget(site).await };
    // Some are too old, whether there is a new one or not.
    tidy(site, settings, clock, made?).await?;
    Ok(())
}

/// What the site had before a restore still waits for its backup if the disk was full or gone.
async fn keep_previous(
    context: &JobContext,
    site: &SiteBackups,
    clock: &Clock,
) -> anyhow::Result<()> {
    let backups = &site.backups;
    let today = clock.today();
    let record = backups.record().await?;
    // Nothing if their disk is not there now.
    let all = backups.list().await.ok();
    let is_over = |own: &Aftermath| match &own.previous {
        // It is there for as long as the backup is.
        PreviousState::Backup(id) => {
            all.as_ref().is_some_and(|all| all.iter().all(|backup| backup.id != *id))
        }
        _ => schedule::last_day(clock, own.at) < today,
    };
    let over: Vec<_> = record.aftermaths.iter().filter(|own| is_over(own)).cloned().collect();
    // Only that of the latest restore can still be there, also if it is damaged.
    let latest = record.aftermaths.last().filter(|own| over.contains(own));
    if latest.is_some_and(|own| !matches!(own.previous, PreviousState::Backup(_))) {
        tracing::warn!("Deleted what was there before a restore, as it had no backup for too long");
        site.forget_previous().await?;
    }
    if !over.is_empty() {
        backups.note(move |record| record.aftermaths.retain(|own| !over.contains(own))).await?;
    }
    if !site.has_waiting().await? {
        return Ok(());
    }
    // Someone else is at it. There is another chance in a minute.
    let Some(_working) = backups.begin(BackupWork::Making) else { return Ok(()) };
    match site.keep_previous(&context.seal).await {
        Ok(Some(kept)) => {
            tracing::info!(backup = kept.id, "Kept what was there before the restore");
        }
        Ok(None) => {}
        // The screen says why. This would be in the log every minute.
        Err(error) => tracing::debug!(%error, "Still no backup of what was there before"),
    }
    Ok(())
}

/// Personal data goes at three. It must not be in a backup that is made after that.
async fn has_something_to_erase(context: &JobContext, clock: &Clock) -> PluginResult<bool> {
    for kind in context.disposals.iter() {
        let lines = (kind.list())(&context.db, 1).await?;
        if lines.next.iter().any(|line| line.on <= clock.today()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Answers whether there is a new one.
async fn make(context: &JobContext, site: &SiteBackups) -> anyhow::Result<bool> {
    let backups = &site.backups;
    match site.make(&context.db, &context.seal, BackupKind::Automatic).await {
        Ok(made) => {
            let (id, at) = (made.id.clone(), made.made_at);
            backups
                .note(move |record| {
                    record.began = None;
                    record.has_worked(&id, at);
                })
                .await?;
            tracing::info!(backup = made.id, size = made.size(), "Made a backup");
            backups.look_over(&made).await?;
            Ok(true)
        }
        Err(error) => {
            tracing::error!(%error, "The automatic backup failed");
            let failure = BackupFailure::of(&error);
            backups
                .note(move |record| {
                    record.began = None;
                    record.has_failed(failure);
                })
                .await?;
            Ok(false)
        }
    }
}

/// Nobody has to know of failures of what is off.
async fn forget(site: &SiteBackups) -> anyhow::Result<bool> {
    site.backups
        .note(|record| {
            record.failures = 0;
            record.failure = None;
        })
        .await?;
    Ok(false)
}

async fn tidy(
    site: &SiteBackups,
    settings: BackupSettings,
    clock: &Clock,
    has_new: bool,
) -> Result<(), BackupError> {
    let backups = &site.backups;
    match backups.claim_to_write().await {
        // Whoever looks at the screen knows of it already.
        Err(
            BackupError::FolderMissing | BackupError::FolderOfAnother | BackupError::FolderRefused,
        ) => return Ok(()),
        claimed => claimed?,
    }
    let all = backups.list().await?;
    let damaged = backups.record().await?.damaged;
    let fates = schedule::fates(&all, &damaged, settings, clock);
    for (backup, fate) in all.iter().zip(fates) {
        if fate.is_over(clock.today(), has_new) {
            backups.delete(&backup.id).await?;
            tracing::info!(backup = backup.id, "Deleted an old backup");
        }
    }
    backups.remove_unreadable(schedule::too_old(clock.now)).await
}
