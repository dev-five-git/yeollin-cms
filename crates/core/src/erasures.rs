//! What must stay gone, even once someone restores a backup.
//!
//! A backup still has everyone who has left since it was made. The database that
//! comes back cannot tell, so the server keeps a list beside it, in the runtime
//! storage, that backups leave out. It has no personal data: only the ID of each
//! record, which is random and never used again, and what to do with it.
//!
//! Plugins call [`Erasure::remember`] in the transaction that erases something. The
//! list gets it after that, as one that was rolled back would otherwise make a restore
//! erase someone who is still there.

use std::time::Duration;

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    QueryFilter, QueryOrder, QuerySelect, Set,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;

use crate::{models::erasures, RuntimeStorage, StorageError};

/// Name of the list in the runtime storage.
const LIST: &str = "erasures";
/// How long something can wait for the list. Backups are far rarer than that.
const PAUSE: Duration = Duration::from_secs(60);
/// A night can erase more than fits into one query.
const AT_ONCE: u64 = 1_000;

/// Two at once would write the same ones twice.
static WRITING: Mutex<()> = Mutex::const_new(());

#[derive(Debug, thiserror::Error)]
pub enum ErasureError {
    #[error(transparent)]
    Database(#[from] DbErr),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("an erasure could not be written down: {0}")]
    Format(#[from] serde_json::Error),
}

/// Something that is gone, or that someone has left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Erasure {
    /// The plugin that has to do it again.
    pub owner: String,
    /// ID of the record. Only use random ones, which tell nothing about a person.
    pub record_id: String,
    /// What to do again, as the plugin knows it. Never personal data.
    pub note: Value,
    pub at: chrono::DateTime<chrono::FixedOffset>,
}

impl Erasure {
    pub fn new(owner: &str, record_id: &str, note: Value) -> Self {
        Self {
            owner: owner.to_string(),
            record_id: record_id.to_string(),
            note,
            at: chrono::Utc::now().into(),
        }
    }

    /// Keep it, in the transaction in which it happens.
    pub async fn remember(self, db: &impl ConnectionTrait) -> Result<(), DbErr> {
        erasures::ActiveModel {
            owner: Set(self.owner),
            record_id: Set(self.record_id),
            note: Set(self.note),
            created_at: Set(self.at),
            ..Default::default()
        }
        .insert(db)
        .await?;
        Ok(())
    }
}

impl From<erasures::Model> for Erasure {
    fn from(row: erasures::Model) -> Self {
        Self {
            owner: row.owner,
            record_id: row.record_id,
            note: row.note,
            at: row.created_at,
        }
    }
}

/// Move what the database remembers to the list. Answers how many there were.
///
/// If the server stops in between, the list has some of them twice, which does no harm.
pub async fn write_down_erasures(
    db: &DatabaseConnection,
    storage: &RuntimeStorage,
) -> Result<usize, ErasureError> {
    let _alone = WRITING.lock().await;
    let mut count = 0;
    loop {
        let next = erasures::Entity::find().order_by_asc(erasures::Column::Id).limit(AT_ONCE);
        let rows = next.all(db).await?;
        if rows.is_empty() {
            return Ok(count);
        }
        count += rows.len();
        let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
        let lines = rows
            .into_iter()
            .map(|row| serde_json::to_string(&Erasure::from(row)))
            .collect::<Result<Vec<_>, _>>()?;
        storage.append_lines(LIST, &lines).await?;
        erasures::Entity::delete_many()
            .filter(erasures::Column::Id.is_in(ids))
            .exec(db)
            .await?;
    }
}

/// Everything on the list, in the order in which it happened.
pub async fn read_erasures(storage: &RuntimeStorage) -> Result<Vec<Erasure>, ErasureError> {
    let lines = storage.read_lines(LIST).await?;
    Ok(lines
        .iter()
        .filter_map(|line| match serde_json::from_str(line) {
            Ok(erasure) => Some(erasure),
            // The server stopped while it wrote this one, and has written it again since.
            Err(error) => {
                tracing::warn!(%error, "Skipped a damaged line in the list of erasures");
                None
            }
        })
        .collect())
}

/// Keep the list up to date for as long as the server runs, from its start on.
pub fn start_erasure_list(
    db: DatabaseConnection,
    storage: RuntimeStorage,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(PAUSE);
        loop {
            interval.tick().await;
            if let Err(error) = write_down_erasures(&db, &storage).await {
                tracing::error!(%error, "Could not write down what was erased");
            }
        }
    })
}
