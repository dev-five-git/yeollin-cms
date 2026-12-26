//! Activity log API, mounted at `/api/audit-log`.

use std::collections::HashMap;

use axum::{extract::Query, Extension, Json};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use site::SiteSettings;
use vespera::Schema;
use yeollin_plugin::{
    days::{start_of, zone_named},
    AuditFilter, AuditKind, AuditRecord, Authorize, CurrentUser, DatabaseConnection, Event,
    EventBus, ExportReason, PluginError, PluginResult, SettingsStore,
};

use crate::{actions::Action, AuditLogSettings, PLUGIN_NAME};

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;
const MAX_SEARCH_CHARS: usize = 100;

/// What a record is kept for.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum RecordKind {
    /// Who signed in or tried to
    Access,
    /// Who read, took out, or deleted personal data
    Personal,
    /// Who changed content, settings, or accounts
    Change,
}

impl From<RecordKind> for AuditKind {
    fn from(kind: RecordKind) -> Self {
        match kind {
            RecordKind::Access => Self::Access,
            RecordKind::Personal => Self::Personal,
            RecordKind::Change => Self::Change,
        }
    }
}

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListAuditEventsQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub event_name: Option<String>,
    pub kind: Option<RecordKind>,
    pub action: Option<Action>,
    /// Username of the administrator who did it.
    pub actor: Option<String>,
    /// Part of what it was done to, such as a title or the name of an account.
    pub search: Option<String>,
    /// First day, in the time zone of the site.
    pub from: Option<NaiveDate>,
    /// Last day.
    pub to: Option<NaiveDate>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct AuditEventResponse {
    pub id: i64,
    pub name: String,
    /// Null for events that the activity log has no words for.
    pub action: Option<Action>,
    pub payload: Value,
    /// What it was about, for events whose plugin is not there to tell.
    pub subject: Option<String>,
    /// Username. Null for the server, and for visits of nobody known.
    pub actor: Option<String>,
    /// IP address. Null for the server and for records from before it was kept.
    pub address: Option<String>,
    pub created_at: String,
}

impl From<AuditRecord> for AuditEventResponse {
    fn from(record: AuditRecord) -> Self {
        Self {
            id: record.id,
            action: Action::of(&record.name),
            name: record.name,
            payload: record.payload,
            subject: record.subject,
            actor: record.actor,
            address: record.address,
            created_at: record.created_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListAuditEventsResponse {
    pub events: Vec<AuditEventResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    /// Names by username, of everyone the records may mention. Null without a name.
    pub people: HashMap<String, Option<String>>,
    /// Years that sign-ins and the use of personal data stay on record.
    pub access_years: u32,
    /// Years that changes stay on record.
    pub change_years: u32,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportAuditEventsRequest {
    pub kind: RecordKind,
    pub reason: ExportReason,
    pub reason_detail: Option<String>,
    pub action: Option<Action>,
    pub actor: Option<String>,
    pub search: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportAuditEventsResponse {
    pub events: Vec<AuditEventResponse>,
    pub people: HashMap<String, Option<String>>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExpiringQuery {
    pub access_years: u32,
    pub change_years: u32,
}

#[derive(Debug, Serialize, Schema)]
pub struct ExpiringResponse {
    /// Records that these settings would delete at once.
    pub records: u64,
}

/// Someone took records out as a file. They tell who was where and when.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuditLogExported {
    actor: String,
    kind: RecordKind,
    reason: ExportReason,
    reason_detail: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    /// The search text itself is not kept, as people search for names.
    searched: bool,
    count: usize,
}

impl Event for AuditLogExported {
    const NAME: &'static str = "audit-log.exported";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }
}

/// Names by username.
async fn people(db: &DatabaseConnection) -> PluginResult<HashMap<String, Option<String>>> {
    let people = auth::people(db).await?;
    Ok(people.into_iter().map(|person| (person.username, person.name)).collect())
}

/// What narrows the records down, apart from their kind.
struct Conditions {
    action: Option<Action>,
    actor: Option<String>,
    search: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

impl Conditions {
    async fn filter(
        self,
        db: &DatabaseConnection,
        events: &EventBus,
        kind: Option<RecordKind>,
        people: &HashMap<String, Option<String>>,
    ) -> PluginResult<AuditFilter> {
        if self.from.zip(self.to).is_some_and(|(from, to)| from > to) {
            return Err(PluginError::bad_request("from must not be after to"));
        }
        let text = |text: Option<String>| {
            text.map(|text| text.trim().to_string()).filter(|text| !text.is_empty())
        };
        let search = text(self.search);
        if search.as_ref().is_some_and(|text| text.chars().count() > MAX_SEARCH_CHARS) {
            return Err(PluginError::bad_request(format!(
                "The search text has at most {MAX_SEARCH_CHARS} characters"
            )));
        }
        let site = SettingsStore::read_persisted::<SiteSettings>(db, site::PLUGIN_NAME).await?;
        let zone = zone_named(&site.time_zone);
        let start = |day: NaiveDate| start_of(day, zone).fixed_offset();
        let names = match self.action {
            Some(action) => action.events(events.audited_names().await?),
            None => Vec::new(),
        };
        Ok(AuditFilter {
            kind: kind.map(AuditKind::from),
            names,
            actor: text(self.actor),
            or_subjects: search.as_deref().map(|text| named(people, text)).unwrap_or_default(),
            search,
            from: self.from.map(start),
            until: self.to.map(|day| start(day.succ_opt().unwrap_or(day))),
        })
    }
}

/// Usernames of the people whose name has the text somewhere.
fn named(people: &HashMap<String, Option<String>>, text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    people
        .iter()
        .filter(|(_, name)| name.as_ref().is_some_and(|name| name.to_lowercase().contains(&text)))
        .map(|(username, _)| username.clone())
        .collect()
}

/// List the activity log newest first.
#[vespera::route(get, tags = ["audit-log"])]
pub async fn list_audit_events(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(settings): Extension<SettingsStore>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListAuditEventsQuery>,
) -> Result<Json<ListAuditEventsResponse>, PluginError> {
    current.require_role("admin")?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let settings = settings.get::<AuditLogSettings>(PLUGIN_NAME).await?;

    for (kind, cutoff) in settings.cutoffs() {
        events.purge_audited_before(kind, cutoff).await?;
    }
    let people = people(&db).await?;
    let conditions = Conditions {
        action: query.action,
        actor: query.actor,
        search: query.search,
        from: query.from,
        to: query.to,
    };
    let mut filter = conditions.filter(&db, &events, query.kind, &people).await?;
    if let Some(name) = query.event_name.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
        filter.names = vec![name.to_string()];
    }
    let (records, total) = events
        .audited_events((page - 1) * page_size, page_size, &filter)
        .await?;

    Ok(Json(ListAuditEventsResponse {
        events: records.into_iter().map(AuditEventResponse::from).collect(),
        total,
        page,
        page_size,
        people,
        access_years: settings.access_years,
        change_years: settings.change_years,
    }))
}

/// Every record that fits the conditions, once the reason is on record
#[vespera::route(post, path = "/export", tags = ["audit-log"])]
pub async fn export_audit_events(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<ExportAuditEventsRequest>,
) -> Result<Json<ExportAuditEventsResponse>, PluginError> {
    current.require_role("admin")?;
    let reason_detail = request.reason.detail(request.reason_detail.as_deref())?;
    let people = people(&db).await?;
    let conditions = Conditions {
        action: request.action,
        actor: request.actor,
        search: request.search,
        from: request.from,
        to: request.to,
    };
    let filter = conditions.filter(&db, &events, Some(request.kind), &people).await?;
    let (records, _) = events.audited_events(0, i64::MAX as u64, &filter).await?;

    let mut transaction = events.begin().await?;
    transaction
        .emit(&AuditLogExported {
            actor: current.sub,
            kind: request.kind,
            reason: request.reason,
            reason_detail,
            from: request.from,
            to: request.to,
            searched: filter.search.is_some(),
            count: records.len(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(ExportAuditEventsResponse {
        events: records.into_iter().map(AuditEventResponse::from).collect(),
        people,
    }))
}

/// Tell how many records shorter retention would delete, before it is saved
#[vespera::route(get, path = "/expiring", tags = ["audit-log"])]
pub async fn count_expiring(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ExpiringQuery>,
) -> Result<Json<ExpiringResponse>, PluginError> {
    current.require_role("admin")?;
    let settings = AuditLogSettings::checked(query.access_years, query.change_years)
        .map_err(PluginError::bad_request)?;
    let mut records = 0;
    for (kind, cutoff) in settings.cutoffs() {
        let expired = AuditFilter {
            kind: Some(kind),
            until: Some(cutoff),
            ..Default::default()
        };
        records += events.count_audited(&expired).await?;
    }
    Ok(Json(ExpiringResponse { records }))
}
