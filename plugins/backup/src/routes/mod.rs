//! Backups of the site, mounted at `/api/backup`. Administrators only, as a backup has
//! everyone's data.
//!
//! Some of this takes minutes, and proxies do not wait that long. So the server goes on by
//! itself, and answers how far it is.

pub mod downloads;
pub mod restores;

use axum::{extract::Path, Extension, Json};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        Aftermath, Backup, BackupError, BackupFailure, BackupKind, BackupRecord, BackupWork, Disk,
        PreviousState, RestoreFailure, Room, SettingChange, SiteBackups,
    },
    Authorize, CurrentUser, DatabaseConnection, EventBus, PluginError, PluginResult, Restart,
    RestoreNotes, Seal, WidgetText,
};

use crate::{
    audit::{BackupDeleted, BackupMade, ScheduleChanged},
    schedule,
    settings::BackupSettings,
};

/// Whether a disk has enough room.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct RoomNeeded {
    /// `site` for the disk that the site works on, or `backups` for another one
    pub disk: String,
    /// In bytes, with what stays free for the site
    pub needed: u64,
    pub free: u64,
    /// What becomes free there if someone deletes all backups but the latest that works.
    /// Nothing if there is only one, or if the backups are somewhere else.
    pub frees: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FailedBackups {
    /// How many automatic backups have failed since the last one that worked
    pub count: u32,
    /// `noRoom`, `folderMissing`, `folderOfAnother`, `folderRefused`, or `other`
    pub reason: String,
    /// With `noRoom`, as it is now. Nothing if there is enough by now.
    pub room: Option<RoomNeeded>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct BackupFolder {
    /// `ready`, `missing` if its disk is not there, `ofAnother` server, or `refused` if the
    /// account of the server cannot write to it
    pub state: String,
    /// Whether `backups` has what is there, also if nobody can write to it anymore
    pub is_readable: bool,
    pub path: String,
    /// Whether it is on another disk than the site
    pub is_apart: bool,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct BackupItem {
    pub id: String,
    pub made_at: String,
    /// `automatic`, `manual`, or `beforeRestore`
    pub kind: String,
    /// Of the database and all files, in bytes
    pub size: u64,
    /// The day on which it goes. Nothing if it waits for a newer one that works.
    pub goes_on: Option<String>,
    pub is_damaged: bool,
}

/// What someone should know after a restore
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct RestoreAftermath {
    /// `kept` if there is a backup of what was there before, `damaged` if there is one that nobody
    /// can download, `waits` if the server still tries to make it, or `gone` if nobody can read
    /// that
    pub state: String,
    /// The backup of what was there before, if there is one
    pub backup: Option<String>,
    /// Records from after the backup that are not in the site, such as "the activity log"
    pub lost: Vec<WidgetText>,
    /// What to do about them
    pub advice: Vec<WidgetText>,
    /// What to do about them if someone deletes the backup
    pub advice_on_deleting: Vec<WidgetText>,
    /// The day on which that backup goes, or the last one of what waits or is gone
    pub until: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct BackupsResponse {
    pub settings: BackupSettings,
    /// Of an automatic backup that is not damaged
    pub last_success_at: Option<String>,
    pub failed: Option<FailedBackups>,
    pub folder: BackupFolder,
    /// `making` or `restoring`. Nothing else can begin until then.
    pub work: Option<String>,
    /// Whether the server can start again by itself, as a restore needs it
    pub can_restore: bool,
    /// Why the latest restore did not work: `reading` the backup, or `starting` with it
    pub failed_restore: Option<String>,
    /// Of restores that need attention, the latest first
    pub aftermaths: Vec<RestoreAftermath>,
    /// The latest first. Empty if nobody can read the folder.
    pub backups: Vec<BackupItem>,
}

/// List the backups, with what someone has to do about them.
#[vespera::route(get, path = "/", tags = ["backup"])]
pub async fn list_backups(
    Extension(db): Extension<DatabaseConnection>,
    Extension(site): Extension<SiteBackups>,
    Extension(notes): Extension<RestoreNotes>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<BackupsResponse>, PluginError> {
    current.require_role("admin")?;
    let own = &site.backups;
    // Before the list, or a backup that is done in between would count without being in it.
    let record = own.record().await.map_err(refuse)?;
    let state_of = |error| match error {
        BackupError::FolderMissing => Ok("missing"),
        BackupError::FolderOfAnother => Ok("ofAnother"),
        BackupError::FolderRefused => Ok("refused"),
        error => Err(refuse(error)),
    };
    let (state, all) = match own.list().await {
        // Those that are there can still be downloaded if nobody can write to it anymore.
        Ok(all) => (own.claim_to_write().await.map_or_else(state_of, |()| Ok("ready"))?, Some(all)),
        Err(error) => (state_of(error)?, None),
    };
    let folder = BackupFolder {
        state: state.to_string(),
        is_readable: all.is_some(),
        path: own.folder().display().to_string(),
        is_apart: own.is_apart().await.map_err(refuse)?,
    };
    let all = all.unwrap_or_default();
    let clock = Clock::read(&db).await?;
    let settings = BackupSettings::read(&db).await?;
    let fates = schedule::fates(&all, &record.damaged, settings, &clock);
    let next = schedule::next_day(&clock);
    let items = all.iter().zip(fates).map(|(backup, fate)| BackupItem {
        id: backup.id.clone(),
        made_at: backup.made_at.to_rfc3339(),
        kind: match backup.kind {
            BackupKind::Automatic => "automatic",
            BackupKind::Manual => "manual",
            BackupKind::BeforeRestore => "beforeRestore",
        }
        .to_string(),
        size: backup.size(),
        goes_on: fate.day(next).map(|day| day.to_string()),
        is_damaged: record.damaged.contains(&backup.id),
    });
    let items: Vec<_> = items.collect();
    let aftermaths = record.aftermaths.iter().rev();
    let aftermaths = aftermaths.filter_map(|own| aftermath(own, &items, &folder, &notes, &clock));
    let aftermaths = aftermaths.collect();
    Ok(Json(BackupsResponse {
        settings,
        last_success_at: record.succeeded.as_ref().map(|last| last.at.to_rfc3339()),
        failed: match settings.automatic {
            true => failed(&site, &all, &record).await?,
            false => None,
        },
        folder,
        work: own.doing().and_then(|work| match work {
            BackupWork::Making => Some("making".to_string()),
            BackupWork::Restoring(_) => Some("restoring".to_string()),
            BackupWork::Deleting => None,
        }),
        can_restore: Restart::IS_POSSIBLE,
        failed_restore: record.restore.filter(|(at, _)| is_recent(&clock, *at)).map(|(_, failure)| match failure {
            RestoreFailure::Reading => "reading".to_string(),
            RestoreFailure::Starting => "starting".to_string(),
        }),
        aftermaths,
        backups: items,
    }))
}

/// Nothing if everything is as it should be, or if there is something else to do first.
fn aftermath(
    own: &Aftermath,
    backups: &[BackupItem],
    folder: &BackupFolder,
    notes: &RestoreNotes,
    clock: &Clock,
) -> Option<RestoreAftermath> {
    let lost = notes.carried(&own.lost);
    let mut kept = None;
    let last_day = Some(schedule::last_day(clock, own.at).to_string());
    let (state, until) = match &own.previous {
        // It only takes a moment, unless something is wrong.
        PreviousState::New => return None,
        // Someone sets this server up, and has not taken over the folder yet.
        PreviousState::Waits if folder.state == "ofAnother" => return None,
        PreviousState::Waits => ("waits", last_day),
        PreviousState::Unreadable => ("gone", last_day),
        PreviousState::Backup(_) if lost.is_empty() => return None,
        PreviousState::Backup(id) => {
            kept = Some(id.clone());
            match backups.iter().find(|backup| backup.id == *id) {
                Some(backup) if backup.is_damaged => ("damaged", backup.goes_on.clone()),
                Some(backup) => ("kept", backup.goes_on.clone()),
                // Someone has just deleted it.
                None if folder.is_readable => return None,
                None => ("kept", None),
            }
        }
    };
    let is_lost = matches!(state, "gone" | "damaged");
    let advice = lost.iter().filter_map(|own| {
        if is_lost { own.if_gone.clone() } else { own.until_checked.clone() }
    });
    let on_deleting = lost.iter().filter_map(|own| {
        if is_lost { own.if_gone.clone() } else { own.unless_checked.clone() }
    });
    Some(RestoreAftermath {
        state: state.to_string(),
        backup: kept,
        advice: advice.collect(),
        advice_on_deleting: on_deleting.collect(),
        lost: lost.iter().map(|own| own.what.clone()).collect(),
        until,
    })
}

/// Nobody has to be told of a failed restore forever.
fn is_recent(clock: &Clock, at: DateTime<Utc>) -> bool {
    clock.now.signed_duration_since(at) < chrono::Duration::days(1)
}

async fn failed(
    site: &SiteBackups,
    all: &[Backup],
    record: &BackupRecord,
) -> PluginResult<Option<FailedBackups>> {
    let Some(failure) = record.failure.as_ref().filter(|_| record.failures > 0) else {
        return Ok(None);
    };
    let (reason, room) = match failure {
        BackupFailure::NoRoom { .. } => {
            // Someone may have made room by now.
            let room = match site.backups.room_to_make(&site.database).await {
                Ok(room) if !room.is_enough() => {
                    Some(needed(site, all, record, room).await?)
                }
                _ => None,
            };
            ("noRoom", room)
        }
        BackupFailure::FolderMissing => ("folderMissing", None),
        BackupFailure::FolderOfAnother => ("folderOfAnother", None),
        BackupFailure::FolderRefused => ("folderRefused", None),
        BackupFailure::Other => ("other", None),
    };
    Ok(Some(FailedBackups { count: record.failures, reason: reason.to_string(), room }))
}

/// What is missing, and what deleting old backups would bring.
async fn needed(
    site: &SiteBackups,
    all: &[Backup],
    record: &BackupRecord,
    room: Room,
) -> PluginResult<RoomNeeded> {
    let mut whole = all.iter().filter(|backup| !record.damaged.contains(&backup.id));
    let latest = whole.next().map(|backup| backup.id.as_str());
    let is_theirs = room.disk == Disk::Backups || site.backups.is_on_the_same_disk();
    let frees = if is_theirs && whole.next().is_some() {
        let others = all.iter().filter(|backup| Some(backup.id.as_str()) != latest);
        Some(site.backups.frees(others.cloned().collect()).await.map_err(refuse)?)
    } else {
        None
    };
    Ok(RoomNeeded {
        disk: match room.disk {
            Disk::Site => "site",
            Disk::Backups => "backups",
        }
        .to_string(),
        needed: room.needed,
        free: room.free,
        frees,
    })
}

/// What someone can do about it, if anything.
fn refuse(error: BackupError) -> PluginError {
    let conflict = |code| PluginError::conflict(error.to_string()).with_code(code);
    match &error {
        BackupError::Unknown => PluginError::not_found("There is no such backup"),
        BackupError::FolderMissing => conflict("FOLDER_MISSING"),
        BackupError::FolderOfAnother => conflict("FOLDER_OF_ANOTHER"),
        BackupError::FolderRefused => conflict("FOLDER_REFUSED"),
        BackupError::Damaged(_) => conflict("DAMAGED"),
        _ => {
            tracing::error!(%error, "Something is wrong with the backups");
            PluginError::internal()
        }
    }
}

fn busy() -> PluginError {
    PluginError::conflict("Wait until the server is done with another backup").with_code("BUSY")
}

#[derive(Debug, Serialize, Schema)]
pub struct MakeBackupResponse {
    /// Nothing if the server has begun. Otherwise there is not enough room.
    pub room: Option<RoomNeeded>,
}

/// Make a backup now. The server goes on with it by itself.
#[vespera::route(post, path = "/", tags = ["backup"])]
pub async fn make_backup(
    Extension(events): Extension<EventBus>,
    Extension(site): Extension<SiteBackups>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<MakeBackupResponse>, PluginError> {
    current.require_role("admin")?;
    let own = &site.backups;
    let working = own.begin(BackupWork::Making).ok_or_else(busy)?;
    let room = own.room_to_make(&site.database).await.map_err(refuse)?;
    if !room.is_enough() {
        let all = own.list().await.map_err(refuse)?;
        let record = own.record().await.map_err(refuse)?;
        let room = needed(&site, &all, &record, room).await?;
        return Ok(Json(MakeBackupResponse { room: Some(room) }));
    }
    let site = site.clone();
    tokio::spawn(async move {
        let made = site.make(events.database(), &seal, BackupKind::Manual).await;
        // Nobody has to wait for the rest.
        drop(working);
        let made = match made {
            Ok(made) => made,
            Err(error) => return tracing::error!(%error, "A backup failed"),
        };
        let own = BackupMade { actor: current.sub, made_at: made.made_at.to_rfc3339() };
        if let Err(error) = note(&events, &own).await {
            tracing::error!(?error, "Could not note who has made a backup");
        }
        if let Err(error) = site.backups.look_over(&made).await {
            tracing::error!(%error, "Could not look over the earlier backups");
        }
    });
    Ok(Json(MakeBackupResponse { room: None }))
}

async fn note(events: &EventBus, event: &impl yeollin_plugin::Event) -> PluginResult<()> {
    let mut transaction = events.begin().await?;
    transaction.emit(event).await?;
    Ok(transaction.commit().await?)
}

#[derive(Debug, Deserialize, Schema)]
pub struct SaveBackupSettingsRequest {
    /// Leave out what stays.
    pub automatic: Option<bool>,
    /// 7, 14, or 30
    pub keep: Option<u32>,
}

/// Choose when the server makes backups by itself. With a smaller number nothing goes before
/// the next one has worked.
#[vespera::route(patch, path = "/settings", tags = ["backup"])]
pub async fn save_backup_settings(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SaveBackupSettingsRequest>,
) -> Result<Json<BackupSettings>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let before = BackupSettings::read(transaction.connection()).await?;
    let after = BackupSettings {
        automatic: request.automatic.unwrap_or(before.automatic),
        keep: request.keep.unwrap_or(before.keep),
    }
    .checked()?;
    if after != before {
        after.save(transaction.connection()).await?;
        let value = |own: &BackupSettings| serde_json::to_value(own).unwrap_or_default();
        let changes = SettingChange::all(&value(&before), &value(&after));
        transaction.emit(&ScheduleChanged { actor: current.sub, changes }).await?;
    }
    transaction.commit().await?;
    Ok(Json(after))
}

#[derive(Debug, Serialize, Schema)]
pub struct BackupRoomResponse {
    /// What becomes free if someone deletes it, in bytes. Files that others have stay.
    pub frees: u64,
}

/// Tell what deleting a backup would bring.
#[vespera::route(get, path = "/{id}/room", tags = ["backup"])]
pub async fn read_backup_room(
    Extension(site): Extension<SiteBackups>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<BackupRoomResponse>, PluginError> {
    current.require_role("admin")?;
    let backup = site.backups.find(&id).await.map_err(refuse)?;
    let frees = site.backups.frees(vec![backup]).await.map_err(refuse)?;
    Ok(Json(BackupRoomResponse { frees }))
}

/// The backup that something was done to
#[derive(Debug, Serialize, Schema)]
pub struct BackupChosen {
    pub id: String,
}

/// Delete a backup. Nobody can go back to it anymore.
#[vespera::route(delete, path = "/{id}", tags = ["backup"])]
pub async fn delete_backup(
    Extension(events): Extension<EventBus>,
    Extension(site): Extension<SiteBackups>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<BackupChosen>, PluginError> {
    current.require_role("admin")?;
    let own = &site.backups;
    let _working = own.begin(BackupWork::Deleting).ok_or_else(busy)?;
    let backup = own.find(&id).await.map_err(refuse)?;
    own.delete(&id).await.map_err(refuse)?;
    let made_at = backup.made_at.to_rfc3339();
    note(&events, &BackupDeleted { actor: current.sub, made_at }).await?;
    Ok(Json(BackupChosen { id }))
}
