//! Typed event emission and transactional deferred delivery.

use std::{
    collections::HashSet, future::Future, net::IpAddr, pin::Pin, sync::Arc, time::Duration,
};

use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, DatabaseTransaction, DbBackend, DbErr,
    EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set, SqliteTransactionMode,
    TransactionOptions, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{sync::Notify, task::JoinHandle};

use crate::{content::contains, models::events, Seal};

tokio::task_local! {
    static INLINE_DISPATCH: ();
    static REQUEST_ADDRESS: IpAddr;
}

/// Answer a request in a way that the audit history learns where it came from.
///
/// The server wraps every request in this, so that no handler has to pass the
/// address on. Work that a handler spawns is not part of the request any more.
pub async fn requested_from<F: Future>(address: IpAddr, answer: F) -> F::Output {
    REQUEST_ADDRESS.scope(address, answer).await
}

const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(5 * 60);
const BATCH_SIZE: u64 = 100;
const MAX_ERROR_LENGTH: usize = 1_024;

/// Begin a transaction that is going to write.
///
/// SQLite would otherwise start with a read and refuse the first write at once
/// with "database is locked" if another connection has written in between. A
/// transaction that asks to write from the start waits for its turn.
pub(crate) async fn begin_write(db: &DatabaseConnection) -> Result<DatabaseTransaction, DbErr> {
    let sqlite = db.get_database_backend() == DbBackend::Sqlite;
    db.begin_with_options(TransactionOptions {
        sqlite_transaction_mode: sqlite.then_some(SqliteTransactionMode::Immediate),
        ..Default::default()
    })
    .await
}

/// A compile-time checked event payload.
///
/// Events stay typed at the write site and become JSON only after serialization
/// succeeds inside an [`EventTransaction`].
pub trait Event: Serialize + Send + Sync {
    const NAME: &'static str;
    /// Whether the event belongs in administrator-facing audit history.
    const AUDIT: bool = false;
    /// What the audit history keeps it for.
    const AUDIT_KIND: AuditKind = AuditKind::Change;

    /// Username of the administrator who did it. `None` for visitors and the server.
    fn actor(&self) -> Option<String> {
        None
    }

    /// What it was done to, in words that people search the audit history for.
    fn subject(&self) -> Option<String> {
        None
    }
}

/// What an audited event tells. The kinds are kept for different times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditKind {
    /// Someone signed in or tried to
    Access,
    /// Someone read, took out, or deleted personal data
    Personal,
    /// Someone changed content, settings, or accounts
    Change,
}

impl AuditKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Access => "access",
            Self::Personal => "personal",
            Self::Change => "change",
        }
    }
}

/// Persisted representation consumed by subscribers.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventEnvelope {
    pub id: i64,
    pub name: String,
    pub payload: Value,
    pub audit: bool,
    pub created_at: chrono::DateTime<chrono::FixedOffset>,
}

impl From<events::Model> for EventEnvelope {
    fn from(event: events::Model) -> Self {
        Self {
            id: event.id,
            name: event.name,
            payload: event.payload,
            audit: event.audit,
            created_at: event.created_at,
        }
    }
}

/// One record of the audit history.
///
/// Apart from [`EventEnvelope`], so that no subscriber passes on who did it from
/// which address.
#[derive(Clone, Debug)]
pub struct AuditRecord {
    pub id: i64,
    pub name: String,
    pub payload: Value,
    pub actor: Option<String>,
    /// What it was about, as the event called it.
    pub subject: Option<String>,
    pub address: Option<String>,
    pub created_at: chrono::DateTime<chrono::FixedOffset>,
}

impl From<events::Model> for AuditRecord {
    fn from(event: events::Model) -> Self {
        Self {
            id: event.id,
            name: event.name,
            payload: event.payload,
            actor: event.actor,
            subject: event.subject,
            address: event.address,
            created_at: event.created_at,
        }
    }
}

/// Which records of the audit history are asked for. All of them by default.
#[derive(Clone, Debug, Default)]
pub struct AuditFilter {
    pub kind: Option<AuditKind>,
    /// Names of the events, or none for every name.
    pub names: Vec<String>,
    pub actor: Option<String>,
    /// Part of the subject.
    pub search: Option<String>,
    /// Whole subjects that a search finds as well, such as the usernames of people
    /// whose name matches.
    pub or_subjects: Vec<String>,
    pub from: Option<chrono::DateTime<chrono::FixedOffset>>,
    /// The first moment that is too late.
    pub until: Option<chrono::DateTime<chrono::FixedOffset>>,
}

impl AuditFilter {
    fn condition(&self) -> Condition {
        let search = self.search.as_deref().map(|text| {
            Condition::any()
                .add(contains(events::Column::Subject, text))
                .add(events::Column::Subject.is_in(&self.or_subjects))
        });
        Condition::all()
            .add(events::Column::Audit.eq(true))
            .add_option(self.kind.map(|kind| events::Column::AuditKind.eq(kind.as_str())))
            .add_option(
                (!self.names.is_empty()).then(|| events::Column::Name.is_in(&self.names)),
            )
            .add_option(self.actor.as_deref().map(|actor| events::Column::Actor.eq(actor)))
            .add_option(search)
            .add_option(self.from.map(|from| events::Column::CreatedAt.gte(from)))
            .add_option(self.until.map(|until| events::Column::CreatedAt.lt(until)))
    }
}

/// Whether a subscriber runs before or after the action commits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubscriberMode {
    /// Runs inside the action transaction. Failure aborts the action.
    Inline,
    /// Runs from the persisted outbox only after the action commits.
    Deferred,
}

/// Future returned by an inline subscriber.
pub type InlineSubscriberFuture<'a> = Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send + 'a>>;

type InlineHandler = Arc<
    dyn for<'a> Fn(EventEnvelope, &'a DatabaseTransaction) -> InlineSubscriberFuture<'a>
        + Send
        + Sync,
>;
type DeferredHandler = Arc<
    dyn Fn(
            EventEnvelope,
            DatabaseConnection,
            Seal,
        ) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>
        + Send
        + Sync,
>;

#[derive(Clone)]
enum SubscriberCallback {
    Inline(InlineHandler),
    Deferred(DeferredHandler),
}

/// One plugin subscriber and its exact event-name filter.
#[derive(Clone)]
pub struct SubscriberRegistration {
    plugin_name: Option<&'static str>,
    name: &'static str,
    event_names: Vec<&'static str>,
    callback: SubscriberCallback,
}

impl SubscriberRegistration {
    /// Register an observe-only subscriber that shares the action transaction.
    ///
    /// Inline subscribers may only write through the supplied transaction. They
    /// must not perform network or filesystem I/O and cannot emit another event.
    pub fn inline<I, F>(name: &'static str, event_names: I, handler: F) -> Self
    where
        I: IntoIterator<Item = &'static str>,
        F: for<'a> Fn(EventEnvelope, &'a DatabaseTransaction) -> InlineSubscriberFuture<'a>
            + Send
            + Sync
            + 'static,
    {
        Self {
            plugin_name: None,
            name,
            event_names: event_names.into_iter().collect(),
            callback: SubscriberCallback::Inline(Arc::new(handler)),
        }
    }

    /// Register a subscriber delivered from the outbox after commit.
    pub fn deferred<I, F, Fut>(name: &'static str, event_names: I, handler: F) -> Self
    where
        I: IntoIterator<Item = &'static str>,
        F: Fn(EventEnvelope, DatabaseConnection) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self::deferred_with_seal(name, event_names, move |event, db, _| handler(event, db))
    }

    /// The same for a subscriber that needs secrets of its plugin.
    pub fn deferred_with_seal<I, F, Fut>(name: &'static str, event_names: I, handler: F) -> Self
    where
        I: IntoIterator<Item = &'static str>,
        F: Fn(EventEnvelope, DatabaseConnection, Seal) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self {
            plugin_name: None,
            name,
            event_names: event_names.into_iter().collect(),
            callback: SubscriberCallback::Deferred(Arc::new(move |event, db, seal| {
                Box::pin(handler(event, db, seal))
            })),
        }
    }

    /// Assign the owning plugin while application metadata is assembled.
    #[must_use]
    pub fn for_plugin(mut self, plugin_name: &'static str) -> Self {
        self.plugin_name = Some(plugin_name);
        self
    }

    pub fn mode(&self) -> SubscriberMode {
        match self.callback {
            SubscriberCallback::Inline(_) => SubscriberMode::Inline,
            SubscriberCallback::Deferred(_) => SubscriberMode::Deferred,
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    fn qualified_name(&self) -> Result<String, EventError> {
        let plugin = self.plugin_name.ok_or_else(|| {
            EventError::InvalidRegistration(format!(
                "subscriber `{}` is not assigned to a plugin",
                self.name
            ))
        })?;
        Ok(format!("{plugin}:{}", self.name))
    }

    fn matches(&self, event_name: &str) -> bool {
        self.event_names.is_empty() || self.event_names.contains(&event_name)
    }
}

/// Failures from event persistence or delivery.
#[derive(Debug, thiserror::Error)]
pub enum EventError {
    #[error("event payload could not be serialized: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error(transparent)]
    Database(#[from] sea_orm::DbErr),
    #[error("{mode:?} subscriber `{subscriber}` failed: {message}")]
    SubscriberFailed {
        subscriber: String,
        mode: SubscriberMode,
        message: String,
    },
    #[error("inline subscribers cannot emit events")]
    InlineEmission,
    #[error("event transaction cannot commit after a failed emit")]
    FailedTransaction,
    /// Carries the ID of what is there.
    #[error("the same request has already made `{0}`")]
    AlreadyMade(String),
    #[error("invalid subscriber registration: {0}")]
    InvalidRegistration(String),
}

struct EventBusInner {
    db: DatabaseConnection,
    subscribers: Vec<SubscriberRegistration>,
    notify: Notify,
    poll_interval: Duration,
}

/// Cloneable Axum extension for transactional event emission.
#[derive(Clone)]
pub struct EventBus {
    inner: Arc<EventBusInner>,
    seal: Seal,
}

impl EventBus {
    /// The database that the events are kept in.
    pub fn database(&self) -> &DatabaseConnection {
        &self.inner.db
    }

    pub fn new(
        db: DatabaseConnection,
        subscribers: impl IntoIterator<Item = SubscriberRegistration>,
    ) -> Result<Self, EventError> {
        Self::with_poll_interval(db, subscribers, DEFAULT_POLL_INTERVAL)
    }

    fn with_poll_interval(
        db: DatabaseConnection,
        subscribers: impl IntoIterator<Item = SubscriberRegistration>,
        poll_interval: Duration,
    ) -> Result<Self, EventError> {
        let subscribers: Vec<_> = subscribers.into_iter().collect();
        let mut names = HashSet::new();
        for subscriber in &subscribers {
            let name = subscriber.qualified_name()?;
            if !names.insert(name.clone()) {
                return Err(EventError::InvalidRegistration(format!(
                    "duplicate subscriber `{name}`"
                )));
            }
        }

        Ok(Self {
            inner: Arc::new(EventBusInner {
                db,
                subscribers,
                notify: Notify::new(),
                poll_interval,
            }),
            seal: Seal::default(),
        })
    }

    /// Let subscribers read secrets of their plugins.
    #[must_use]
    pub fn with_seal(self, seal: Seal) -> Self {
        Self { seal, ..self }
    }

    /// Begin the only transaction type that can emit an event.
    pub async fn begin(&self) -> Result<EventTransaction, EventError> {
        if INLINE_DISPATCH.try_with(|()| ()).is_ok() {
            return Err(EventError::InlineEmission);
        }
        Ok(EventTransaction {
            bus: self.clone(),
            transaction: Some(begin_write(&self.inner.db).await?),
            failed: false,
        })
    }

    async fn emit<E: Event>(
        &self,
        transaction: &DatabaseTransaction,
        event: &E,
    ) -> Result<EventEnvelope, EventError> {
        if INLINE_DISPATCH.try_with(|()| ()).is_ok() {
            return Err(EventError::InlineEmission);
        }

        let now = chrono::Utc::now();
        let stored = events::ActiveModel {
            name: Set(E::NAME.to_string()),
            payload: Set(serde_json::to_value(event)?),
            audit: Set(E::AUDIT),
            audit_kind: Set(E::AUDIT_KIND.as_str().to_string()),
            actor: Set(event.actor()),
            subject: Set(event.subject()),
            // Only for the audit history, and only of administrators and of those who try to
            // be one. People of the site leave no address.
            address: Set(REQUEST_ADDRESS.try_with(|address| address.to_string()).ok().filter(
                |_| E::AUDIT && (event.actor().is_some() || E::AUDIT_KIND == AuditKind::Access),
            )),
            created_at: Set(now.into()),
            processed_at: Set(None),
            delivery_attempts: Set(0),
            available_at: Set(now.into()),
            last_error: Set(None),
            ..Default::default()
        }
        .insert(transaction)
        .await?;
        let envelope = EventEnvelope::from(stored);

        for subscriber in self.inner.subscribers.iter().filter(|subscriber| {
            subscriber.mode() == SubscriberMode::Inline && subscriber.matches(E::NAME)
        }) {
            let SubscriberCallback::Inline(handler) = &subscriber.callback else {
                unreachable!("subscriber mode and callback must agree");
            };
            if let Err(error) = INLINE_DISPATCH
                .scope((), handler(envelope.clone(), transaction))
                .await
            {
                return Err(EventError::SubscriberFailed {
                    subscriber: subscriber.qualified_name()?,
                    mode: SubscriberMode::Inline,
                    message: error.to_string(),
                });
            }
        }

        Ok(envelope)
    }

    /// Deliver one bounded batch of committed outbox rows.
    ///
    /// Public for operational drains and deterministic integration tests. The
    /// normal runtime calls this from [`Self::start_drainer`].
    pub async fn drain_once(&self) -> Result<usize, EventError> {
        let now = chrono::Utc::now();
        let pending = events::Entity::find()
            .filter(events::Column::ProcessedAt.is_null())
            .filter(events::Column::AvailableAt.lte(now))
            .order_by_asc(events::Column::Id)
            .limit(BATCH_SIZE)
            .all(&self.inner.db)
            .await?;
        let mut processed = 0;

        for stored in pending {
            let envelope = EventEnvelope::from(stored.clone());
            let mut matched = false;
            let mut failure = None;

            for subscriber in self.inner.subscribers.iter().filter(|subscriber| {
                subscriber.mode() == SubscriberMode::Deferred && subscriber.matches(&envelope.name)
            }) {
                matched = true;
                let SubscriberCallback::Deferred(handler) = &subscriber.callback else {
                    unreachable!("subscriber mode and callback must agree");
                };
                if let Err(error) = handler(envelope.clone(), self.inner.db.clone(), self.seal.clone()).await {
                    let subscriber_name = subscriber.qualified_name()?;
                    tracing::warn!(
                        event_id = envelope.id,
                        event = %envelope.name,
                        subscriber = %subscriber_name,
                        error = %error,
                        "Deferred event subscriber failed"
                    );
                    failure = Some(format!("{subscriber_name}: {error}"));
                    break;
                }
            }

            let mut active: events::ActiveModel = stored.into();
            if matched {
                active.delivery_attempts = Set(envelope_attempts(&active) + 1);
            }

            if let Some(error) = failure {
                active.last_error = Set(Some(truncate_error(error)));
                let attempts = envelope_attempts(&active);
                active.available_at = Set((chrono::Utc::now()
                    + chrono::Duration::from_std(retry_delay(self.inner.poll_interval, attempts))
                        .unwrap_or_else(|_| chrono::Duration::seconds(1)))
                .into());
            } else {
                active.processed_at = Set(Some(chrono::Utc::now().into()));
                active.last_error = Set(None);
                processed += 1;
            }
            active.update(&self.inner.db).await?;
        }

        Ok(processed)
    }

    /// Read only events whose type opted into administrator-facing audit history.
    pub async fn audited_events(
        &self,
        offset: u64,
        limit: u64,
        filter: &AuditFilter,
    ) -> Result<(Vec<AuditRecord>, u64), EventError> {
        let query = events::Entity::find().filter(filter.condition());
        let total = query.clone().count(&self.inner.db).await?;
        let events = query
            .order_by_desc(events::Column::Id)
            .offset(offset)
            .limit(limit)
            .all(&self.inner.db)
            .await?
            .into_iter()
            .map(AuditRecord::from)
            .collect();
        Ok((events, total))
    }

    /// The names of all events in the audit history, each of them once.
    pub async fn audited_names(&self) -> Result<Vec<String>, EventError> {
        Ok(events::Entity::find()
            .select_only()
            .column(events::Column::Name)
            .distinct()
            .filter(events::Column::Audit.eq(true))
            .order_by_asc(events::Column::Name)
            .into_tuple()
            .all(&self.inner.db)
            .await?)
    }

    /// How many records match.
    pub async fn count_audited(&self, filter: &AuditFilter) -> Result<u64, EventError> {
        Ok(events::Entity::find()
            .filter(filter.condition())
            .count(&self.inner.db)
            .await?)
    }

    /// Make one persisted event immediately eligible for deferred delivery again.
    ///
    /// Administrative dead-letter tooling uses this after resetting its own
    /// subscriber state. The event payload is never rewritten.
    pub async fn requeue(&self, event_id: i64) -> Result<bool, EventError> {
        let Some(stored) = events::Entity::find_by_id(event_id)
            .one(&self.inner.db)
            .await?
        else {
            return Ok(false);
        };
        let mut active: events::ActiveModel = stored.into();
        active.processed_at = Set(None);
        active.delivery_attempts = Set(0);
        active.available_at = Set(chrono::Utc::now().into());
        active.last_error = Set(None);
        active.update(&self.inner.db).await?;
        self.wake();
        Ok(true)
    }

    /// Apply an audit retention cutoff without touching pending or non-audit rows.
    pub async fn purge_audited_before(
        &self,
        kind: AuditKind,
        cutoff: chrono::DateTime<chrono::FixedOffset>,
    ) -> Result<u64, EventError> {
        purge_audited_events_before(&self.inner.db, kind, cutoff).await
    }

    /// Start notify-driven delivery with polling as the correctness fallback.
    pub fn start_drainer(&self) -> JoinHandle<()> {
        let bus = self.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(bus.inner.poll_interval);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            loop {
                tokio::select! {
                    () = bus.inner.notify.notified() => {}
                    _ = interval.tick() => {}
                }
                if let Err(error) = bus.drain_once().await {
                    tracing::error!(%error, "Event outbox drain failed");
                }
            }
        })
    }

    fn wake(&self) {
        self.inner.notify.notify_one();
    }
}

/// Delete processed audit history of one kind older than `cutoff` while retaining
/// delivery state.
pub async fn purge_audited_events_before(
    db: &DatabaseConnection,
    kind: AuditKind,
    cutoff: chrono::DateTime<chrono::FixedOffset>,
) -> Result<u64, EventError> {
    Ok(events::Entity::delete_many()
        .filter(events::Column::Audit.eq(true))
        .filter(events::Column::AuditKind.eq(kind.as_str()))
        .filter(events::Column::ProcessedAt.is_not_null())
        .filter(events::Column::CreatedAt.lt(cutoff))
        .exec(db)
        .await?
        .rows_affected)
}

fn envelope_attempts(active: &events::ActiveModel) -> i32 {
    match &active.delivery_attempts {
        sea_orm::ActiveValue::Set(attempts) | sea_orm::ActiveValue::Unchanged(attempts) => {
            *attempts
        }
        sea_orm::ActiveValue::NotSet => 0,
    }
}

fn truncate_error(error: String) -> String {
    error.chars().take(MAX_ERROR_LENGTH).collect()
}

fn retry_delay(base: Duration, attempts: i32) -> Duration {
    let exponent = u32::try_from(attempts.saturating_sub(1))
        .unwrap_or_default()
        .min(31);
    base.saturating_mul(1_u32 << exponent).min(MAX_RETRY_DELAY)
}

/// An application transaction that records events and wakes delivery only after commit.
pub struct EventTransaction {
    bus: EventBus,
    transaction: Option<DatabaseTransaction>,
    failed: bool,
}

impl EventTransaction {
    /// Borrow the same transaction for the action's own database work.
    pub fn connection(&self) -> &DatabaseTransaction {
        self.transaction
            .as_ref()
            .expect("event transaction is unavailable after completion")
    }

    /// Serialize, persist, and run inline subscribers in this transaction.
    pub async fn emit<E: Event>(&mut self, event: &E) -> Result<EventEnvelope, EventError> {
        let result = self.bus.emit(self.connection(), event).await;
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    /// Commit the action and only then wake deferred subscribers.
    pub async fn commit(mut self) -> Result<(), EventError> {
        let transaction = self
            .transaction
            .take()
            .expect("event transaction cannot complete twice");
        if self.failed {
            transaction.rollback().await?;
            return Err(EventError::FailedTransaction);
        }

        transaction.commit().await?;
        self.bus.wake();
        Ok(())
    }

    /// Explicitly roll back without waking deferred delivery.
    pub async fn rollback(mut self) -> Result<(), EventError> {
        self.transaction
            .take()
            .expect("event transaction cannot complete twice")
            .rollback()
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        OnceLock,
    };

    use sea_orm::{ConnectionTrait, EntityTrait, Order, PaginatorTrait};

    use super::*;
    use crate::{
        migrate_core,
        models::{events, settings},
    };

    #[derive(Serialize)]
    struct TestEvent {
        value: &'static str,
    }

    impl Event for TestEvent {
        const NAME: &'static str = "test.happened";
    }

    #[derive(Serialize)]
    struct AuditedTestEvent;

    impl Event for AuditedTestEvent {
        const NAME: &'static str = "test.audited";
        const AUDIT: bool = true;

        fn actor(&self) -> Option<String> {
            Some("haneul".to_string())
        }

        fn subject(&self) -> Option<String> {
            Some("Spring_Festival 100%".to_string())
        }
    }

    #[derive(Serialize)]
    struct PersonalTestEvent;

    impl Event for PersonalTestEvent {
        const NAME: &'static str = "test.personal";
        const AUDIT: bool = true;
        const AUDIT_KIND: AuditKind = AuditKind::Personal;
    }

    async fn database() -> DatabaseConnection {
        let db = sea_orm::Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        db
    }

    /// The server and a command such as `auth recover-admin` share one file.
    #[tokio::test]
    async fn another_connection_can_write_between_a_read_and_a_write() {
        let path = std::env::temp_dir().join(format!("yeollin-events-{}.db", std::process::id()));
        let url = format!("sqlite://{}?mode=rwc", path.display());
        let server = sea_orm::Database::connect(&url).await.unwrap();
        migrate_core(&server).await.unwrap();
        let command = sea_orm::Database::connect(&url).await.unwrap();

        let command = EventBus::new(command, []).unwrap();
        let mut transaction = command.begin().await.unwrap();
        events::Entity::find()
            .all(transaction.connection())
            .await
            .unwrap();
        let other = tokio::spawn(async move {
            let bus = EventBus::new(server, []).unwrap();
            let mut transaction = bus.begin().await.unwrap();
            transaction.emit(&AuditedTestEvent).await.unwrap();
            transaction.commit().await.unwrap();
        });
        tokio::time::sleep(Duration::from_millis(200)).await;

        transaction.emit(&AuditedTestEvent).await.unwrap();
        transaction.commit().await.unwrap();
        other.await.unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn commit_persists_a_typed_event() {
        let db = database().await;
        let bus = EventBus::new(db.clone(), []).unwrap();
        let mut transaction = bus.begin().await.unwrap();

        transaction
            .emit(&TestEvent { value: "typed" })
            .await
            .unwrap();
        transaction.commit().await.unwrap();

        let stored = events::Entity::find().one(&db).await.unwrap().unwrap();
        assert_eq!(stored.name, TestEvent::NAME);
        assert_eq!(stored.payload, serde_json::json!({ "value": "typed" }));
        assert!(!stored.audit);
    }

    #[tokio::test]
    async fn audit_queries_and_retention_only_touch_marked_events() {
        let db = database().await;
        let bus = EventBus::new(db.clone(), []).unwrap();
        let mut transaction = bus.begin().await.unwrap();
        transaction
            .emit(&TestEvent { value: "noise" })
            .await
            .unwrap();
        transaction.emit(&PersonalTestEvent).await.unwrap();
        transaction.emit(&AuditedTestEvent).await.unwrap();
        transaction.commit().await.unwrap();

        let everything = AuditFilter::default();
        let (audited, total) = bus.audited_events(0, 20, &everything).await.unwrap();
        assert_eq!(total, 2);
        assert_eq!(audited[0].name, AuditedTestEvent::NAME);
        let names = bus.audited_names().await.unwrap();
        assert_eq!(names, [AuditedTestEvent::NAME, PersonalTestEvent::NAME]);

        let cutoff = (chrono::Utc::now() + chrono::Duration::minutes(1)).into();
        let purge = |kind| bus.purge_audited_before(kind, cutoff);
        assert_eq!(
            purge(AuditKind::Change).await.unwrap(),
            0,
            "retention must not discard an undelivered outbox row"
        );
        assert_eq!(bus.drain_once().await.unwrap(), 3);
        assert_eq!(purge(AuditKind::Access).await.unwrap(), 0);
        assert_eq!(purge(AuditKind::Change).await.unwrap(), 1);
        let remaining = events::Entity::find().all(&db).await.unwrap();
        let names: Vec<_> = remaining.iter().map(|event| event.name.as_str()).collect();
        assert_eq!(names, [TestEvent::NAME, PersonalTestEvent::NAME]);
    }

    #[tokio::test]
    async fn only_the_audit_history_learns_where_a_request_came_from() {
        let db = database().await;
        let bus = EventBus::new(db.clone(), []).unwrap();
        let write = async || {
            let mut transaction = bus.begin().await.unwrap();
            transaction.emit(&TestEvent { value: "form" }).await.unwrap();
            transaction.emit(&AuditedTestEvent).await.unwrap();
            // Nobody of the site has to do with the history of the administrators.
            transaction.emit(&PersonalTestEvent).await.unwrap();
            transaction.commit().await.unwrap();
        };
        requested_from("203.0.113.24".parse().unwrap(), write()).await;
        write().await;

        let stored = events::Entity::find().all(&db).await.unwrap();
        let addresses: Vec<_> = stored.iter().map(|event| event.address.as_deref()).collect();
        assert_eq!(addresses, [None, Some("203.0.113.24"), None, None, None, None]);
    }

    #[tokio::test]
    async fn the_audit_history_is_narrowed_down() {
        let db = database().await;
        let bus = EventBus::new(db.clone(), []).unwrap();
        let mut transaction = bus.begin().await.unwrap();
        transaction.emit(&PersonalTestEvent).await.unwrap();
        transaction.emit(&AuditedTestEvent).await.unwrap();
        transaction.commit().await.unwrap();
        let now = chrono::Utc::now();
        let search = |text: &str| AuditFilter {
            search: Some(text.to_string()),
            ..Default::default()
        };

        for (filter, expected) in [
            (AuditFilter { kind: Some(AuditKind::Personal), ..Default::default() }, 1),
            (AuditFilter { kind: Some(AuditKind::Access), ..Default::default() }, 0),
            (AuditFilter { names: vec!["test.audited".into()], ..Default::default() }, 1),
            (AuditFilter { actor: Some("haneul".into()), ..Default::default() }, 1),
            (AuditFilter { actor: Some("seojun".into()), ..Default::default() }, 0),
            (AuditFilter { until: Some(now.into()), ..Default::default() }, 2),
            (AuditFilter { from: Some(now.into()), ..Default::default() }, 0),
            (search("festival"), 1),
            (search("g_f"), 1),
            (search("0%"), 1),
            (search("n_g"), 0),
            (AuditFilter { or_subjects: vec!["Spring_Festival 100%".into()], ..search("하늘") }, 1),
        ] {
            assert_eq!(bus.count_audited(&filter).await.unwrap(), expected, "{filter:?}");
        }
    }

    #[tokio::test]
    async fn inline_failure_forces_the_transaction_to_roll_back() {
        let db = database().await;
        let subscriber = SubscriberRegistration::inline(
            "required-write",
            [TestEvent::NAME],
            |_event, transaction| {
                Box::pin(async move {
                    settings::ActiveModel {
                        plugin_name: Set("inline-proof".to_string()),
                        value: Set(serde_json::json!({ "written": true })),
                        updated_at: Set(chrono::Utc::now().into()),
                    }
                    .insert(transaction)
                    .await?;
                    anyhow::bail!("write failed")
                })
            },
        )
        .for_plugin("test-plugin");
        let bus = EventBus::new(db.clone(), [subscriber]).unwrap();
        let mut transaction = bus.begin().await.unwrap();

        let error = transaction
            .emit(&TestEvent { value: "rollback" })
            .await
            .unwrap_err();
        assert!(matches!(error, EventError::SubscriberFailed { .. }));
        assert!(matches!(
            transaction.commit().await,
            Err(EventError::FailedTransaction)
        ));
        assert_eq!(events::Entity::find().count(&db).await.unwrap(), 0);
        assert_eq!(settings::Entity::find().count(&db).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn deferred_delivery_is_woken_only_after_commit() {
        let db = database().await;
        let delivered = Arc::new(AtomicUsize::new(0));
        let delivered_for_handler = Arc::clone(&delivered);
        let subscriber =
            SubscriberRegistration::deferred("counter", [TestEvent::NAME], move |_event, _db| {
                let delivered = Arc::clone(&delivered_for_handler);
                async move {
                    delivered.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                }
            })
            .for_plugin("test-plugin");
        let bus = EventBus::with_poll_interval(db, [subscriber], Duration::from_secs(60)).unwrap();
        let drainer = bus.start_drainer();
        let mut transaction = bus.begin().await.unwrap();
        transaction
            .emit(&TestEvent { value: "deferred" })
            .await
            .unwrap();

        assert_eq!(delivered.load(Ordering::SeqCst), 0);
        transaction.commit().await.unwrap();
        tokio::time::timeout(Duration::from_secs(1), async {
            while delivered.load(Ordering::SeqCst) == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        drainer.abort();
        assert_eq!(delivered.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn polling_recovers_committed_rows_without_a_wake_listener() {
        let db = database().await;
        let delivered = Arc::new(AtomicUsize::new(0));
        let delivered_for_handler = Arc::clone(&delivered);
        let subscriber = SubscriberRegistration::deferred(
            "poll-counter",
            [TestEvent::NAME],
            move |_event, _db| {
                let delivered = Arc::clone(&delivered_for_handler);
                async move {
                    delivered.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                }
            },
        )
        .for_plugin("test-plugin");
        let mut transaction = EventBus::new(db.clone(), [])
            .unwrap()
            .begin()
            .await
            .unwrap();
        transaction
            .emit(&TestEvent { value: "poll" })
            .await
            .unwrap();
        transaction.commit().await.unwrap();

        let recovery =
            EventBus::with_poll_interval(db, [subscriber], Duration::from_millis(10)).unwrap();
        let drainer = recovery.start_drainer();
        tokio::time::timeout(Duration::from_secs(1), async {
            while delivered.load(Ordering::SeqCst) == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        drainer.abort();
        assert_eq!(delivered.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_upgrade_forgets_addresses_in_failures() {
        let db = database().await;
        let kept = "webhooks:deliver: webhook delivery failed: 홈페이지: Endpoint returned HTTP 503";
        let told = "webhooks:deliver: webhook delivery failed: 메신저: error sending request for url (https://hooks.example.com/T0/secret)";
        for text in [kept, told] {
            let now = chrono::Utc::now();
            events::ActiveModel {
                name: Set("test.happened".to_string()),
                payload: Set(serde_json::json!({})),
                available_at: Set(now.into()),
                created_at: Set(now.into()),
                last_error: Set(Some(text.to_string())),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
        }
        let migration: serde_json::Value = serde_json::from_str(include_str!(
            "../migrations/0011_forget_addresses_in_failures.vespertide.json"
        ))
        .unwrap();
        db.execute_unprepared(migration["actions"][0]["sql"].as_str().unwrap()).await.unwrap();
        let left = events::Entity::find().order_by(events::Column::Id, Order::Asc).all(&db).await;
        let left: Vec<_> = left.unwrap().into_iter().map(|event| event.last_error).collect();
        assert_eq!(left, [Some(kept.to_string()), None]);
    }

    #[tokio::test]
    async fn a_failed_deferred_delivery_stays_in_the_outbox() {
        let db = database().await;
        let subscriber = SubscriberRegistration::deferred(
            "failing-delivery",
            [TestEvent::NAME],
            |_event, _db| async { anyhow::bail!("temporary failure") },
        )
        .for_plugin("test-plugin");
        let bus = EventBus::new(db.clone(), [subscriber]).unwrap();
        let mut transaction = bus.begin().await.unwrap();
        transaction
            .emit(&TestEvent { value: "retry" })
            .await
            .unwrap();
        transaction.commit().await.unwrap();

        assert_eq!(bus.drain_once().await.unwrap(), 0);
        let stored = events::Entity::find().one(&db).await.unwrap().unwrap();
        assert!(stored.processed_at.is_none());
        assert_eq!(stored.delivery_attempts, 1);
        assert!(stored.last_error.unwrap().contains("temporary failure"));
    }

    #[tokio::test]
    async fn an_administrator_can_requeue_a_persisted_event() {
        let db = database().await;
        let bus = EventBus::new(db.clone(), []).unwrap();
        let mut transaction = bus.begin().await.unwrap();
        let emitted = transaction
            .emit(&TestEvent { value: "manual" })
            .await
            .unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(bus.drain_once().await.unwrap(), 1);

        assert!(bus.requeue(emitted.id).await.unwrap());
        let stored = events::Entity::find_by_id(emitted.id)
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert!(stored.processed_at.is_none());
        assert_eq!(stored.delivery_attempts, 0);
        assert!(stored.last_error.is_none());
        assert!(!bus.requeue(i64::MAX).await.unwrap());
    }

    #[tokio::test]
    async fn inline_subscribers_cannot_start_a_nested_event_transaction() {
        let db = database().await;
        let holder = Arc::new(OnceLock::<EventBus>::new());
        let holder_for_handler = Arc::clone(&holder);
        let refused = Arc::new(AtomicBool::new(false));
        let refused_for_handler = Arc::clone(&refused);
        let subscriber = SubscriberRegistration::inline(
            "no-recursion",
            [TestEvent::NAME],
            move |_event, _transaction| {
                let bus = holder_for_handler.get().unwrap().clone();
                let refused = Arc::clone(&refused_for_handler);
                Box::pin(async move {
                    if matches!(bus.begin().await, Err(EventError::InlineEmission)) {
                        refused.store(true, Ordering::SeqCst);
                        Ok(())
                    } else {
                        anyhow::bail!("nested emission was not refused")
                    }
                })
            },
        )
        .for_plugin("test-plugin");
        let bus = EventBus::new(db, [subscriber]).unwrap();
        holder.set(bus.clone()).ok().unwrap();
        let mut transaction = bus.begin().await.unwrap();

        transaction
            .emit(&TestEvent { value: "outer" })
            .await
            .unwrap();
        transaction.commit().await.unwrap();

        assert!(refused.load(Ordering::SeqCst));
    }

    #[test]
    fn duplicate_subscriber_names_are_rejected_per_plugin() {
        let first = SubscriberRegistration::deferred("same", [], |_event, _db| async { Ok(()) })
            .for_plugin("test-plugin");
        let second = SubscriberRegistration::deferred("same", [], |_event, _db| async { Ok(()) })
            .for_plugin("test-plugin");
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let db = runtime.block_on(database());

        assert!(matches!(
            EventBus::new(db, [first, second]),
            Err(EventError::InvalidRegistration(_))
        ));
    }

    #[test]
    fn deferred_retries_back_off_exponentially_and_are_capped() {
        let base = Duration::from_secs(1);
        assert_eq!(retry_delay(base, 1), Duration::from_secs(1));
        assert_eq!(retry_delay(base, 2), Duration::from_secs(2));
        assert_eq!(retry_delay(base, 3), Duration::from_secs(4));
        assert_eq!(retry_delay(base, 20), MAX_RETRY_DELAY);
    }
}
