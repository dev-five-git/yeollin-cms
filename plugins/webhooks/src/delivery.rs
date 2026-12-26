//! Deferred, signed delivery for committed event envelopes.

use std::{
    fmt::Write,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

use anyhow::Context;
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{redirect::Policy, Url};
use sea_orm::{
    sea_query::Expr, ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection,
    DatabaseTransaction, DbErr, EntityTrait, QueryFilter, QueryOrder, Set, UpdateMany,
};
use sha2::Sha256;
use yeollin_plugin::{
    yeollin_core::Erasure, EventEnvelope, InlineSubscriberFuture, JobContext, Seal,
};

use crate::{
    models::{deliveries, endpoints},
    outgoing::Message,
};

pub(crate) const STATUS_PENDING: &str = "pending";
pub(crate) const STATUS_DELIVERED: &str = "delivered";
pub(crate) const STATUS_DEAD_LETTER: &str = "dead_letter";
pub(crate) const MAX_ATTEMPTS: i32 = 5;
const ID_BYTES: usize = 16;

/// Why a delivery failed. History and outbox keep nothing but its name, because what
/// the network says may contain the address, which is as good as a password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    /// The endpoint did not answer in time.
    Timeout,
    /// There is no connection to the host.
    Unreachable,
    /// There is no such host.
    UnknownHost,
    /// The host is in a private network, which the endpoint may not use.
    PrivateAddress,
    /// The endpoint answered with another status than success.
    Status,
    /// Webhooks do not send the event any more.
    NotSent,
    /// The endpoint was turned off while the delivery waited for another attempt.
    TurnedOff,
    /// The endpoint no longer asks for the event.
    EventRemoved,
    /// Someone has to enter the secret again, as the server has got another signing key.
    SecretUnreadable,
    /// Nothing was going to send it any more.
    Interrupted,
    /// Someone went back to a backup, and it has been sent since that was made.
    Restored,
    Failed,
}

impl Reason {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Timeout => "timeout",
            Self::Unreachable => "unreachable",
            Self::UnknownHost => "unknown_host",
            Self::PrivateAddress => "private_address",
            Self::Status => "status",
            Self::NotSent => "not_sent",
            Self::TurnedOff => "turned_off",
            Self::EventRemoved => "event_removed",
            Self::SecretUnreadable => "secret_unreadable",
            Self::Interrupted => "interrupted",
            Self::Restored => "restored",
            Self::Failed => "failed",
        }
    }
}

/// Notes who is to hear of an event, in the transaction that it happens in. Whoever is
/// added, turned on, or asks for it later does not hear of it any more, and a server
/// that stops halfway leaves nobody out.
pub(crate) fn note_receivers<'a>(
    event: EventEnvelope,
    transaction: &'a DatabaseTransaction,
) -> InlineSubscriberFuture<'a> {
    Box::pin(async move {
        let Some(message) = message_of(&event) else {
            return Ok(());
        };
        let enabled = endpoints::Entity::find()
            .filter(endpoints::Column::Enabled.eq(true))
            .all(transaction)
            .await?;
        for endpoint in enabled {
            if asks_for(&endpoint, &message.name) {
                note_delivery(transaction, &endpoint, &message).await?;
            }
        }
        Ok(())
    })
}

/// Nothing for an event that stays inside.
fn message_of(event: &EventEnvelope) -> Option<Message> {
    Message::from_event(event).unwrap_or_else(|error| {
        // Recorded by an earlier version, without the values that are told now.
        tracing::warn!(event_id = event.id, event = %event.name, %error, "Event cannot be sent to webhooks");
        None
    })
}

/// Sends an event to those who have not got it yet.
pub(crate) async fn deliver_event(
    event: EventEnvelope,
    db: DatabaseConnection,
    seal: Seal,
) -> anyhow::Result<()> {
    let Some(message) = message_of(&event) else {
        return give_up(&db, event.id, Reason::NotSent, None).await;
    };
    let waiting = deliveries::Entity::find()
        .filter(deliveries::Column::EventId.eq(message.id))
        .filter(deliveries::Column::Status.eq(STATUS_PENDING))
        .order_by_asc(deliveries::Column::CreatedAt)
        .all(&db)
        .await?;
    let mut retryable_failures = Vec::new();

    for delivery in waiting {
        let Some(endpoint) = endpoints::Entity::find_by_id(&delivery.webhook_id)
            .one(&db)
            .await?
        else {
            continue;
        };
        let secret = seal.open(&secret_of(&endpoint.id), &endpoint.secret);
        let stopped = if !endpoint.enabled {
            Some(Reason::TurnedOff)
        } else if !asks_for(&endpoint, &message.name) {
            Some(Reason::EventRemoved)
        } else if secret.is_err() {
            tracing::warn!(webhook_id = %endpoint.id, "Someone has to enter the secret of a webhook again");
            Some(Reason::SecretUnreadable)
        } else {
            None
        };
        if let Some(reason) = stopped {
            give_up(&db, message.id, reason, Some(&endpoint.id)).await?;
            continue;
        }

        let attempt = delivery.attempts.saturating_add(1);
        let now = chrono::Utc::now();
        let result = send(&endpoint, &secret.unwrap_or_default(), &delivery.id, &message).await;
        let mut active: deliveries::ActiveModel = delivery.into();
        active.attempts = Set(attempt);
        active.updated_at = Set(now.into());

        match result {
            Ok(status) => {
                active.status = Set(STATUS_DELIVERED.to_string());
                active.response_status = Set(Some(i32::from(status.as_u16())));
                active.last_error = Set(None);
                active.delivered_at = Set(Some(now.into()));
            }
            Err(failure) => {
                let reason = failure.reason.name();
                active.response_status = Set(failure.response_status);
                active.last_error = Set(Some(reason.to_string()));
                active.delivered_at = Set(None);
                let gave_up = attempt >= MAX_ATTEMPTS;
                tracing::warn!(
                    delivery_id = %active_id(&active),
                    webhook_id = %endpoint.id,
                    event_id = message.id,
                    attempts = attempt,
                    reason,
                    detail = %failure.detail,
                    gave_up,
                    "Webhook delivery failed"
                );
                if gave_up {
                    active.status = Set(STATUS_DEAD_LETTER.to_string());
                } else {
                    active.status = Set(STATUS_PENDING.to_string());
                    retryable_failures.push(format!("{}: {reason}", endpoint.name));
                }
            }
        }
        active.update(&db).await?;
    }

    if retryable_failures.is_empty() {
        Ok(())
    } else {
        anyhow::bail!("webhook delivery failed: {}", retryable_failures.join("; "))
    }
}

/// Ends the deliveries of an event that wait for another attempt: those of one endpoint,
/// or all of them.
async fn give_up(
    db: &DatabaseConnection,
    event_id: i64,
    reason: Reason,
    endpoint: Option<&str>,
) -> anyhow::Result<()> {
    let mut waiting = end(reason).filter(deliveries::Column::EventId.eq(event_id));
    if let Some(id) = endpoint {
        waiting = waiting.filter(deliveries::Column::WebhookId.eq(id));
    }
    waiting.exec(db).await?;
    Ok(())
}

fn end(reason: Reason) -> UpdateMany<deliveries::Entity> {
    deliveries::Entity::update_many()
        .col_expr(deliveries::Column::Status, Expr::value(STATUS_DEAD_LETTER))
        .col_expr(deliveries::Column::LastError, Expr::value(reason.name()))
        .filter(deliveries::Column::Status.eq(STATUS_PENDING))
}

/// What the seal of a secret is for.
pub(crate) fn secret_of(webhook_id: &str) -> String {
    format!("webhooks/{webhook_id}/secret")
}

/// Earlier versions stored the secrets as they are.
pub(crate) async fn seal_secrets(context: JobContext) -> anyhow::Result<()> {
    let JobContext { db, seal, .. } = context;
    for endpoint in endpoints::Entity::find().all(&db).await? {
        if Seal::is_sealed(&endpoint.secret) {
            continue;
        }
        let sealed = seal.seal(&secret_of(&endpoint.id), &endpoint.secret)?;
        // Someone may have changed it in the meantime.
        endpoints::Entity::update_many()
            .col_expr(endpoints::Column::Secret, Expr::value(sealed))
            .filter(endpoints::Column::Id.eq(&endpoint.id))
            .filter(endpoints::Column::Secret.eq(&endpoint.secret))
            .exec(&db)
            .await?;
        tracing::info!(webhook_id = %endpoint.id, "The secret of a webhook is stored encrypted now");
    }
    Ok(())
}

pub(crate) async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    end_interrupted(&db).await
}

/// Receivers have what the backup still wanted to send.
pub(crate) async fn after_restore(
    context: JobContext,
    _erased: Vec<Erasure>,
) -> anyhow::Result<()> {
    let ended = end(Reason::Restored).exec(&context.db).await?.rows_affected;
    if ended > 0 {
        tracing::warn!(ended, "Ended webhook deliveries that the backup still wanted to send");
    }
    Ok(())
}

/// Earlier versions left deliveries waiting that nothing was going to send, for example
/// because their endpoint had been turned off.
async fn end_interrupted(db: &DatabaseConnection) -> anyhow::Result<()> {
    let ended = end(Reason::Interrupted)
        .filter(Expr::cust(
            "event_id NOT IN (SELECT id FROM events WHERE processed_at IS NULL)",
        ))
        .exec(db)
        .await?
        .rows_affected;
    if ended > 0 {
        tracing::warn!(ended, "Ended webhook deliveries that nothing was going to send");
    }
    Ok(())
}

async fn note_delivery(
    db: &impl ConnectionTrait,
    endpoint: &endpoints::Model,
    message: &Message,
) -> Result<deliveries::Model, DbErr> {
    let now = chrono::Utc::now();
    deliveries::ActiveModel {
        id: Set(random_id()),
        webhook_id: Set(endpoint.id.clone()),
        event_id: Set(message.id),
        event_name: Set(message.name.clone()),
        status: Set(STATUS_PENDING.to_string()),
        attempts: Set(0),
        response_status: Set(None),
        last_error: Set(None),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
        delivered_at: Set(None),
    }
    .insert(db)
    .await
}

async fn send(
    endpoint: &endpoints::Model,
    secret: &str,
    delivery_id: &str,
    message: &Message,
) -> Result<reqwest::StatusCode, DeliveryFailure> {
    let url = validate_url(&endpoint.url).map_err(DeliveryFailure::unexpected)?;
    let resolved = resolve_and_validate(&url, endpoint.allow_private_networks).await?;
    let host = url
        .host_str()
        .ok_or_else(|| DeliveryFailure::unexpected("Webhook URL has no host"))?;
    let mut client =
        reqwest::Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(
                u64::try_from(endpoint.timeout_seconds).unwrap_or(1),
            ));
    if ip_of(&url).is_none() {
        client = client.resolve_to_addrs(host, &resolved);
    }
    let client = client.build()?;
    let body = serde_json::to_vec(message).map_err(DeliveryFailure::unexpected)?;
    let signature = signature(secret, &body).map_err(DeliveryFailure::unexpected)?;
    let response = client
        .post(url)
        .header("content-type", "application/json")
        .header("user-agent", "Yeollin-CMS-Webhooks/1.0")
        .header("x-yeollin-event", &message.name)
        .header("x-yeollin-delivery", delivery_id)
        .header("x-yeollin-signature", format!("sha256={signature}"))
        .body(body)
        .send()
        .await?;
    let status = response.status();
    if status.is_success() {
        Ok(status)
    } else {
        Err(DeliveryFailure {
            reason: Reason::Status,
            response_status: Some(i32::from(status.as_u16())),
            detail: format!("The endpoint answered {}", status.as_u16()),
        })
    }
}

pub(crate) fn validate_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value.trim()).map_err(|_| "URL must be absolute".to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("URL must use http or https".to_string());
    }
    if url.host_str().is_none() {
        return Err("URL must include a host".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("URL must not contain credentials".to_string());
    }
    if url.fragment().is_some() {
        return Err("URL must not contain a fragment".to_string());
    }
    Ok(url)
}

/// Whether the address itself names a private network. A name may still turn out to be
/// in one when it is looked up.
pub(crate) fn is_private(url: &Url) -> bool {
    ip_of(url).map_or_else(
        || {
            url.host_str()
                .is_some_and(|name| name == "localhost" || name.ends_with(".localhost"))
        },
        blocked_ip,
    )
}

/// The host, if it is a number instead of a name. Those of IPv6 are in brackets.
fn ip_of(url: &Url) -> Option<IpAddr> {
    url.host_str()?.trim_matches(['[', ']']).parse().ok()
}

async fn resolve_and_validate(
    url: &Url,
    allow_private: bool,
) -> Result<Vec<SocketAddr>, DeliveryFailure> {
    let host = url
        .host_str()
        .ok_or_else(|| DeliveryFailure::unexpected("URL has no host"))?;
    let port = url
        .port_or_known_default()
        .ok_or_else(|| DeliveryFailure::unexpected("URL has no usable port"))?;
    let addresses: Vec<_> = if let Some(ip) = ip_of(url) {
        vec![SocketAddr::new(ip, port)]
    } else {
        tokio::net::lookup_host((host, port))
            .await
            .map_err(|error| DeliveryFailure::new(Reason::UnknownHost, error))?
            .collect()
    };
    if addresses.is_empty() {
        return Err(DeliveryFailure::new(Reason::UnknownHost, "The host has no addresses"));
    }
    if !allow_private && addresses.iter().any(|address| blocked_ip(address.ip())) {
        return Err(DeliveryFailure::new(
            Reason::PrivateAddress,
            "The host is at a private, loopback, or link-local address",
        ));
    }
    Ok(addresses)
}

fn blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => blocked_ipv4(ip),
        IpAddr::V6(ip) => blocked_ipv6(ip),
    }
}

fn blocked_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_broadcast()
}

fn blocked_ipv6(ip: Ipv6Addr) -> bool {
    let octets = ip.octets();
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_unicast_link_local()
        || octets[0] & 0xfe == 0xfc
        || ip.to_ipv4_mapped().is_some_and(blocked_ipv4)
}

fn asks_for(endpoint: &endpoints::Model, event_name: &str) -> bool {
    match serde_json::from_value::<Vec<String>>(endpoint.event_names.clone()) {
        Ok(names) => names.iter().any(|name| name == event_name),
        Err(error) => {
            tracing::error!(%error, webhook_id = %endpoint.id, "Stored webhook filter is invalid");
            false
        }
    }
}

fn signature(secret: &str, body: &[u8]) -> anyhow::Result<String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
        .context("webhook secret could not initialize HMAC")?;
    mac.update(body);
    Ok(mac
        .finalize()
        .into_bytes()
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            let _ = write!(output, "{byte:02x}");
            output
        }))
}

fn random_id() -> String {
    rand::random::<[u8; ID_BYTES]>().iter().fold(
        String::with_capacity(ID_BYTES * 2),
        |mut output, byte| {
            let _ = write!(output, "{byte:02x}");
            output
        },
    )
}

fn active_id(active: &deliveries::ActiveModel) -> &str {
    match &active.id {
        sea_orm::ActiveValue::Set(id) | sea_orm::ActiveValue::Unchanged(id) => id,
        sea_orm::ActiveValue::NotSet => "unknown",
    }
}

struct DeliveryFailure {
    reason: Reason,
    response_status: Option<i32>,
    /// For the server log, so it must not contain the address either.
    detail: String,
}

impl DeliveryFailure {
    fn new(reason: Reason, detail: impl ToString) -> Self {
        Self {
            reason,
            response_status: None,
            detail: detail.to_string(),
        }
    }

    fn unexpected(detail: impl ToString) -> Self {
        Self::new(Reason::Failed, detail)
    }
}

impl From<reqwest::Error> for DeliveryFailure {
    fn from(error: reqwest::Error) -> Self {
        let reason = if error.is_timeout() {
            Reason::Timeout
        } else if error.is_connect() {
            Reason::Unreachable
        } else {
            Reason::Failed
        };
        Self::new(reason, format!("{:#}", anyhow::Error::from(error.without_url())))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicU16, Ordering},
        Arc,
    };

    use axum::{
        body::Bytes,
        extract::State,
        http::{HeaderMap, StatusCode},
        routing::post,
        Router,
    };
    use rstest::rstest;
    use sea_orm::{PaginatorTrait, TransactionTrait};
    use tokio::{sync::mpsc, task::JoinHandle};

    use super::*;

    #[derive(Debug)]
    struct CapturedRequest {
        headers: HeaderMap,
        body: Vec<u8>,
    }

    #[derive(Clone)]
    struct ReceiverState {
        status: Arc<AtomicU16>,
        delay: Duration,
        captured: mpsc::UnboundedSender<CapturedRequest>,
    }

    async fn capture(
        State(state): State<ReceiverState>,
        headers: HeaderMap,
        body: Bytes,
    ) -> StatusCode {
        if !state.delay.is_zero() {
            tokio::time::sleep(state.delay).await;
        }
        let _ = state.captured.send(CapturedRequest {
            headers,
            body: body.to_vec(),
        });
        StatusCode::from_u16(state.status.load(Ordering::SeqCst)).unwrap()
    }

    async fn receiver(
        status: StatusCode,
        delay: Duration,
    ) -> (
        String,
        Arc<AtomicU16>,
        mpsc::UnboundedReceiver<CapturedRequest>,
        JoinHandle<()>,
    ) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (captured, received) = mpsc::unbounded_channel();
        let status = Arc::new(AtomicU16::new(status.as_u16()));
        let state = ReceiverState {
            status: Arc::clone(&status),
            delay,
            captured,
        };
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                Router::new()
                    .route("/hook", post(capture))
                    .with_state(state),
            )
            .await
            .unwrap();
        });
        (format!("http://{address}/hook"), status, received, server)
    }

    async fn database() -> DatabaseConnection {
        let db = sea_orm::Database::connect("sqlite::memory:").await.unwrap();
        yeollin_plugin::yeollin_core::migrate_core(&db).await.unwrap();
        let metadata = crate::metadata();
        (metadata.on_init.as_ref().unwrap())(db.clone())
            .await
            .unwrap();
        db
    }

    async fn endpoint(
        db: &DatabaseConnection,
        id: &str,
        url: String,
        event_names: &[&str],
        allow_private: bool,
        timeout_seconds: i32,
    ) {
        let now = chrono::Utc::now();
        endpoints::ActiveModel {
            id: Set(id.to_string()),
            name: Set(format!("Endpoint {id}")),
            url: Set(url),
            secret: Set("0123456789abcdef0123456789abcdef".to_string()),
            event_names: Set(serde_json::json!(event_names)),
            allow_private_networks: Set(allow_private),
            timeout_seconds: Set(timeout_seconds),
            enabled: Set(true),
            created_at: Set(now.into()),
            updated_at: Set(now.into()),
        }
        .insert(db)
        .await
        .unwrap();
    }

    /// Something that has just happened, with everyone noted who is to hear of it.
    async fn happened(db: &DatabaseConnection, id: i64, name: &str) -> EventEnvelope {
        let transaction = db.begin().await.unwrap();
        note_receivers(event(id, name), &transaction).await.unwrap();
        transaction.commit().await.unwrap();
        event(id, name)
    }

    fn event(id: i64, name: &str) -> EventEnvelope {
        EventEnvelope {
            id,
            name: name.to_string(),
            payload: serde_json::json!({
                "id": "f1", "reference": "r1", "originalName": "안내문.pdf",
            }),
            audit: true,
            created_at: chrono::Utc::now().into(),
        }
    }

    #[test]
    fn hmac_signature_is_stable() {
        assert_eq!(
            signature("secret", b"body").unwrap(),
            "dc46983557fea127b43af721467eb9b3fde2338fe3e14f51952aa8478c13d355"
        );
    }

    #[test]
    fn blocks_non_public_address_classes() {
        for address in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.1.1",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(
                blocked_ip(address.parse().unwrap()),
                "did not block {address}"
            );
        }
        assert!(!blocked_ip("1.1.1.1".parse().unwrap()));
        assert!(!blocked_ip("2606:4700:4700::1111".parse().unwrap()));
    }

    #[test]
    fn webhook_urls_exclude_ambiguous_authorities() {
        assert!(validate_url("https://example.com/hooks?id=1").is_ok());
        for invalid in [
            "ftp://example.com/hook",
            "https://user:pass@example.com/hook",
            "https://example.com/hook#fragment",
            "/relative",
        ] {
            assert!(validate_url(invalid).is_err(), "accepted {invalid}");
        }
    }

    #[tokio::test]
    async fn exact_filter_delivers_a_signed_envelope_once() {
        let db = database().await;
        let (url, _status, mut received, server) =
            receiver(StatusCode::NO_CONTENT, Duration::ZERO).await;
        endpoint(&db, "matching", url.clone(), &["media.deleted"], true, 2).await;
        endpoint(&db, "filtered", url.clone(), &["media.uploaded"], true, 2).await;
        endpoint(&db, "nothing chosen", url, &[], true, 2).await;
        let envelope = happened(&db, 41, "media.deleted").await;

        deliver_event(envelope.clone(), db.clone(), Seal::default()).await.unwrap();
        let captured = tokio::time::timeout(Duration::from_secs(1), received.recv())
            .await
            .unwrap()
            .unwrap();
        let message = Message::from_event(&envelope).unwrap().unwrap();
        assert_eq!(captured.body, serde_json::to_vec(&message).unwrap());
        assert_eq!(captured.headers["x-yeollin-event"], "media.deleted");
        assert!(
            captured.headers["x-yeollin-delivery"]
                .to_str()
                .unwrap()
                .len()
                == ID_BYTES * 2
        );
        let expected = format!(
            "sha256={}",
            signature("0123456789abcdef0123456789abcdef", &captured.body).unwrap()
        );
        assert_eq!(captured.headers["x-yeollin-signature"], expected);
        assert!(received.try_recv().is_err());
        assert_eq!(deliveries::Entity::find().count(&db).await.unwrap(), 1);

        deliver_event(envelope, db, Seal::default()).await.unwrap();
        assert!(
            received.try_recv().is_err(),
            "successful delivery was resent"
        );
        server.abort();
    }

    #[tokio::test]
    async fn failures_stop_retrying_in_the_dead_letter_state() {
        let db = database().await;
        let (url, _status, mut received, server) =
            receiver(StatusCode::SERVICE_UNAVAILABLE, Duration::ZERO).await;
        endpoint(&db, "failing", url, &["media.deleted"], true, 2).await;
        let envelope = happened(&db, 42, "media.deleted").await;

        for attempt in 1..=MAX_ATTEMPTS {
            let result = deliver_event(envelope.clone(), db.clone(), Seal::default()).await;
            assert_eq!(result.is_err(), attempt < MAX_ATTEMPTS);
            received.recv().await.unwrap();
        }
        let delivery = deliveries::Entity::find().one(&db).await.unwrap().unwrap();
        assert_eq!(delivery.status, STATUS_DEAD_LETTER);
        assert_eq!(delivery.attempts, MAX_ATTEMPTS);
        assert_eq!(delivery.response_status, Some(503));

        deliver_event(envelope, db, Seal::default()).await.unwrap();
        assert!(received.try_recv().is_err(), "dead letter was sent again");
        server.abort();
    }

    #[tokio::test]
    async fn local_addresses_require_the_explicit_opt_out() {
        let db = database().await;
        let (url, _status, mut received, server) =
            receiver(StatusCode::NO_CONTENT, Duration::ZERO).await;
        endpoint(&db, "blocked", url, &["media.deleted"], false, 2).await;

        let first = happened(&db, 43, "media.deleted").await;
        let error = deliver_event(first, db.clone(), Seal::default())
            .await
            .unwrap_err();
        assert!(error.to_string().ends_with(": private_address"), "{error}");
        assert!(received.try_recv().is_err());
        let delivery = deliveries::Entity::find().one(&db).await.unwrap().unwrap();
        assert_eq!(delivery.status, STATUS_PENDING);
        assert_eq!(delivery.attempts, 1);
        server.abort();
    }

    #[rstest]
    #[case::closed("http://127.0.0.1:9/hook/secret-token?key=secret-token", "unreachable")]
    #[case::unknown("http://no-such-host.invalid/secret-token", "unknown_host")]
    #[case::not_http("mailto:secret-token", "failed")]
    #[tokio::test]
    async fn a_failure_does_not_tell_the_address(#[case] url: &str, #[case] reason: &str) {
        let db = database().await;
        endpoint(&db, "failing", url.to_string(), &["media.deleted"], true, 1).await;
        let first = happened(&db, 46, "media.deleted").await;
        let error = deliver_event(first, db.clone(), Seal::default()).await.unwrap_err();
        assert_eq!(error.to_string(), format!("webhook delivery failed: Endpoint failing: {reason}"));
        let delivery = deliveries::Entity::find().one(&db).await.unwrap().unwrap();
        assert_eq!(delivery.last_error.as_deref(), Some(reason));

        let endpoint = endpoints::Entity::find().one(&db).await.unwrap().unwrap();
        let message = Message::from_event(&event(46, "media.deleted")).unwrap().unwrap();
        let failure = send(&endpoint, "secret", "delivery", &message).await.unwrap_err();
        assert!(!failure.detail.contains("secret-token"), "{}", failure.detail);
    }

    #[rstest]
    #[case::turned_off("UPDATE webhook_endpoints SET enabled = FALSE", "turned_off")]
    #[case::other_events(
        "UPDATE webhook_endpoints SET event_names = '[\"media.uploaded\"]'",
        "event_removed"
    )]
    #[tokio::test]
    async fn nothing_waits_for_an_endpoint_that_does_not_ask(
        #[case] change: &str,
        #[case] reason: &str,
    ) {
        let db = database().await;
        let (url, _status, mut received, server) =
            receiver(StatusCode::SERVICE_UNAVAILABLE, Duration::ZERO).await;
        endpoint(&db, "changed", url, &["media.deleted"], true, 2).await;
        let first = happened(&db, 47, "media.deleted").await;
        assert!(deliver_event(first, db.clone(), Seal::default()).await.is_err());
        received.recv().await.unwrap();

        db.execute_unprepared(change).await.unwrap();
        deliver_event(event(47, "media.deleted"), db.clone(), Seal::default()).await.unwrap();
        assert!(received.try_recv().is_err());
        let delivery = deliveries::Entity::find().one(&db).await.unwrap().unwrap();
        assert_eq!(delivery.status, STATUS_DEAD_LETTER);
        assert_eq!(delivery.last_error.as_deref(), Some(reason));
        assert_eq!(delivery.attempts, 1);
        server.abort();
    }

    #[tokio::test]
    async fn the_upgrade_notes_who_is_to_hear_of_what_has_not_been_sent() {
        let db = database().await;
        let asks = &["content.updated", "media.deleted"];
        endpoint(&db, "asks", "https://example.com".to_string(), asks, true, 2).await;
        endpoint(&db, "off", "https://example.com".to_string(), asks, true, 2).await;
        db.execute_unprepared("UPDATE webhook_endpoints SET enabled = FALSE WHERE id = 'off'")
            .await
            .unwrap();
        for (number, name, payload, attempts, processed) in [
            (1, "media.deleted", "{}", 0, "NULL"),
            (2, "content.languages_changed", r#"{"content":{"status":"published"}}"#, 0, "NULL"),
            // A draft, one that was tried already, one that is done, and another event.
            (3, "content.updated", r#"{"content":{"status":"draft"}}"#, 0, "NULL"),
            (4, "media.deleted", "{}", 1, "NULL"),
            (5, "media.deleted", "{}", 1, "'2026-01-01T00:00:00+00:00'"),
            (6, "media.uploaded", "{}", 0, "NULL"),
        ] {
            db.execute_unprepared(&format!(
                "INSERT INTO events (id, name, payload, audit, created_at, processed_at, delivery_attempts, available_at) VALUES ({number}, '{name}', '{payload}', FALSE, '2026-01-01T00:00:00+00:00', {processed}, {attempts}, '2026-01-01T00:00:00+00:00')"
            ))
            .await
            .unwrap();
        }
        let migration: serde_json::Value = serde_json::from_str(include_str!(
            "../migrations/0003_keep_only_the_kind_of_a_failure.vespertide.json"
        ))
        .unwrap();
        for _ in 0..2 {
            db.execute_unprepared(migration["actions"][1]["sql"].as_str().unwrap()).await.unwrap();
        }
        let noted = deliveries::Entity::find().order_by_asc(deliveries::Column::EventId);
        let noted = noted.all(&db).await.unwrap();
        let noted: Vec<_> = noted
            .iter()
            .map(|one| (one.event_id, one.webhook_id.as_str(), one.event_name.as_str()))
            .collect();
        assert_eq!(noted, [(1, "asks", "media.deleted"), (2, "asks", "content.updated")]);
    }

    #[tokio::test]
    async fn only_what_the_outbox_still_has_waits_after_a_start() {
        let db = database().await;
        endpoint(&db, "one", "https://example.com".to_string(), &[], true, 2).await;
        let endpoint = endpoints::Entity::find().one(&db).await.unwrap().unwrap();
        for (number, processed) in [(1, "NULL"), (2, "'2026-01-01T00:00:00+00:00'")] {
            db.execute_unprepared(&format!(
                "INSERT INTO events (id, name, payload, audit, created_at, processed_at, delivery_attempts, available_at) VALUES ({number}, 'media.deleted', '{{}}', FALSE, '2026-01-01T00:00:00+00:00', {processed}, 1, '2026-01-01T00:00:00+00:00')"
            ))
            .await
            .unwrap();
        }
        // The third event is not there any more.
        for number in 1..=3 {
            let message = Message::from_event(&event(number, "media.deleted")).unwrap().unwrap();
            note_delivery(&db, &endpoint, &message).await.unwrap();
        }
        end_interrupted(&db).await.unwrap();
        let found = deliveries::Entity::find().order_by_asc(deliveries::Column::EventId);
        let found = found.all(&db).await.unwrap();
        let found: Vec<_> = found
            .iter()
            .map(|one| (one.status.as_str(), one.last_error.as_deref()))
            .collect();
        let ended = (STATUS_DEAD_LETTER, Some("interrupted"));
        assert_eq!(found, [(STATUS_PENDING, None), ended, ended]);
    }

    #[rstest]
    #[case::private("http://192.168.0.10/hook", true)]
    #[case::loopback("http://[::1]:8080/hook", true)]
    #[case::localhost("http://localhost:3000/hook", true)]
    #[case::public("https://example.com/hook", false)]
    #[case::public_number("https://1.1.1.1/hook", false)]
    fn addresses_name_private_networks(#[case] url: &str, #[case] expected: bool) {
        assert_eq!(is_private(&Url::parse(url).unwrap()), expected);
    }

    #[tokio::test]
    async fn the_upgrade_forgets_addresses() {
        let db = database().await;
        let kept = [
            ("error sending request for url (https://hooks.example.com/T0/secret)", "unreachable"),
            ("Endpoint returned HTTP 503", "status"),
            ("Could not resolve `hooks.example.com`", "unknown_host"),
            (
                "Webhook host resolves to a private, loopback, or link-local address",
                "private_address",
            ),
            ("This event is no longer sent to webhooks", "not_sent"),
            ("URL must be absolute", "failed"),
        ];
        for (number, (text, _)) in (1..).zip(kept) {
            let message = Message::from_event(&event(number, "media.deleted")).unwrap().unwrap();
            endpoint(&db, &number.to_string(), "https://example.com".to_string(), &[], false, 2)
                .await;
            let endpoint = endpoints::Entity::find_by_id(number.to_string()).one(&db).await;
            let endpoint = endpoint.unwrap().unwrap();
            let delivery = note_delivery(&db, &endpoint, &message).await.unwrap();
            let mut delivery: deliveries::ActiveModel = delivery.into();
            delivery.last_error = Set(Some(text.to_string()));
            delivery.update(&db).await.unwrap();
        }
        let migration: serde_json::Value = serde_json::from_str(include_str!(
            "../migrations/0003_keep_only_the_kind_of_a_failure.vespertide.json"
        ))
        .unwrap();
        db.execute_unprepared(migration["actions"][0]["sql"].as_str().unwrap()).await.unwrap();
        let found = deliveries::Entity::find()
            .order_by_asc(deliveries::Column::EventId)
            .all(&db)
            .await
            .unwrap();
        let reasons: Vec<_> = found.iter().filter_map(|one| one.last_error.as_deref()).collect();
        assert_eq!(reasons, kept.map(|(_, reason)| reason));
    }

    #[tokio::test]
    async fn sending_again_reaches_only_those_who_were_to_hear_of_it() {
        let db = database().await;
        let (url, _status, mut received, server) =
            receiver(StatusCode::NO_CONTENT, Duration::ZERO).await;
        endpoint(&db, "asked", "http://127.0.0.1:9/hook".to_string(), &["media.deleted"], true, 1)
            .await;
        endpoint(&db, "off", url.clone(), &["media.deleted"], true, 2).await;
        endpoint(&db, "other events", url.clone(), &["media.uploaded"], true, 2).await;
        db.execute_unprepared("UPDATE webhook_endpoints SET enabled = FALSE WHERE id = 'off'")
            .await
            .unwrap();
        happened(&db, 48, "media.deleted").await;
        assert!(deliver_event(event(48, "media.deleted"), db.clone(), Seal::default()).await.is_err());

        // Between two attempts, and then before someone sends it again.
        endpoint(&db, "added later", url, &["media.deleted"], true, 2).await;
        db.execute_unprepared(
            "UPDATE webhook_endpoints SET enabled = TRUE, event_names = '[\"media.deleted\"]'",
        )
        .await
        .unwrap();
        for _ in 2..=MAX_ATTEMPTS {
            let _ = deliver_event(event(48, "media.deleted"), db.clone(), Seal::default()).await;
        }
        db.execute_unprepared("UPDATE webhook_deliveries SET status = 'pending', attempts = 0")
            .await
            .unwrap();
        let _ = deliver_event(event(48, "media.deleted"), db.clone(), Seal::default()).await;
        assert!(received.try_recv().is_err(), "a webhook from later heard of it");
        assert_eq!(deliveries::Entity::find().count(&db).await.unwrap(), 1);
        server.abort();
    }

    #[tokio::test]
    async fn per_delivery_timeout_is_enforced() {
        let db = database().await;
        let (url, _status, _received, server) =
            receiver(StatusCode::NO_CONTENT, Duration::from_secs(3)).await;
        endpoint(&db, "slow", url, &["media.deleted"], true, 1).await;
        let started = tokio::time::Instant::now();

        let first = happened(&db, 44, "media.deleted").await;
        let error = deliver_event(first, db, Seal::default()).await.unwrap_err();
        assert!(error.to_string().ends_with(": timeout"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(2));
        server.abort();
    }

    #[tokio::test]
    async fn an_event_that_stays_inside_is_not_retried() {
        let db = database().await;
        let (url, status, mut received, server) =
            receiver(StatusCode::SERVICE_UNAVAILABLE, Duration::ZERO).await;
        endpoint(
            &db,
            "old",
            url,
            &["media.deleted", "auth.user.created"],
            true,
            2,
        )
        .await;
        let first = happened(&db, 45, "media.deleted").await;
        assert!(deliver_event(first, db.clone(), Seal::default())
            .await
            .is_err());
        received.recv().await.unwrap();

        status.store(204, Ordering::SeqCst);
        deliver_event(event(45, "auth.user.created"), db.clone(), Seal::default())
            .await
            .unwrap();
        assert!(received.try_recv().is_err());
        let delivery = deliveries::Entity::find().one(&db).await.unwrap().unwrap();
        assert_eq!(delivery.status, STATUS_DEAD_LETTER);
        assert_eq!(delivery.last_error.as_deref(), Some("not_sent"));
        server.abort();
    }

    #[tokio::test]
    async fn the_upgrade_leaves_only_events_that_may_be_sent() {
        // Those of that time. Nobody has agreed to send what came later.
        let all: &[&str] = &[
            "content.deleted",
            "content.published",
            "content.unpublished",
            "content.updated",
            "forms.submitted",
            "media.deleted",
            "media.uploaded",
        ];
        let endpoints_before: [(&str, Vec<&str>, &[&str], bool); 4] = [
            ("everything", vec![], all, true),
            (
                "inside",
                vec!["auth.user.created", "memo.created"],
                &[],
                false,
            ),
            (
                "changes",
                vec![
                    "content.translation_saved",
                    "content.updated",
                    "content.created",
                ],
                &["content.updated"],
                true,
            ),
            (
                "chosen",
                vec!["media.uploaded", "forms.submitted"],
                &["forms.submitted", "media.uploaded"],
                true,
            ),
        ];
        let db = database().await;
        for (id, names, _, _) in &endpoints_before {
            endpoint(
                &db,
                id,
                "https://example.com/hook".to_string(),
                names,
                false,
                2,
            )
            .await;
        }
        let migration: serde_json::Value = serde_json::from_str(include_str!(
            "../migrations/0002_send_only_public_events.vespertide.json"
        ))
        .unwrap();
        for action in migration["actions"].as_array().unwrap() {
            db.execute_unprepared(action["sql"].as_str().unwrap())
                .await
                .unwrap();
        }
        for (id, _, names, enabled) in endpoints_before {
            let after = endpoints::Entity::find_by_id(id)
                .one(&db)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(after.event_names, serde_json::json!(names), "{id}");
            assert_eq!(after.enabled, enabled, "{id}");
        }
    }
}
