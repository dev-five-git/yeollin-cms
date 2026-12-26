//! The backup of every night, and what goes after it.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use site::Clock;
use yeollin_plugin::{
    yeollin_core::{BackupError, BackupFailure, BackupKind, BackupWork, SiteBackups},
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
    let all = match backups.list().await {
        // Whoever looks at the screen knows of it already.
        Err(BackupError::FolderMissing | BackupError::FolderOfAnother) => return Ok(()),
        all => all?,
    };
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
