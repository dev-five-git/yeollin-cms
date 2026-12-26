//! A backup on its way to someone, who has to say why.
//!
//! Browsers save what a link leads to, however large it is, but a link has no reason. So the
//! reason comes first, and brings a link that works once.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{body::Body, extract::Path, http::Response, Extension, Json};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    download::download,
    yeollin_core::{random_id, SiteBackups},
    Authorize, CurrentUser, EventBus, PluginError, PluginResult,
};

use super::{note, refuse};
use crate::audit::{BackupDownloaded, DownloadReason};

const MAX_DETAIL_CHARS: usize = 200;
const LASTS: Duration = Duration::from_secs(5 * 60);
const BUFFER: usize = 256 * 1024;

struct Link {
    backup: String,
    /// Username. The link is of no use to anyone else.
    who: String,
    until: Instant,
}

static LINKS: LazyLock<Mutex<HashMap<String, Link>>> = LazyLock::new(Mutex::default);

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DownloadBackupRequest {
    pub reason: DownloadReason,
    /// In your own words. Leave out names and contacts, as it stays.
    pub reason_detail: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct DownloadBackupResponse {
    /// Leads to the file, once and within five minutes
    pub address: String,
}

/// Get a link to a backup as one file. The activity log keeps the reason.
#[vespera::route(post, path = "/{id}", tags = ["backup"])]
pub async fn download_backup(
    Extension(events): Extension<EventBus>,
    Extension(site): Extension<SiteBackups>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<DownloadBackupRequest>,
) -> Result<Json<DownloadBackupResponse>, PluginError> {
    current.require_role("admin")?;
    let reason_detail = checked(request.reason, request.reason_detail)?;
    let own = &site.backups;
    let backup = own.find(&id).await.map_err(refuse)?;
    if own.record().await.map_err(refuse)?.damaged.contains(&id) {
        return Err(PluginError::conflict("The backup is damaged").with_code("DAMAGED"));
    }
    let who = current.sub;
    let made_at = backup.made_at.to_rfc3339();
    let event =
        BackupDownloaded { actor: who.clone(), made_at, reason: request.reason, reason_detail };
    note(&events, &event).await?;
    let (link, now) = (random_id(), Instant::now());
    let mut links = LINKS.lock().unwrap_or_else(PoisonError::into_inner);
    links.retain(|_, link| link.until > now);
    links.insert(link.clone(), Link { backup: id, who, until: now + LASTS });
    Ok(Json(DownloadBackupResponse { address: format!("/api/backup/downloads/files/{link}") }))
}

fn checked(reason: DownloadReason, detail: Option<String>) -> PluginResult<Option<String>> {
    let detail = detail.unwrap_or_default().trim().to_string();
    if detail.chars().count() > MAX_DETAIL_CHARS {
        return Err(PluginError::invalid_fields([("reasonDetail", "tooLong")]));
    }
    if detail.is_empty() && reason == DownloadReason::Other {
        return Err(PluginError::invalid_fields([("reasonDetail", "missing")]));
    }
    Ok((!detail.is_empty()).then_some(detail))
}

/// The file behind a link that came with a reason.
#[vespera::route(get, path = "/files/{link}", tags = ["backup"])]
pub async fn read_backup_file(
    Extension(site): Extension<SiteBackups>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(link): Path<String>,
) -> Result<Response<Body>, PluginError> {
    current.require_role("admin")?;
    let id = {
        let mut links = LINKS.lock().unwrap_or_else(PoisonError::into_inner);
        let is_theirs =
            links.get(&link).is_some_and(|own| own.who == current.sub && own.until > Instant::now());
        is_theirs.then(|| links.remove(&link)).flatten().map(|own| own.backup)
    };
    let id = id.ok_or_else(|| PluginError::not_found("This link does not work anymore"))?;
    let (backup, packed) = site.backups.pack(&id).await.map_err(refuse)?;
    let made = Clock::read(events.database()).await?.shown(backup.made_at);
    let made: String = made.replace(' ', "-").chars().filter(|char| *char != ':').collect();
    let size = i64::try_from(packed.size).unwrap_or(i64::MAX);
    let (mut to, from) = tokio::io::duplex(BUFFER);
    tokio::spawn(async move {
        // It ends too early then, which browsers tell from the size.
        if let Err(error) = packed.write(&mut to).await {
            tracing::warn!(%error, "Someone did not get all of a backup");
        }
    });
    download(from, &format!("yeollin-backup-{made}.tar"), "application/x-tar", size, "no-store")
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::moving(DownloadReason::Move, None, Some(None))]
    #[case::with_words(DownloadReason::Keep, Some(" on a disk "), Some(Some("on a disk")))]
    #[case::other(DownloadReason::Other, Some("a test"), Some(Some("a test")))]
    #[case::other_without_words(DownloadReason::Other, Some("  "), None)]
    #[case::too_long(DownloadReason::Move, Some(&*"가".repeat(201)), None)]
    fn everyone_says_why(
        #[case] reason: DownloadReason,
        #[case] detail: Option<&str>,
        #[case] expected: Option<Option<&str>>,
    ) {
        let found = checked(reason, detail.map(String::from)).ok();
        assert_eq!(found, expected.map(|detail| detail.map(String::from)));
    }
}
