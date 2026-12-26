//! Going back to a backup.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, PoisonError},
    time::Duration,
};

use axum::{extract::Path, Extension, Json};
use chrono::Utc;
use serde::Serialize;
use tokio::sync::watch;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{BackupError, BackupWork, RestoreFailure, RestoreStep, Room, SiteBackups},
    Authorize, CurrentUser, PluginError, PluginResult, Restart, RestoreNotes, Seal, WidgetText,
};

use super::{busy, needed, refuse, BackupChosen, RoomNeeded};

/// Proxies give up after a minute, or earlier.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Checked {
    Whole,
    Damaged,
    /// What was there before the last restore has no backup yet.
    Waits(Option<Room>),
    Failed,
}

/// Checks that go on. Whoever asks again waits for the same one.
static CHECKS: LazyLock<Mutex<HashMap<String, watch::Receiver<Option<Checked>>>>> =
    LazyLock::new(Mutex::default);

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MissingPlugin {
    pub title: WidgetText,
    pub personal_data: bool,
}

/// What someone should know before they go back to a backup.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOutlook {
    /// `checking` if it takes longer, so ask again. `ready`, or why it is not possible:
    /// `damaged`, `newer` than the application, `noRoom`, or `waits` as it would delete what
    /// was there before the last restore, which has no backup yet.
    pub state: String,
    pub room: Option<RoomNeeded>,
    /// Whether nobody can read the secrets in it, as the server has another signing key
    pub other_key: bool,
    /// What stops working because of that
    pub without_key: Vec<WidgetText>,
    /// Those that have made it, and that this application does not have
    pub missing_plugins: Vec<MissingPlugin>,
    /// What is as it was then, and what to do about it
    pub goes_back: Vec<WidgetText>,
    /// What does not come back, such as "deleted form responses"
    pub stays_erased: Vec<WidgetText>,
    /// The same, if another server has made the backup. Nobody here knows what it has erased
    /// since.
    pub comes_back: Vec<WidgetText>,
    /// What to do about it if that server is gone
    pub advice: Vec<WidgetText>,
}

impl RestoreOutlook {
    fn only(state: &str) -> Self {
        Self {
            state: state.to_string(),
            room: None,
            other_key: false,
            without_key: vec![],
            missing_plugins: vec![],
            goes_back: vec![],
            stays_erased: vec![],
            comes_back: vec![],
            advice: vec![],
        }
    }
}

/// Compare a backup with what it was, and tell what going back to it would mean. It reads
/// everything, so it may have to be asked more than once.
#[vespera::route(post, path = "/{id}/check", tags = ["backup"])]
pub async fn check_backup(
    Extension(site): Extension<SiteBackups>,
    Extension(seal): Extension<Seal>,
    Extension(notes): Extension<RestoreNotes>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<RestoreOutlook>, PluginError> {
    current.require_role("admin")?;
    let own = &site.backups;
    own.claim_to_write().await.map_err(refuse)?;
    let backup = own.find(&id).await.map_err(refuse)?;
    match checked(&site, &seal, &id).await {
        None => return Ok(Json(RestoreOutlook::only("checking"))),
        Some(Checked::Damaged) => {
            own.note_damaged(&id).await.map_err(refuse)?;
            return Ok(Json(RestoreOutlook::only("damaged")));
        }
        Some(Checked::Waits(room)) => {
            let room = match room {
                Some(room) => {
                    let all = own.list().await.map_err(refuse)?;
                    let record = own.record().await.map_err(refuse)?;
                    Some(needed(&site, &all, &record, room).await?)
                }
                None => None,
            };
            return Ok(Json(RestoreOutlook { room, ..RestoreOutlook::only("waits") }));
        }
        Some(Checked::Failed) => return Err(PluginError::internal()),
        Some(Checked::Whole) => {}
    }
    if own.is_newer(&backup) {
        return Ok(Json(RestoreOutlook::only("newer")));
    }
    let room = own.room_to_restore(&site.database, &backup).await.map_err(refuse)?;
    if let Some(room) = room.lacking() {
        let all = own.list().await.map_err(refuse)?;
        let record = own.record().await.map_err(refuse)?;
        let room = Some(needed(&site, &all, &record, room).await?);
        return Ok(Json(RestoreOutlook { room, ..RestoreOutlook::only("noRoom") }));
    }
    let other_key = !backup.has_key_of(&seal);
    let missing = own.missing_plugins(&backup).into_iter().map(|plugin| MissingPlugin {
        title: WidgetText::new(&plugin.title, &plugin.title_ko),
        personal_data: plugin.personal_data,
    });
    let erased = notes.stays_erased().to_vec();
    let is_from_here = own.is_from_here(&backup).await.map_err(refuse)?;
    let advice = if is_from_here || erased.is_empty() { vec![] } else { notes.of_another() };
    let (stays_erased, comes_back) = if is_from_here { (erased, vec![]) } else { (vec![], erased) };
    Ok(Json(RestoreOutlook {
        other_key,
        without_key: if other_key { notes.without_key().to_vec() } else { vec![] },
        missing_plugins: missing.collect(),
        goes_back: notes.goes_back().to_vec(),
        stays_erased,
        comes_back,
        advice,
        ..RestoreOutlook::only("ready")
    }))
}

/// Nothing if it takes longer than someone can wait.
async fn checked(site: &SiteBackups, seal: &Seal, id: &str) -> Option<Checked> {
    let mut answer = {
        let mut checks = CHECKS.lock().unwrap_or_else(PoisonError::into_inner);
        checks.entry(id.to_string()).or_insert_with(|| begin_check(site, seal, id)).clone()
    };
    let found = tokio::time::timeout(ANSWERS_WITHIN, answer.wait_for(Option::is_some)).await.ok()?;
    let found = found.ok().and_then(|found| *found).unwrap_or(Checked::Failed);
    // It may be damaged the next time.
    CHECKS.lock().unwrap_or_else(PoisonError::into_inner).remove(id);
    Some(found)
}

fn begin_check(site: &SiteBackups, seal: &Seal, id: &str) -> watch::Receiver<Option<Checked>> {
    let (tell, answer) = watch::channel(None);
    let (site, seal, id) = (site.clone(), seal.clone(), id.to_string());
    tokio::spawn(async move {
        if let Err(error) = site.make_way(Some(&seal)).await {
            tracing::warn!(%error, "Another restore has to wait");
            let room = if let BackupError::PreviousWaits(room) = error { room } else { None };
            tell.send_replace(Some(Checked::Waits(room)));
            return;
        }
        let found = match site.backups.check(&id).await {
            Ok(_) => Checked::Whole,
            Err(BackupError::Damaged(what)) => {
                tracing::error!(backup = id, what, "A backup is damaged");
                Checked::Damaged
            }
            Err(error) => {
                tracing::error!(backup = id, %error, "Could not check a backup");
                Checked::Failed
            }
        };
        tell.send_replace(Some(found));
    });
    answer
}

/// Go back to a backup. The server gets everything ready, starts again, and has what was in the
/// backup. `GET /api/restore` tells how far it is. Everyone has to sign in again after that.
#[vespera::route(post, path = "/{id}", tags = ["backup"])]
pub async fn restore_backup(
    Extension(site): Extension<SiteBackups>,
    Extension(seal): Extension<Seal>,
    Extension(restart): Extension<Restart>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<BackupChosen>, PluginError> {
    current.require_role("admin")?;
    if !Restart::IS_POSSIBLE {
        return Err(PluginError::conflict("This server cannot start again by itself")
            .with_code("CANNOT_RESTORE"));
    }
    // Otherwise there would be no backup of what the site has now.
    site.backups.claim_to_write().await.map_err(refuse)?;
    site.backups.find(&id).await.map_err(refuse)?;
    let step = BackupWork::Restoring(RestoreStep::Checking);
    let working = site.backups.begin(step).ok_or_else(busy)?;
    note_failure(&site, None).await?;
    let chosen = BackupChosen { id: id.clone() };
    tokio::spawn(async move {
        match site.plan(&id, Some(current.sub), Some(&seal)).await {
            Ok(_) => {
                restart.ask();
                // Nothing else may begin before the server is gone.
                std::mem::forget(working);
            }
            Err(error) => {
                tracing::error!(backup = id, %error, "Could not go back to a backup");
                if matches!(error, BackupError::Damaged(_)) {
                    let noted = site.backups.note_damaged(&id).await;
                    noted.map(drop).unwrap_or_else(|error| tracing::warn!(%error, "Nobody knows"));
                }
                let noted = note_failure(&site, Some(RestoreFailure::Reading)).await;
                noted.unwrap_or_else(|error| tracing::warn!(?error, "Nobody knows of it"));
                drop(working);
            }
        }
    });
    Ok(Json(chosen))
}

async fn note_failure(site: &SiteBackups, failure: Option<RestoreFailure>) -> PluginResult<()> {
    let own = failure.map(|failure| (Utc::now(), failure));
    site.backups.note(move |record| record.restore = own).await.map_err(refuse)?;
    Ok(())
}
