//! Administrator webhook configuration and delivery history APIs.

use std::fmt::Write;

use axum::{extract::Query, Extension, Json};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, Order,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{Authorize, CurrentUser, EventBus, PluginError, Seal};

use crate::{
    audit::{short_address, Configured, WebhookCreated, WebhookDeleted, WebhookUpdated},
    delivery::{
        is_private, secret_of, validate_url, MAX_ATTEMPTS, STATUS_DEAD_LETTER, STATUS_DELIVERED,
        STATUS_PENDING,
    },
    models::{deliveries, endpoints},
    outgoing::EVENT_NAMES,
};

const DEFAULT_PAGE_SIZE: u64 = 25;
const MAX_PAGE_SIZE: u64 = 100;
const ID_BYTES: usize = 16;
const MIN_SECRET_BYTES: usize = 32;
const MAX_SECRET_BYTES: usize = 512;
const MAX_NAME_CHARS: usize = 100;
const MAX_URL_CHARS: usize = 2_048;
const MIN_TIMEOUT_SECONDS: i32 = 1;
const MAX_TIMEOUT_SECONDS: i32 = 30;

/// What the list shows. Anyone with the whole address of a messenger can post there,
/// so only [`WebhookResponse`] has it.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct WebhookSummary {
    pub id: String,
    pub name: String,
    /// The host and the last letters, such as `hooks.example.com/…a1b2`.
    pub address: String,
    pub event_names: Vec<String>,
    pub enabled: bool,
    /// Whether someone has to enter the secret again, as the server has got another
    /// `JWT_SECRET`. Nothing is sent until then.
    pub needs_secret: bool,
    /// How many deliveries are in the history.
    pub deliveries: u64,
    pub latest_delivery: Option<DeliveryResponse>,
}

impl WebhookSummary {
    async fn of(
        seal: &Seal,
        connection: &impl ConnectionTrait,
        model: endpoints::Model,
    ) -> Result<Self, PluginError> {
        let history = deliveries::Entity::find()
            .filter(deliveries::Column::WebhookId.eq(&model.id))
            .order_by(deliveries::Column::CreatedAt, Order::Desc)
            .order_by(deliveries::Column::EventId, Order::Desc);
        Ok(Self {
            deliveries: history.clone().count(connection).await?,
            latest_delivery: history.one(connection).await?.map(DeliveryResponse::from),
            event_names: event_names(&model)?,
            address: short_address(&model.url),
            needs_secret: seal.open(&secret_of(&model.id), &model.secret).is_err(),
            id: model.id,
            name: model.name,
            enabled: model.enabled,
        })
    }
}

/// Everything about an endpoint except its secret, which nobody can read again.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct WebhookResponse {
    pub id: String,
    pub name: String,
    pub url: String,
    pub event_names: Vec<String>,
    pub allow_private_networks: bool,
    pub timeout_seconds: i32,
    pub enabled: bool,
}

fn event_names(model: &endpoints::Model) -> Result<Vec<String>, PluginError> {
    serde_json::from_value(model.event_names.clone()).map_err(|error| {
        tracing::error!(%error, webhook_id = %model.id, "Stored webhook filter is invalid");
        PluginError::internal()
    })
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListWebhooksResponse {
    pub webhooks: Vec<WebhookSummary>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreateWebhookRequest {
    pub name: String,
    pub url: String,
    pub secret: String,
    /// At least one of `content.published`, `content.unpublished`,
    /// `content.updated`, `content.deleted`, `forms.submitted`,
    /// `inquiries.received`, `media.uploaded`, and `media.deleted`.
    #[serde(default)]
    #[schema(default = "[]")]
    pub event_names: Vec<String>,
    #[serde(default)]
    pub allow_private_networks: bool,
    #[serde(default = "default_timeout_seconds")]
    pub timeout_seconds: i32,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

/// What is left out stays as it is.
#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeWebhookRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub secret: Option<String>,
    /// At least one, as when creating the endpoint.
    #[serde(default)]
    pub event_names: Option<Vec<String>>,
    #[serde(default)]
    pub allow_private_networks: Option<bool>,
    #[serde(default)]
    pub timeout_seconds: Option<i32>,
    /// Only an endpoint with events can be turned on.
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteWebhookResponse {
    pub success: bool,
    pub deleted_id: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryResponse {
    pub id: String,
    pub webhook_id: String,
    pub event_id: i64,
    pub event_name: String,
    pub status: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub response_status: Option<i32>,
    /// Why the last attempt failed: `timeout`, `unreachable`, `unknown_host`,
    /// `private_address`, `status`, `not_sent` for events that webhooks do not send any
    /// more, or `failed`. While it waited for another attempt, the endpoint was
    /// `turned_off` or got the `event_removed`, or it was `interrupted`.
    pub failure: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub delivered_at: Option<String>,
}

impl From<deliveries::Model> for DeliveryResponse {
    fn from(model: deliveries::Model) -> Self {
        Self {
            id: model.id,
            webhook_id: model.webhook_id,
            event_id: model.event_id,
            event_name: model.event_name,
            status: model.status,
            attempts: model.attempts,
            max_attempts: MAX_ATTEMPTS,
            response_status: model.response_status,
            failure: model.last_error,
            created_at: model.created_at.to_rfc3339(),
            updated_at: model.updated_at.to_rfc3339(),
            delivered_at: model.delivered_at.map(|value| value.to_rfc3339()),
        }
    }
}

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListDeliveriesQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub webhook_id: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListDeliveriesResponse {
    pub deliveries: Vec<DeliveryResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

/// List the endpoints with their latest delivery, but without their whole address.
#[vespera::route(get, tags = ["webhooks"])]
pub async fn list_webhooks(
    Extension(db): Extension<DatabaseConnection>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListWebhooksResponse>, PluginError> {
    current.require_role("admin")?;
    let found = endpoints::Entity::find()
        .order_by(endpoints::Column::CreatedAt, Order::Desc)
        .all(&db)
        .await?;
    let mut webhooks = Vec::with_capacity(found.len());
    for model in found {
        webhooks.push(WebhookSummary::of(&seal, &db, model).await?);
    }
    Ok(Json(ListWebhooksResponse { webhooks }))
}

/// Read an endpoint to change it. Only this tells the whole address.
#[vespera::route(get, path = "/{id}", tags = ["webhooks"])]
pub async fn get_webhook(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<WebhookResponse>, PluginError> {
    current.require_role("admin")?;
    let model = find_webhook(&db, &id).await?;
    Ok(Json(WebhookResponse {
        event_names: event_names(&model)?,
        id: model.id,
        name: model.name,
        url: model.url,
        allow_private_networks: model.allow_private_networks,
        timeout_seconds: model.timeout_seconds,
        enabled: model.enabled,
    }))
}

/// Create an endpoint with a signing secret that nobody can read again.
#[vespera::route(post, tags = ["webhooks"])]
pub async fn create_webhook(
    Extension(events): Extension<EventBus>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreateWebhookRequest>,
) -> Result<Json<WebhookSummary>, PluginError> {
    current.require_role("admin")?;
    let now = chrono::Utc::now();
    let mut transaction = events.begin().await?;
    transaction.expect_new("webhooks", &current.sub).await?;
    let id = random_id();
    let model = endpoints::ActiveModel {
        name: Set(free_name(transaction.connection(), &request.name, &id).await?),
        url: Set(checked_url(&request.url, request.allow_private_networks)?),
        secret: Set(seal.seal(&secret_of(&id), &checked_secret(request.secret)?)?),
        event_names: Set(serde_json::json!(chosen_events(&request.event_names)?)),
        allow_private_networks: Set(request.allow_private_networks),
        timeout_seconds: Set(checked_timeout(request.timeout_seconds)?),
        enabled: Set(request.enabled),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
        id: Set(id),
    }
    .insert(transaction.connection())
    .await?;
    transaction.made("webhooks", &current.sub, &model.id).await?;
    transaction
        .emit(&WebhookCreated {
            actor: current.sub,
            webhook: Configured::from(&model),
        })
        .await?;
    let summary = WebhookSummary::of(&seal, transaction.connection(), model).await?;
    transaction.commit().await?;
    Ok(Json(summary))
}

/// Change an endpoint, or turn it off and on.
#[vespera::route(patch, path = "/{id}", tags = ["webhooks"])]
pub async fn change_webhook(
    Extension(events): Extension<EventBus>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(request): Json<ChangeWebhookRequest>,
) -> Result<Json<WebhookSummary>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let before = find_webhook(transaction.connection(), &id).await?;
    let mut wanted = before.clone();
    if let Some(name) = request.name {
        wanted.name = free_name(transaction.connection(), &name, &id).await?;
    }
    let moves = request.url.is_some() || request.allow_private_networks.is_some();
    wanted.allow_private_networks = request
        .allow_private_networks
        .unwrap_or(wanted.allow_private_networks);
    if moves {
        let url = request.url.unwrap_or(wanted.url);
        wanted.url = checked_url(&url, wanted.allow_private_networks)?;
    }
    if let Some(secret) = request.secret {
        let secret = checked_secret(secret)?;
        let place = secret_of(&id);
        if seal.open(&place, &before.secret).as_ref() != Ok(&secret) {
            wanted.secret = seal.seal(&place, &secret)?;
        }
    }
    if let Some(seconds) = request.timeout_seconds {
        wanted.timeout_seconds = checked_timeout(seconds)?;
    }
    if let Some(names) = request.event_names {
        wanted.event_names = serde_json::json!(chosen_events(&names)?);
    }
    wanted.enabled = request.enabled.unwrap_or(wanted.enabled);
    if wanted.enabled {
        chosen_events(&event_names(&wanted)?)?;
    }

    let updated = WebhookUpdated::between(current.sub, &before, &wanted).map_err(|error| {
        tracing::error!(%error, "webhook changes could not be compared");
        PluginError::internal()
    })?;
    if let Some(updated) = updated {
        let model = endpoints::ActiveModel {
            name: Set(wanted.name),
            url: Set(wanted.url),
            secret: Set(wanted.secret),
            event_names: Set(wanted.event_names),
            allow_private_networks: Set(wanted.allow_private_networks),
            timeout_seconds: Set(wanted.timeout_seconds),
            enabled: Set(wanted.enabled),
            updated_at: Set(chrono::Utc::now().into()),
            ..before.into()
        };
        wanted = model.update(transaction.connection()).await?;
        transaction.emit(&updated).await?;
    } else {
        wanted = before;
    }
    let summary = WebhookSummary::of(&seal, transaction.connection(), wanted).await?;
    transaction.commit().await?;
    Ok(Json(summary))
}

/// Delete an endpoint and its per-delivery history.
#[vespera::route(delete, path = "/{id}", tags = ["webhooks"])]
pub async fn delete_webhook(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<DeleteWebhookResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let existing = find_webhook(transaction.connection(), &id).await?;
    deliveries::Entity::delete_many()
        .filter(deliveries::Column::WebhookId.eq(&id))
        .exec(transaction.connection())
        .await?;
    endpoints::Entity::delete_by_id(&id)
        .exec(transaction.connection())
        .await?;
    transaction
        .emit(&WebhookDeleted {
            actor: current.sub,
            webhook: Configured::from(&existing),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(DeleteWebhookResponse {
        success: true,
        deleted_id: id,
    }))
}

/// List recent endpoint deliveries and dead letters.
#[vespera::route(get, path = "/deliveries", tags = ["webhooks"])]
pub async fn list_deliveries(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListDeliveriesQuery>,
) -> Result<Json<ListDeliveriesResponse>, PluginError> {
    current.require_role("admin")?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let mut find = deliveries::Entity::find();
    if let Some(webhook_id) = query
        .webhook_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        find = find.filter(deliveries::Column::WebhookId.eq(webhook_id));
    }
    if let Some(status) = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if !matches!(
            status,
            STATUS_PENDING | STATUS_DELIVERED | STATUS_DEAD_LETTER
        ) {
            return Err(PluginError::bad_request("Unknown delivery status"));
        }
        find = find.filter(deliveries::Column::Status.eq(status));
    }
    let paginator = find
        .order_by(deliveries::Column::CreatedAt, Order::Desc)
        .order_by(deliveries::Column::EventId, Order::Desc)
        .paginate(&db, page_size);
    let total = paginator.num_items().await?;
    let deliveries = paginator
        .fetch_page(page - 1)
        .await?
        .into_iter()
        .map(DeliveryResponse::from)
        .collect();
    Ok(Json(ListDeliveriesResponse {
        deliveries,
        total,
        page,
        page_size,
    }))
}

/// Reset a dead letter and immediately requeue its immutable source event.
#[vespera::route(post, path = "/deliveries/{id}/retry", tags = ["webhooks"])]
pub async fn retry_delivery(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<DeliveryResponse>, PluginError> {
    current.require_role("admin")?;
    let Some(delivery) = deliveries::Entity::find_by_id(&id).one(&db).await? else {
        return Err(PluginError::not_found("Webhook delivery not found"));
    };
    if delivery.status != STATUS_DEAD_LETTER {
        return Err(
            PluginError::conflict("Only dead-letter deliveries can be retried")
                .with_code("NOT_FAILED"),
        );
    }
    if !EVENT_NAMES.contains(&delivery.event_name.as_str()) {
        return Err(
            PluginError::conflict("This event is no longer sent to webhooks")
                .with_code("NOT_SENT"),
        );
    }
    let Some(endpoint) = endpoints::Entity::find_by_id(&delivery.webhook_id)
        .one(&db)
        .await?
    else {
        return Err(PluginError::bad_request("The webhook no longer exists"));
    };
    if !endpoint.enabled {
        return Err(
            PluginError::bad_request("Enable the webhook before retrying its delivery")
                .with_code("WEBHOOK_OFF"),
        );
    }
    if !event_names(&endpoint)?.contains(&delivery.event_name) {
        return Err(
            PluginError::bad_request("The webhook no longer asks for this event")
                .with_code("EVENT_NOT_CHOSEN"),
        );
    }

    let event_id = delivery.event_id;
    let previous = delivery.clone();
    let mut active: deliveries::ActiveModel = delivery.into();
    active.status = Set(STATUS_PENDING.to_string());
    active.attempts = Set(0);
    active.response_status = Set(None);
    active.last_error = Set(None);
    active.updated_at = Set(chrono::Utc::now().into());
    active.delivered_at = Set(None);
    let reset = active.update(&db).await?;
    match events.requeue(event_id).await {
        Ok(true) => {}
        result => {
            let mut restore: deliveries::ActiveModel = reset.clone().into();
            restore.status = Set(previous.status);
            restore.attempts = Set(previous.attempts);
            restore.response_status = Set(previous.response_status);
            restore.last_error = Set(previous.last_error);
            restore.updated_at = Set(chrono::Utc::now().into());
            restore.delivered_at = Set(previous.delivered_at);
            restore.update(&db).await?;
            if let Err(error) = result {
                return Err(error.into());
            }
            return Err(
                PluginError::bad_request("The source event is no longer available")
                    .with_code("EVENT_GONE"),
            );
        }
    }
    Ok(Json(DeliveryResponse::from(reset)))
}

async fn free_name(
    connection: &impl ConnectionTrait,
    name: &str,
    id: &str,
) -> Result<String, PluginError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(PluginError::bad_request(format!(
            "Name must contain 1 to {MAX_NAME_CHARS} characters"
        ))
        .with_code("NAME_INVALID"));
    }
    let taken = endpoints::Entity::find()
        .filter(endpoints::Column::Name.eq(name))
        .filter(endpoints::Column::Id.ne(id))
        .one(connection)
        .await?;
    if taken.is_some() {
        return Err(
            PluginError::conflict("A webhook with this name already exists")
                .with_code("NAME_TAKEN"),
        );
    }
    Ok(name.to_string())
}

fn checked_url(url: &str, allow_private: bool) -> Result<String, PluginError> {
    let invalid = |reason: String| PluginError::bad_request(reason).with_code("ADDRESS_INVALID");
    if url.chars().count() > MAX_URL_CHARS {
        return Err(invalid("Webhook URL is too long".to_string()));
    }
    let extras = Url::parse(url.trim()).is_ok_and(|url| {
        !url.username().is_empty() || url.password().is_some() || url.fragment().is_some()
    });
    if extras {
        return Err(
            PluginError::bad_request("The URL must not have a fragment or credentials")
                .with_code("ADDRESS_HAS_EXTRAS"),
        );
    }
    let url = validate_url(url).map_err(invalid)?;
    if is_private(&url) && !allow_private {
        return Err(
            PluginError::bad_request("The URL is in a private network, which is not allowed")
                .with_code("PRIVATE_ADDRESS"),
        );
    }
    Ok(url.to_string())
}

fn checked_timeout(seconds: i32) -> Result<i32, PluginError> {
    if (MIN_TIMEOUT_SECONDS..=MAX_TIMEOUT_SECONDS).contains(&seconds) {
        Ok(seconds)
    } else {
        Err(PluginError::bad_request(format!(
            "timeoutSeconds must be between {MIN_TIMEOUT_SECONDS} and {MAX_TIMEOUT_SECONDS}"
        ))
        .with_code("TIMEOUT_INVALID"))
    }
}

fn chosen_events(names: &[String]) -> Result<Vec<String>, PluginError> {
    if let Some(name) = names
        .iter()
        .find(|name| !EVENT_NAMES.contains(&name.as_str()))
    {
        return Err(PluginError::bad_request(format!(
            "`{name}` is not an event that webhooks can send"
        ))
        .with_code("EVENT_UNKNOWN"));
    }
    let chosen: Vec<_> = EVENT_NAMES
        .into_iter()
        .filter(|name| names.iter().any(|chosen| chosen == name))
        .map(String::from)
        .collect();
    if chosen.is_empty() {
        return Err(
            PluginError::bad_request("Choose at least one event").with_code("EVENTS_REQUIRED")
        );
    }
    Ok(chosen)
}

fn checked_secret(secret: String) -> Result<String, PluginError> {
    let length = secret.len();
    if !(MIN_SECRET_BYTES..=MAX_SECRET_BYTES).contains(&length) {
        return Err(PluginError::bad_request(format!(
            "Secret must contain {MIN_SECRET_BYTES} to {MAX_SECRET_BYTES} bytes"
        ))
        .with_code("SECRET_INVALID"));
    }
    Ok(secret)
}

async fn find_webhook(
    connection: &impl ConnectionTrait,
    id: &str,
) -> Result<endpoints::Model, PluginError> {
    endpoints::Entity::find_by_id(id)
        .one(connection)
        .await?
        .ok_or_else(|| PluginError::not_found("Webhook not found"))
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

const fn default_timeout_seconds() -> i32 {
    5
}

const fn default_enabled() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::twice(&["media.uploaded", "content.published", "media.uploaded"], Some(&["content.published", "media.uploaded"][..]))]
    #[case::nothing(&[], None)]
    #[case::accounts(&["content.published", "auth.user.created"], None)]
    #[case::drafts(&["content.created"], None)]
    fn an_endpoint_asks_for_events_that_may_leave(
        #[case] names: &[&str],
        #[case] chosen: Option<&[&str]>,
    ) {
        let names: Vec<_> = names.iter().map(ToString::to_string).collect();
        let answer = chosen_events(&names).ok();
        assert_eq!(
            answer,
            chosen.map(|names| names.iter().map(ToString::to_string).collect())
        );
    }

    #[test]
    fn secrets_and_timeouts_are_bounded() {
        assert!(checked_secret("short".to_string()).is_err());
        assert!(checked_secret("s".repeat(MIN_SECRET_BYTES)).is_ok());
        assert!(checked_timeout(MAX_TIMEOUT_SECONDS).is_ok());
        assert!(checked_timeout(MAX_TIMEOUT_SECONDS + 1).is_err());
    }

    #[rstest]
    #[case::public("https://example.com/hook", false, Ok(()))]
    #[case::private("http://192.168.0.10/hook", false, Err("PRIVATE_ADDRESS"))]
    #[case::private_and_allowed("http://192.168.0.10/hook", true, Ok(()))]
    #[case::not_absolute("example.com/hook", true, Err("ADDRESS_INVALID"))]
    #[case::fragment("https://example.com/hook#top", true, Err("ADDRESS_HAS_EXTRAS"))]
    #[case::credentials("https://me:pw@example.com/hook", true, Err("ADDRESS_HAS_EXTRAS"))]
    fn addresses_are_public_unless_allowed(
        #[case] url: &str,
        #[case] allow_private: bool,
        #[case] expected: Result<(), &str>,
    ) {
        let checked = checked_url(url, allow_private);
        assert_eq!(checked.as_ref().map(|_| ()).map_err(PluginError::code), expected);
    }
}
