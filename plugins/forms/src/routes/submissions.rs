//! The inbox of responses, mounted at `/api/forms/submissions`.
//!
//! Lists show the first answers only. Whoever opens, exports, or deletes a
//! response leaves a record without its answers.

use std::collections::HashMap;

use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use chrono::{Days, NaiveDate};
use sea_orm::{
    sea_query::{Condition, Expr, SimpleExpr},
    ColumnTrait, DatabaseConnection, EntityTrait, Order, PaginatorTrait, QueryFilter, QueryOrder,
    QuerySelect, Select,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use site::SiteSettings;
use vespera::Schema;
use yeollin_plugin::{
    days::{start_of, today, zone_named},
    AuditKind, Authorize, CurrentUser, Event, EventBus, PluginError, PluginResult, RuntimeStorage,
    SettingsStore,
};

use super::{canonical_id, decode_fields, find_form};
use crate::{
    fields::{bounded_text, FormField, FormFieldKind},
    models::{definition, file, submission},
    submit::delete_files,
};

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;
const MAX_DAYS: u64 = 366;
const MAX_SEARCH_CHARS: usize = 100;
const MAX_REASON_CHARS: usize = 200;
/// How many answers a row shows.
const ANSWERS_IN_ROW: usize = 2;

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListSubmissionsQuery {
    /// Responses of every form when left out.
    pub form_id: Option<String>,
    /// Text anywhere in the answers.
    pub search: Option<String>,
    /// How many days up to today, in the time zone of the site.
    pub days: Option<u64>,
    /// First day, such as `2026-12-01`. Needs `to`; replaces `days`.
    pub from: Option<NaiveDate>,
    /// Last day.
    pub to: Option<NaiveDate>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

/// A field that has a column of its own.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionColumn {
    pub id: String,
    pub label: String,
    pub kind: FormFieldKind,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionAnswer {
    pub kind: FormFieldKind,
    /// Nothing if the field was left empty or not part of the form yet. Consent
    /// that was asked for always has a value, so nothing means it was not.
    pub value: Option<Value>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionRow {
    pub id: String,
    /// Counts the responses of the form from 1. Deleted numbers stay unused.
    pub number: i32,
    pub form_id: String,
    pub form_name: String,
    /// In the order of `columns`, or the first answers if there are no columns.
    pub answers: Vec<SubmissionAnswer>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListSubmissionsResponse {
    /// The first fields of the form. Empty for responses of every form.
    pub columns: Vec<SubmissionColumn>,
    pub submissions: Vec<SubmissionRow>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionFile {
    /// Opens the file at `/api/forms/files/{id}`.
    pub id: String,
    pub field_id: String,
    pub name: String,
    pub size_bytes: i64,
}

/// A whole response, with the fields as they were when it was sent.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionResponse {
    pub id: String,
    pub number: i32,
    pub form_id: String,
    pub form_name: String,
    pub fields: Vec<FormField>,
    pub values: Value,
    pub files: Vec<SubmissionFile>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSubmissionResponse {
    pub success: bool,
    pub deleted_id: String,
}

/// Why personal data leaves the CMS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum ExportReason {
    /// Answering and informing people
    Work,
    /// Reports and statistics within the organization
    Report,
    /// Someone asked for their own data
    PersonRequest,
    /// Handed in for an audit or inspection
    Audit,
    /// Needs `reasonDetail`
    Other,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportSubmissionsRequest {
    pub form_id: String,
    pub reason: ExportReason,
    pub reason_detail: Option<String>,
    pub search: Option<String>,
    pub days: Option<u64>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportedSubmission {
    pub number: i32,
    pub created_at: String,
    /// In the order of `columns`.
    pub answers: Vec<SubmissionAnswer>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportSubmissionsResponse {
    pub form_name: String,
    /// The fields of the form, then those that it had before.
    pub columns: Vec<SubmissionColumn>,
    pub submissions: Vec<ExportedSubmission>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SubmissionViewed {
    actor: String,
    form_id: String,
    form_name: String,
    submission_id: String,
    number: i32,
}

impl Event for SubmissionViewed {
    const NAME: &'static str = "forms.submission-viewed";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SubmissionDeleted {
    actor: String,
    form_id: String,
    form_name: String,
    submission_id: String,
    number: i32,
}

impl Event for SubmissionDeleted {
    const NAME: &'static str = "forms.submission-deleted";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SubmissionsExported {
    actor: String,
    form_id: String,
    form_name: String,
    reason: ExportReason,
    reason_detail: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    /// Whether a search narrowed the responses. People search for names and
    /// phone numbers, so the text itself is not kept.
    searched: bool,
    count: usize,
    /// Numbers of the responses, such as `3, 8-15`. They tell whose data it was.
    numbers: String,
}

impl Event for SubmissionsExported {
    const NAME: &'static str = "forms.submissions-exported";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;
}

/// Which responses are asked for.
struct Conditions {
    form_id: Option<String>,
    search: String,
    /// First and last day.
    period: Option<(NaiveDate, NaiveDate)>,
    zone: chrono_tz::Tz,
}

impl Conditions {
    async fn new(
        db: &DatabaseConnection,
        form_id: Option<String>,
        search: Option<String>,
        days: Option<u64>,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
    ) -> PluginResult<Self> {
        let site = SettingsStore::read_persisted::<SiteSettings>(db, site::PLUGIN_NAME).await?;
        let zone = zone_named(&site.time_zone);
        Ok(Self {
            form_id,
            search: bounded_text(
                &search.unwrap_or_default(),
                "The search text",
                0,
                MAX_SEARCH_CHARS,
            )?,
            period: period(days, from, to, today(chrono::Utc::now(), zone))?,
            zone,
        })
    }

    /// Newest first.
    fn find(&self) -> Select<submission::Entity> {
        let mut find = submission::Entity::find()
            .order_by(submission::Column::CreatedAt, Order::Desc)
            .order_by(submission::Column::Number, Order::Desc);
        if let Some(form_id) = &self.form_id {
            find = find.filter(submission::Column::FormId.eq(form_id));
        }
        if let Some((from, to)) = self.period {
            let after = to.succ_opt().unwrap_or(to);
            find = find
                .filter(submission::Column::CreatedAt.gte(start_of(from, self.zone)))
                .filter(submission::Column::CreatedAt.lt(start_of(after, self.zone)));
        }
        if !self.search.is_empty() {
            find = find.filter(answered_with(&self.search));
        }
        find
    }
}

fn period(
    days: Option<u64>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    today: NaiveDate,
) -> PluginResult<Option<(NaiveDate, NaiveDate)>> {
    match (days, from, to) {
        (None, None, None) => Ok(None),
        (Some(days @ 1..=MAX_DAYS), None, None) => {
            let from = today.checked_sub_days(Days::new(days - 1));
            Ok(Some((from.unwrap_or(today), today)))
        }
        (None, Some(from), Some(to)) if from <= to => Ok(Some((from, to))),
        _ => Err(PluginError::bad_request(format!(
            "A period is either 1 to {MAX_DAYS} days, or from and to in this order"
        ))),
    }
}

/// Some answer has the text, in capital or small letters. The ids of fields do
/// not count, which are in the same column.
fn answered_with(text: &str) -> SimpleExpr {
    Expr::cust_with_values(
        r#"EXISTS (SELECT 1 FROM json_tree("forms_submissions"."values") AS "answer" WHERE "answer"."type" IN ('text', 'integer', 'real') AND INSTR(LOWER("answer"."atom"), ?) > 0)"#,
        [text.to_lowercase()],
    )
}

/// The fields that a row shows. Names of files say little about a response.
fn first_columns(fields: &[FormField]) -> Vec<SubmissionColumn> {
    fields
        .iter()
        .filter(|field| field.kind != FormFieldKind::File)
        .take(ANSWERS_IN_ROW)
        .map(column)
        .collect()
}

fn column(field: &FormField) -> SubmissionColumn {
    SubmissionColumn {
        id: field.id.clone(),
        label: field.label.clone(),
        kind: field.kind,
    }
}

/// What the response has for each of the columns. Its own field tells the kind,
/// as the one of the form may have changed since.
fn answers(
    columns: &[SubmissionColumn],
    fields: &[FormField],
    values: &Value,
) -> Vec<SubmissionAnswer> {
    columns
        .iter()
        .map(|column| SubmissionAnswer {
            kind: fields
                .iter()
                .find(|field| field.id == column.id)
                .map_or(column.kind, |field| field.kind),
            value: values.get(&column.id).cloned(),
        })
        .collect()
}

/// List responses, newest first
#[vespera::route(get, tags = ["forms"])]
pub async fn list_submissions(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListSubmissionsQuery>,
) -> Result<Json<ListSubmissionsResponse>, PluginError> {
    current.require_staff()?;
    let form = match query.form_id {
        Some(id) => Some(find_form(&db, &id).await?),
        None => None,
    };
    let columns = match &form {
        Some(form) => first_columns(&decode_fields(form.fields.clone())?),
        None => Vec::new(),
    };
    let form_id = form.map(|form| form.id);
    let conditions = Conditions::new(
        &db,
        form_id.clone(),
        query.search,
        query.days,
        query.from,
        query.to,
    )
    .await?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let paginator = conditions.find().paginate(&db, page_size);
    let total = paginator.num_items().await?;
    let found = paginator.fetch_page(page - 1).await?;

    // Forms may have been renamed since.
    let names: HashMap<String, String> = definition::Entity::find()
        .select_only()
        .column(definition::Column::Id)
        .column(definition::Column::Name)
        .into_tuple()
        .all(&db)
        .await?
        .into_iter()
        .collect();
    let submissions = found
        .into_iter()
        .map(|model| {
            let fields = decode_fields(model.form_fields)?;
            let answers = if form_id.is_some() {
                answers(&columns, &fields, &model.values)
            } else {
                let mut answers = answers(&first_columns(&fields), &fields, &model.values);
                answers.retain(|answer| answer.value.is_some());
                answers
            };
            Ok(SubmissionRow {
                id: model.id,
                number: model.number,
                form_name: names
                    .get(&model.form_id)
                    .cloned()
                    .unwrap_or(model.form_name),
                form_id: model.form_id,
                answers,
                created_at: model.created_at.to_rfc3339(),
            })
        })
        .collect::<PluginResult<Vec<_>>>()?;
    Ok(Json(ListSubmissionsResponse {
        columns,
        submissions,
        total,
        page,
        page_size,
    }))
}

/// Open one response. The activity log keeps who did
#[vespera::route(get, path = "/{id}", tags = ["forms"])]
pub async fn get_submission(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<SubmissionResponse>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let (model, form_name) = find_submission(transaction.connection(), &id).await?;
    let files = file::Entity::find()
        .filter(file::Column::SubmissionId.eq(&model.id))
        .all(transaction.connection())
        .await?
        .into_iter()
        .map(|file| SubmissionFile {
            id: file.id,
            field_id: file.field_id,
            name: file.name,
            size_bytes: file.size_bytes,
        })
        .collect();
    transaction
        .emit(&SubmissionViewed {
            actor: current.sub,
            form_id: model.form_id.clone(),
            form_name: form_name.clone(),
            submission_id: model.id.clone(),
            number: model.number,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(SubmissionResponse {
        id: model.id,
        number: model.number,
        form_id: model.form_id,
        form_name,
        fields: decode_fields(model.form_fields)?,
        values: model.values,
        files,
        created_at: model.created_at.to_rfc3339(),
    }))
}

/// Delete one response with its files for good
#[vespera::route(delete, path = "/{id}", tags = ["forms"])]
pub async fn delete_submission(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeleteSubmissionResponse>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let (model, form_name) = find_submission(transaction.connection(), &id).await?;
    let of_response = Condition::all().add(file::Column::SubmissionId.eq(&model.id));
    delete_files(transaction.connection(), &storage, of_response).await?;
    submission::Entity::delete_by_id(&model.id)
        .exec(transaction.connection())
        .await?;
    transaction
        .emit(&SubmissionDeleted {
            actor: current.sub,
            form_id: model.form_id,
            form_name,
            submission_id: model.id.clone(),
            number: model.number,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(DeleteSubmissionResponse {
        success: true,
        deleted_id: model.id,
    }))
}

/// Every response that fits the conditions, once the reason is on record
#[vespera::route(post, path = "/export", tags = ["forms"])]
pub async fn export_submissions(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<ExportSubmissionsRequest>,
) -> Result<Json<ExportSubmissionsResponse>, PluginError> {
    current.require_staff()?;
    let reason_detail = bounded_text(
        &request.reason_detail.unwrap_or_default(),
        "The reason",
        usize::from(request.reason == ExportReason::Other),
        MAX_REASON_CHARS,
    )?;
    let form = find_form(&db, &request.form_id).await?;
    let conditions = Conditions::new(
        &db,
        Some(form.id.clone()),
        request.search,
        request.days,
        request.from,
        request.to,
    )
    .await?;

    let found = conditions
        .find()
        .all(&db)
        .await?
        .into_iter()
        .map(|model| {
            let fields = decode_fields(model.form_fields.clone())?;
            Ok((model, fields))
        })
        .collect::<PluginResult<Vec<_>>>()?;
    let mut columns: Vec<_> = decode_fields(form.fields)?.iter().map(column).collect();
    for field in found.iter().flat_map(|(_, fields)| fields) {
        if !columns.iter().any(|column| column.id == field.id) {
            columns.push(column(field));
        }
    }
    let submissions: Vec<_> = found
        .into_iter()
        .map(|(model, fields)| ExportedSubmission {
            number: model.number,
            created_at: model.created_at.to_rfc3339(),
            answers: answers(&columns, &fields, &model.values),
        })
        .collect();

    let mut transaction = events.begin().await?;
    transaction
        .emit(&SubmissionsExported {
            actor: current.sub,
            form_id: form.id,
            form_name: form.name.clone(),
            reason: request.reason,
            reason_detail: Some(reason_detail).filter(|detail| !detail.is_empty()),
            from: conditions.period.map(|(from, _)| from),
            to: conditions.period.map(|(_, to)| to),
            searched: !conditions.search.is_empty(),
            count: submissions.len(),
            numbers: ranges(submissions.iter().map(|submission| submission.number)),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(ExportSubmissionsResponse {
        form_name: form.name,
        columns,
        submissions,
    }))
}

/// The numbers from the lowest to the highest, with neighbors put together.
fn ranges(numbers: impl Iterator<Item = i32>) -> String {
    let mut numbers: Vec<_> = numbers.collect();
    numbers.sort_unstable();
    numbers
        .chunk_by(|a, b| a + 1 == *b)
        .map(|run| match run {
            [first, .., last] => format!("{first}-{last}"),
            [only] => only.to_string(),
            [] => String::new(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The response and the name that its form has now.
pub(crate) async fn find_submission(
    connection: &impl sea_orm::ConnectionTrait,
    id: &str,
) -> PluginResult<(submission::Model, String)> {
    let gone = || PluginError::not_found("Response not found");
    let id = canonical_id(id).ok_or_else(gone)?;
    let model = submission::Entity::find_by_id(id)
        .one(connection)
        .await?
        .ok_or_else(gone)?;
    let form = definition::Entity::find_by_id(&model.form_id)
        .one(connection)
        .await?;
    let name = form.map_or_else(|| model.form_name.clone(), |form| form.name);
    Ok((model, name))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[rstest]
    #[case::none(&[], "")]
    #[case::one(&[3], "3")]
    #[case::neighbors(&[9, 8, 7], "7-9")]
    #[case::with_gaps(&[15, 14, 13, 12, 3, 1], "1, 3, 12-15")]
    fn exported_numbers_are_short_to_read(#[case] numbers: &[i32], #[case] expected: &str) {
        assert_eq!(ranges(numbers.iter().copied()), expected);
    }

    #[rstest]
    #[case::always(None, None, None, Some(None))]
    #[case::today(Some(1), None, None, Some(Some(("2026-12-24", "2026-12-24"))))]
    #[case::week(Some(7), None, None, Some(Some(("2026-12-18", "2026-12-24"))))]
    #[case::one_day(None, Some("2026-12-01"), Some("2026-12-01"), Some(Some(("2026-12-01", "2026-12-01"))))]
    #[case::no_days(Some(0), None, None, None)]
    #[case::too_many_days(Some(367), None, None, None)]
    #[case::reversed(None, Some("2026-12-02"), Some("2026-12-01"), None)]
    #[case::open_end(None, Some("2026-12-02"), None, None)]
    #[case::both(Some(7), Some("2026-12-01"), Some("2026-12-02"), None)]
    fn a_period_ends_today_or_is_given_in_full(
        #[case] days: Option<u64>,
        #[case] from: Option<&str>,
        #[case] to: Option<&str>,
        #[case] expected: Option<Option<(&str, &str)>>,
    ) {
        let period = period(days, from.map(date), to.map(date), date("2026-12-24"));
        assert_eq!(
            period.ok(),
            expected.map(|days| days.map(|(from, to)| (date(from), date(to))))
        );
    }
}
