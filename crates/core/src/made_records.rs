//! What requests have made, so that one that comes again makes nothing else.
//!
//! When only the answer gets lost, a screen cannot tell whether the server has done what it
//! asked for. It sends the same number again then, and [`EventTransaction::expect_new`]
//! refuses with the ID of what is there already. The database only has these IDs: a copy of
//! the answer would keep personal data after someone has erased the record.

use std::{future::Future, time::Duration};

use sea_orm::{
    sea_query::OnConflict, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, Set,
};

use crate::{models::made_records, EventError, EventTransaction};

tokio::task_local! {
    static REQUEST_NUMBER: String;
}

/// People do not press a button again after that.
const KEPT: chrono::Duration = chrono::Duration::days(7);
const EXPIRY_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Answer a request that has this number.
///
/// The server wraps every request with one in this, so that no handler has to pass it on.
pub async fn requested_as<F: Future>(number: String, answer: F) -> F::Output {
    REQUEST_NUMBER.scope(number, answer).await
}

/// Let work that a handler spawns be part of the same request.
///
/// A new task knows nothing of the request, so what it makes would not be found when the
/// request comes again.
pub fn in_same_request<F: Future>(work: F) -> impl Future<Output = F::Output> {
    let number = REQUEST_NUMBER.try_with(Clone::clone).ok();
    async move {
        match number {
            Some(number) => REQUEST_NUMBER.scope(number, work).await,
            None => work.await,
        }
    }
}

/// Something that the same request has made before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub record_id: String,
    pub at: chrono::DateTime<chrono::FixedOffset>,
}

impl EventTransaction {
    /// Fails with [`EventError::AlreadyMade`] if this request has come before and made
    /// something of this kind. Call it before anything is checked that would refuse a second one.
    pub async fn expect_new(&self, kind: &str, actor: &str) -> Result<(), EventError> {
        match self.made_before(kind, actor).await? {
            Some(made) => Err(EventError::AlreadyMade(made.record_id)),
            None => Ok(()),
        }
    }

    /// What this request has made already, for one that can go on with it.
    pub async fn made_before(&self, kind: &str, actor: &str) -> Result<Option<Made>, DbErr> {
        let Ok(number) = REQUEST_NUMBER.try_with(Clone::clone) else {
            return Ok(None);
        };
        let id = (number, actor.to_string(), kind.to_string());
        let made = made_records::Entity::find_by_id(id).one(self.connection()).await?;
        Ok(made.map(|made| Made { record_id: made.record_id, at: made.created_at }))
    }

    /// Remember what this request has made, together with it. The last one counts.
    pub async fn made(&self, kind: &str, actor: &str, record_id: &str) -> Result<(), DbErr> {
        let Ok(number) = REQUEST_NUMBER.try_with(Clone::clone) else {
            return Ok(());
        };
        let made = made_records::ActiveModel {
            number: Set(number),
            actor: Set(actor.to_string()),
            kind: Set(kind.to_string()),
            record_id: Set(record_id.to_string()),
            created_at: Set(chrono::Utc::now().into()),
        };
        let mut again = OnConflict::columns([
            made_records::Column::Number,
            made_records::Column::Actor,
            made_records::Column::Kind,
        ]);
        again.update_columns([made_records::Column::RecordId, made_records::Column::CreatedAt]);
        made_records::Entity::insert(made)
            .on_conflict(again)
            .exec_without_returning(self.connection())
            .await?;
        Ok(())
    }
}

/// Forget the requests that nobody sends again. Answers how many there were.
pub async fn forget_old_requests(db: &DatabaseConnection) -> Result<u64, DbErr> {
    let gone = made_records::Entity::delete_many()
        .filter(made_records::Column::CreatedAt.lt(chrono::Utc::now() - KEPT))
        .exec(db)
        .await?;
    Ok(gone.rows_affected)
}

/// Do that now and then, for as long as the server runs.
pub fn start_request_expiry(db: DatabaseConnection) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(EXPIRY_INTERVAL);
        loop {
            interval.tick().await;
            if let Err(error) = forget_old_requests(&db).await {
                tracing::error!(%error, "Could not forget old requests");
            }
        }
    })
}
