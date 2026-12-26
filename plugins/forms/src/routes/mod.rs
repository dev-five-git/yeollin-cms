//! Form definitions, public submission, and administrator inbox routes.

pub mod files;
pub mod submissions;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use axum::{
    extract::{Multipart, Query},
    Extension, Json,
};
use sea_orm::{
    sea_query::Condition, ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use vespera::Schema;
use yeollin_plugin::{
    uploads::{read_answers, read_files},
    yeollin_core::{is_email, ContentLanguages, Period}, Authorize, ContentEdit, CurrentUser, EditConflict,
    Event, EventBus, Mailer, PluginError, PluginResult, RuntimeStorage,
};

use crate::{
    fields::{bounded_text, file_field, validate_fields, FormField, MAX_EMAIL_CHARS},
    keeping::{foresee, of_form, period_of_site, remember, schedule, FormPeriod, Gone},
    models::{definition, deletion, file, submission},
    submit::{check_room, delete_files, open_form, save, save_with_files, MADE},
};

const ID_BYTES: usize = 16;
const MAX_FORM_NAME_CHARS: usize = 120;
const MAX_DESCRIPTION_CHARS: usize = 500;
const MAX_SUCCESS_MESSAGE_CHARS: usize = 240;
const DEFAULT_SUBMISSIONS_PER_HOUR: i32 = 100;
const MAX_SUBMISSIONS_PER_HOUR: i32 = 10_000;
const MAX_ADDRESSES: usize = 10;

#[derive(Clone, Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreateFormRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub fields: Vec<FormField>,
    /// In the default language of the site.
    #[serde(default = "default_success_message")]
    pub success_message: String,
    /// In the other languages of the site, by code.
    #[serde(default)]
    pub success_message_translations: BTreeMap<String, String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_submissions_per_hour")]
    #[schema(default = 100)]
    pub max_submissions_per_hour: i32,
    /// Addresses that hear of every response by mail, at most 10. None when left out.
    pub notify: Option<Vec<String>>,
    /// How long responses stay. The period of the site when left out.
    pub period: Option<FormPeriod>,
}

/// What to change. Everything that is left out stays as it is.
#[derive(Clone, Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFormRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub fields: Option<Vec<FormField>>,
    /// In the default language of the site.
    pub success_message: Option<String>,
    /// In the other languages of the site, by code. An empty one is removed.
    #[serde(default)]
    pub success_message_translations: BTreeMap<String, String>,
    pub enabled: Option<bool>,
    pub max_submissions_per_hour: Option<i32>,
    /// Addresses that hear of every response by mail, at most 10.
    pub notify: Option<Vec<String>>,
    /// How long responses stay. Those that have their night already keep it, and the others
    /// get one. Once there are responses, only administrators change it (`HAS_RESPONSES`).
    pub period: Option<FormPeriod>,
    /// Revisions of the `edits` that the caller had on screen, by part. A part
    /// that is left out is not checked.
    #[serde(default)]
    pub base: BTreeMap<String, i32>,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FormResponse {
    pub id: String,
    pub name: String,
    pub description: String,
    pub fields: Vec<FormField>,
    pub success_message: String,
    pub success_message_translations: BTreeMap<String, String>,
    pub enabled: bool,
    pub max_submissions_per_hour: i32,
    /// Addresses that hear of every response, if the application sends mails.
    pub notify: Vec<String>,
    pub period: FormPeriod,
    /// Months that responses stay in forms with the period of the site. Nothing means until
    /// someone erases them.
    pub site_months: Option<i32>,
    /// How many responses there are.
    pub submission_count: u64,
    /// Last edit of each part that someone changed: `name`, `description`,
    /// `fields`, `enabled`, `maxSubmissionsPerHour`, `notify`, `period`, and `successMessage`
    /// with a language, such as `successMessage.ko`.
    pub edits: BTreeMap<String, ContentEdit>,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListFormsResponse {
    pub forms: Vec<FormResponse>,
    /// Months that responses stay in forms with the period of the site, such as new ones.
    /// Nothing means until someone erases them.
    pub site_months: Option<i32>,
}

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicFormQuery {
    pub id: String,
    /// Language of the success message. The default one if it has none.
    pub locale: Option<String>,
}

/// Public rendering contract. Rate limits and creator identity never leave the admin API.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicFormResponse {
    pub id: String,
    pub name: String,
    pub description: String,
    pub fields: Vec<FormField>,
    pub success_message: String,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmitFormRequest {
    pub form_id: String,
    pub values: BTreeMap<String, Value>,
    /// Language of the success message. The default one if it has none.
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmitFormResponse {
    pub submission_id: String,
    pub success_message: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteFormResponse {
    pub success: bool,
    pub deleted_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormChanged {
    actor: String,
    form_id: String,
    name: String,
    enabled: bool,
    /// Only if it is another one, as responses go by it.
    #[serde(skip_serializing_if = "Option::is_none")]
    period: Option<PeriodChange>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PeriodChange {
    before: FormPeriod,
    after: FormPeriod,
    /// Of the site by then, which counts with `of_site`.
    site_months: Option<i32>,
}

impl Event for FormChanged {
    const NAME: &'static str = "forms.changed";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormDeleted {
    actor: String,
    form_id: String,
    name: String,
    /// How many responses went with it.
    submissions: u64,
}

impl Event for FormDeleted {
    const NAME: &'static str = "forms.deleted";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

/// List every administrator-managed form.
#[vespera::route(get, tags = ["forms"])]
pub async fn list_forms(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListFormsResponse>, PluginError> {
    current.require_staff()?;
    let languages = ContentLanguages::load(&db).await?;
    let site = period_of_site(&db).await?;
    let counts: HashMap<String, i64> = submission::Entity::find()
        .select_only()
        .column(submission::Column::FormId)
        .column_as(submission::Column::Id.count(), "count")
        .group_by(submission::Column::FormId)
        .into_tuple()
        .all(&db)
        .await?
        .into_iter()
        .collect();
    let forms = definition::Entity::find()
        .order_by(definition::Column::CreatedAt, Order::Desc)
        .all(&db)
        .await?
        .into_iter()
        .map(|form| {
            let count = counts.get(&form.id).copied().unwrap_or_default();
            FormResponse::new(form, u64::try_from(count).unwrap_or_default(), &languages, site)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(ListFormsResponse { forms, site_months: site.into() }))
}

/// Create a public form with server-enforced field definitions.
#[vespera::route(post, tags = ["forms"])]
pub async fn create_form(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreateFormRequest>,
) -> Result<Json<FormResponse>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    transaction.expect_new("forms", &current.sub).await?;
    let languages = ContentLanguages::load(transaction.connection()).await?;
    let values = FormValues::new(request, &[], &languages)?;
    ensure_name_available(transaction.connection(), &values.name, None).await?;
    let now = chrono::Utc::now();
    let model = definition::ActiveModel {
        id: Set(random_id()),
        name: Set(values.name),
        description: Set(values.description),
        fields: Set(values.fields),
        success_message: Set(values.success_message),
        success_messages: Set(values.success_messages),
        enabled: Set(values.enabled),
        max_submissions_per_hour: Set(values.max_submissions_per_hour),
        notify: Set(serde_json::json!(values.notify)),
        keeps_months: Set(values.period.to_store()),
        last_number: Set(0),
        edits: Set(serde_json::json!({})),
        created_by: Set(current.sub.clone()),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
    }
    .insert(transaction.connection())
    .await?;
    let site = period_of_site(transaction.connection()).await?;
    let response = FormResponse::new(model, 0, &languages, site)?;
    transaction.made("forms", &current.sub, &response.id).await?;
    transaction
        .emit(&FormChanged {
            actor: current.sub,
            form_id: response.id.clone(),
            name: response.name.clone(),
            enabled: response.enabled,
            period: None,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(response))
}

/// Fetch one form and its live public-field definition.
#[vespera::route(get, path = "/{id}", tags = ["forms"])]
pub async fn get_form(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<FormResponse>, PluginError> {
    current.require_staff()?;
    let form = open_or_deleted(&db, &id).await?;
    let languages = ContentLanguages::load(&db).await?;
    let count = count_submissions(&db, &form.id).await?;
    let site = period_of_site(&db).await?;
    Ok(Json(FormResponse::new(form, count, &languages, site)?))
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FormOutlookQuery {
    /// As in `period` of a form.
    #[serde(default)]
    pub of_site: bool,
    pub months: Option<i32>,
}

/// What another period would change, to tell before someone saves it.
#[derive(Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FormOutlookResponse {
    /// How many responses have their night already. They keep it.
    pub planned: u64,
    /// How many would go the next night, as their time would be over by then.
    pub overdue: u64,
    /// As in a form. Someone may have chosen another one since it was loaded.
    pub site_months: Option<i32>,
}

/// Look what another period would do to the responses of a form.
#[vespera::route(get, path = "/{id}/outlook", tags = ["forms"])]
pub async fn foresee_form(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Query(query): Query<FormOutlookQuery>,
) -> Result<Json<FormOutlookResponse>, PluginError> {
    current.require_staff()?;
    let form = open_or_deleted(&db, &id).await?;
    let period = FormPeriod { of_site: query.of_site, months: query.months }.checked()?;
    let site = period_of_site(&db).await?;
    let outlook = foresee(&db, of_form(&form.id), period.within(site)).await?;
    Ok(Json(FormOutlookResponse {
        planned: outlook.planned,
        overdue: outlook.overdue,
        site_months: site.into(),
    }))
}

/// Change a form. Responses keep the fields that they were sent with.
///
/// Answers `EDIT_CONFLICT` if someone else has changed one of the same parts since
/// the revision in `base`. Changes of other parts are both kept.
#[vespera::route(put, path = "/{id}", tags = ["forms"])]
pub async fn update_form(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(request): Json<UpdateFormRequest>,
) -> Result<Json<FormResponse>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let existing = open_or_deleted(transaction.connection(), &id).await?;
    let id = existing.id.clone();
    let languages = ContentLanguages::load(transaction.connection()).await?;
    let count = count_submissions(transaction.connection(), &id).await?;
    let site = period_of_site(transaction.connection()).await?;
    let before = FormResponse::new(existing.clone(), count, &languages, site)?;
    let base = request.base.clone();
    let values = FormValues::new(request.onto(&before), &before.fields, &languages)?;

    let changed = values.changed_from(&before, &languages)?;
    if changed.is_empty() {
        transaction.rollback().await?;
        return Ok(Json(before));
    }
    // Responses that are gone do not come back, so that is not for everyone.
    let has_new_period = values.period != before.period;
    if has_new_period && count > 0 && !current.has_role("admin") {
        transaction.rollback().await?;
        let refused = "Only administrators change the period of a form that has responses";
        return Err(PluginError::forbidden(refused).with_code("HAS_RESPONSES"));
    }
    let mut edits = before.edits;
    let unseen: Vec<_> = changed
        .iter()
        .filter_map(|part| {
            let edit = edits.get(part).cloned().unwrap_or_default();
            let seen = base.get(part).is_none_or(|seen| *seen == edit.revision);
            (!seen).then(|| EditConflict {
                part: part.clone(),
                edit,
            })
        })
        .collect();
    if !unseen.is_empty() {
        transaction.rollback().await?;
        return Err(PluginError::edit_conflict(unseen));
    }
    ensure_name_available(transaction.connection(), &values.name, Some(&id)).await?;

    let now = chrono::Utc::now();
    for part in changed {
        let edit = edits.entry(part).or_default();
        edit.revision += 1;
        edit.edited_at = Some(now.to_rfc3339());
        edit.edited_by = Some(current.sub.clone());
    }
    let mut active: definition::ActiveModel = existing.into();
    active.name = Set(values.name);
    active.description = Set(values.description);
    active.fields = Set(values.fields);
    active.success_message = Set(values.success_message);
    active.success_messages = Set(values.success_messages);
    active.enabled = Set(values.enabled);
    active.max_submissions_per_hour = Set(values.max_submissions_per_hour);
    active.notify = Set(serde_json::json!(values.notify));
    active.keeps_months = Set(values.period.to_store());
    active.edits = Set(serde_json::to_value(&edits).map_err(internal_serialize)?);
    active.updated_at = Set(now.into());
    let model = active.update(transaction.connection()).await?;
    if has_new_period {
        schedule(transaction.connection(), of_form(&id), values.period.within(site)).await?;
    }
    let response = FormResponse::new(model, count, &languages, site)?;
    transaction
        .emit(&FormChanged {
            actor: current.sub,
            form_id: response.id.clone(),
            name: response.name.clone(),
            enabled: response.enabled,
            period: has_new_period.then_some(PeriodChange {
                before: before.period,
                after: response.period,
                site_months: site.into(),
            }),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(response))
}

/// Delete a form with its submissions and their files.
#[vespera::route(delete, path = "/{id}", tags = ["forms"])]
pub async fn delete_form(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<DeleteFormResponse>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let form = open_or_deleted(transaction.connection(), &id).await?;
    let id = form.id.clone();
    let of_form = Condition::all().add(file::Column::FormId.eq(&id));
    delete_files(transaction.connection(), &storage, of_form).await?;
    let deleted = submission::Entity::delete_many()
        .filter(submission::Column::FormId.eq(&id))
        .exec(transaction.connection())
        .await?;
    definition::Entity::delete_by_id(&id)
        .exec(transaction.connection())
        .await?;
    remember(transaction.connection(), Gone::Form, &id).await?;
    deletion::ActiveModel {
        form_id: Set(id.clone()),
        deleted_by: Set(current.sub.clone()),
        deleted_at: Set(chrono::Utc::now().into()),
    }
    .insert(transaction.connection())
    .await?;
    transaction
        .emit(&FormDeleted {
            actor: current.sub,
            form_id: id.clone(),
            name: form.name,
            submissions: deleted.rows_affected,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(DeleteFormResponse {
        success: true,
        deleted_id: id,
    }))
}

/// Read the public rendering contract for one enabled form.
#[vespera::route(get, path = "/public", tags = ["forms"])]
pub async fn public_form(
    Extension(db): Extension<DatabaseConnection>,
    Query(query): Query<PublicFormQuery>,
) -> Result<Json<PublicFormResponse>, PluginError> {
    let form = find_form(&db, &query.id).await?;
    if !form.enabled {
        return Err(PluginError::not_found("Form not found"));
    }
    let languages = ContentLanguages::load(&db).await?;
    let success_message = message_for(&form, &languages, query.locale.as_deref());
    let fields = decode_fields(form.fields)?;
    Ok(Json(PublicFormResponse {
        id: form.id,
        name: form.name,
        description: form.description,
        fields,
        success_message,
    }))
}

/// Validate and store one public form submission. With an `Idempotency-Key` the same one counts
/// once, however often it comes.
#[vespera::route(post, path = "/submit", tags = ["forms"])]
pub async fn submit_form(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Json(request): Json<SubmitFormRequest>,
) -> Result<Json<SubmitFormResponse>, PluginError> {
    Ok(Json(save(&events, mailer, None, request, &[]).await?.response))
}

/// Store a response with files. The first part, `response`, has the JSON of
/// `/submit`; every other part is a file named after its field.
#[vespera::route(post, path = "/submit-files", tags = ["forms"])]
pub async fn submit_form_with_files(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Extension(storage): Extension<RuntimeStorage>,
    mut multipart: Multipart,
) -> Result<Json<SubmitFormResponse>, PluginError> {
    let request: SubmitFormRequest = read_answers(&mut multipart, "response").await?;
    // Known before anyone sends megabytes for nothing.
    let form = open_form(&db, &request.form_id).await?;
    // Whoever sends the same again needs no room for it.
    if events.begin().await?.made_before(MADE, "").await?.is_none() {
        check_room(&db, &form, 1).await?;
    }
    let fields = decode_fields(form.fields)?;
    let check = |id: &str, count| file_field(&fields, id, count).map(|_| ());
    let uploads = read_files(&mut multipart, check).await?;
    let response = save_with_files(events, mailer, storage, request, uploads).await?;
    Ok(Json(response))
}

impl FormResponse {
    fn new(
        model: definition::Model,
        submission_count: u64,
        languages: &ContentLanguages,
        site: Period,
    ) -> PluginResult<Self> {
        let success_message = message_in(&model, &languages.default);
        let success_message_translations = languages
            .codes()
            .into_iter()
            .skip(1)
            .filter_map(|code| {
                let message = model.success_messages.get(&code)?.as_str()?.to_string();
                Some((code, message))
            })
            .collect();
        Ok(Self {
            id: model.id,
            name: model.name,
            description: model.description,
            fields: decode_fields(model.fields)?,
            success_message,
            success_message_translations,
            enabled: model.enabled,
            max_submissions_per_hour: model.max_submissions_per_hour,
            notify: decode_addresses(model.notify)?,
            period: FormPeriod::stored(model.keeps_months),
            site_months: site.into(),
            submission_count,
            edits: serde_json::from_value(model.edits).map_err(|error| {
                tracing::error!(%error, "Stored edits of a form are invalid");
                PluginError::internal()
            })?,
            created_by: model.created_by,
            created_at: model.created_at.to_rfc3339(),
            updated_at: model.updated_at.to_rfc3339(),
        })
    }
}

/// The message in this language, or the one that the form was saved with.
fn message_in(form: &definition::Model, code: &str) -> String {
    form.success_messages
        .get(code)
        .and_then(Value::as_str)
        .unwrap_or(&form.success_message)
        .to_string()
}

/// The message for visitors. Languages that are not public yet do not count.
pub(crate) fn message_for(
    form: &definition::Model,
    languages: &ContentLanguages,
    asked: Option<&str>,
) -> String {
    let code = asked
        .and_then(|code| languages.other(code))
        .filter(|language| language.public && form.success_messages.get(&language.code).is_some())
        .map_or(&languages.default, |language| &language.code);
    message_in(form, code)
}

async fn count_submissions(connection: &impl ConnectionTrait, form_id: &str) -> PluginResult<u64> {
    Ok(submission::Entity::find()
        .filter(submission::Column::FormId.eq(form_id))
        .count(connection)
        .await?)
}

impl UpdateFormRequest {
    /// The whole form as it would be after the change.
    fn onto(self, before: &FormResponse) -> CreateFormRequest {
        let mut success_message_translations = before.success_message_translations.clone();
        success_message_translations.extend(self.success_message_translations);
        CreateFormRequest {
            name: self.name.unwrap_or_else(|| before.name.clone()),
            description: self
                .description
                .unwrap_or_else(|| before.description.clone()),
            fields: self.fields.unwrap_or_else(|| before.fields.clone()),
            success_message: self
                .success_message
                .unwrap_or_else(|| before.success_message.clone()),
            success_message_translations,
            enabled: self.enabled.unwrap_or(before.enabled),
            max_submissions_per_hour: self
                .max_submissions_per_hour
                .unwrap_or(before.max_submissions_per_hour),
            notify: Some(self.notify.unwrap_or_else(|| before.notify.clone())),
            period: Some(self.period.unwrap_or(before.period)),
        }
    }
}

/// What a form is saved with.
struct FormValues {
    name: String,
    description: String,
    fields: Value,
    success_message: String,
    success_messages: Value,
    enabled: bool,
    max_submissions_per_hour: i32,
    notify: Vec<String>,
    period: FormPeriod,
}

impl FormValues {
    /// `before` are the fields that the form had.
    fn new(
        request: CreateFormRequest,
        before: &[FormField],
        languages: &ContentLanguages,
    ) -> PluginResult<Self> {
        let message = |text: &str, min: usize| {
            bounded_text(text, "Success message", min, MAX_SUCCESS_MESSAGE_CHARS)
        };
        let success_message = message(&request.success_message, 1)?;
        let mut success_messages =
            BTreeMap::from([(languages.default.clone(), success_message.clone())]);
        for (code, text) in request.success_message_translations {
            if languages.other(&code).is_none() {
                return Err(PluginError::bad_request(format!(
                    "`{code}` is not another language of the site",
                )));
            }
            let text = message(&text, 0)?;
            if !text.is_empty() {
                success_messages.insert(code, text);
            }
        }
        if !(1..=MAX_SUBMISSIONS_PER_HOUR).contains(&request.max_submissions_per_hour) {
            return Err(PluginError::bad_request(format!(
                "maxSubmissionsPerHour must be between 1 and {MAX_SUBMISSIONS_PER_HOUR}",
            )));
        }
        let fields = validate_fields(request.fields, before)?;
        Ok(Self {
            name: bounded_text(&request.name, "Name", 1, MAX_FORM_NAME_CHARS)?,
            description: bounded_text(
                &request.description,
                "Description",
                0,
                MAX_DESCRIPTION_CHARS,
            )?,
            fields: serde_json::to_value(fields).map_err(internal_serialize)?,
            success_message,
            success_messages: serde_json::json!(success_messages),
            enabled: request.enabled,
            max_submissions_per_hour: request.max_submissions_per_hour,
            notify: addresses(request.notify.unwrap_or_default())?,
            period: request.period.unwrap_or(FormPeriod::OF_SITE).checked()?,
        })
    }

    /// Names of the parts that are not the same as before.
    fn changed_from(
        &self,
        before: &FormResponse,
        languages: &ContentLanguages,
    ) -> PluginResult<Vec<String>> {
        let fields = serde_json::to_value(&before.fields).map_err(internal_serialize)?;
        let parts = [
            ("name", self.name != before.name),
            ("description", self.description != before.description),
            ("fields", self.fields != fields),
            ("enabled", self.enabled != before.enabled),
            (
                "maxSubmissionsPerHour",
                self.max_submissions_per_hour != before.max_submissions_per_hour,
            ),
            ("notify", self.notify != before.notify),
            ("period", self.period != before.period),
        ];
        let messages = languages.codes().into_iter().filter(|code| {
            let known = if *code == languages.default {
                Some(&before.success_message)
            } else {
                before.success_message_translations.get(code)
            };
            self.success_messages.get(code).and_then(Value::as_str) != known.map(String::as_str)
        });
        Ok(parts
            .into_iter()
            .filter(|(_, changed)| *changed)
            .map(|(part, _)| part.to_string())
            .chain(messages.map(|code| format!("successMessage.{code}")))
            .collect())
    }
}

async fn ensure_name_available<C>(
    connection: &C,
    name: &str,
    except_id: Option<&str>,
) -> PluginResult<()>
where
    C: ConnectionTrait,
{
    let mut find = definition::Entity::find().filter(definition::Column::Name.eq(name));
    if let Some(id) = except_id {
        find = find.filter(definition::Column::Id.ne(id));
    }
    if find.one(connection).await?.is_some() {
        return Err(
            PluginError::conflict("A form with that name already exists")
                .with_code("FORM_NAME_IN_USE"),
        );
    }
    Ok(())
}

/// The form, or who deleted it and when. Only for administrators.
async fn open_or_deleted(
    connection: &impl ConnectionTrait,
    id: &str,
) -> PluginResult<definition::Model> {
    let missing = || PluginError::not_found("Form not found");
    let id = canonical_id(id).ok_or_else(missing)?;
    if let Some(form) = definition::Entity::find_by_id(&id).one(connection).await? {
        return Ok(form);
    }
    let deletion = deletion::Entity::find_by_id(&id).one(connection).await?;
    Err(deletion.map_or_else(missing, |deletion| {
        PluginError::deleted(deletion.deleted_by, deletion.deleted_at.to_rfc3339())
    }))
}

async fn find_form(db: &DatabaseConnection, id: &str) -> PluginResult<definition::Model> {
    let id = canonical_id(id).ok_or_else(|| PluginError::not_found("Form not found"))?;
    definition::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Form not found"))
}

pub(crate) fn decode_fields(value: Value) -> PluginResult<Vec<FormField>> {
    serde_json::from_value(value).map_err(|error| {
        tracing::error!(%error, "Stored form field definition is invalid");
        PluginError::internal()
    })
}

/// Who hears of a response, each one once.
fn addresses(all: Vec<String>) -> PluginResult<Vec<String>> {
    let mut found: Vec<String> = vec![];
    for address in all.iter().map(|address| address.trim()).filter(|address| !address.is_empty()) {
        if !is_email(address) || address.chars().count() > MAX_EMAIL_CHARS {
            return Err(PluginError::bad_request("`notify` must have email addresses only")
                .with_code("INVALID_ADDRESS"));
        }
        if !found.iter().any(|known| known.eq_ignore_ascii_case(address)) {
            found.push(address.to_string());
        }
    }
    if found.len() > MAX_ADDRESSES {
        return Err(PluginError::bad_request(format!(
            "`notify` has at most {MAX_ADDRESSES} addresses"
        ))
        .with_code("TOO_MANY_ADDRESSES"));
    }
    Ok(found)
}

pub(crate) fn decode_addresses(stored: Value) -> PluginResult<Vec<String>> {
    serde_json::from_value(stored).map_err(|error| {
        tracing::error!(%error, "Stored addresses of a form are invalid");
        PluginError::internal()
    })
}

fn internal_serialize(error: serde_json::Error) -> PluginError {
    tracing::error!(%error, "Could not serialize validated form fields");
    PluginError::internal()
}

pub(crate) fn canonical_id(value: &str) -> Option<String> {
    let value = value.trim();
    (value.len() == ID_BYTES * 2
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    .then(|| value.to_string())
}

pub(crate) fn random_id() -> String {
    rand::random::<[u8; ID_BYTES]>().iter().fold(
        String::with_capacity(ID_BYTES * 2),
        |mut output, byte| {
            let _ = write!(output, "{byte:02x}");
            output
        },
    )
}

fn default_success_message() -> String {
    "Thanks - we received your response.".to_string()
}

const fn default_enabled() -> bool {
    true
}

const fn default_submissions_per_hour() -> i32 {
    DEFAULT_SUBMISSIONS_PER_HOUR
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    fn languages() -> ContentLanguages {
        serde_json::from_value(json!({
            "defaultLocale": "ko",
            "languages": [
                { "code": "en", "public": true },
                { "code": "ja", "public": false },
            ],
        }))
        .unwrap()
    }

    fn request(changes: Value) -> CreateFormRequest {
        let mut request = json!({
            "name": " 문의 ",
            "fields": [{ "id": "email", "label": "이메일", "kind": "email" }],
            "successMessage": " 접수했습니다. ",
            "enabled": true,
            "maxSubmissionsPerHour": 100,
        });
        request
            .as_object_mut()
            .unwrap()
            .extend(changes.as_object().unwrap().clone());
        serde_json::from_value(request).unwrap()
    }

    #[rstest]
    #[case::as_it_is(json!({}), true)]
    #[case::blank_name(json!({ "name": " " }), false)]
    #[case::blank_message(json!({ "successMessage": " " }), false)]
    #[case::translated(json!({ "successMessageTranslations": { "en": "Thanks." } }), true)]
    #[case::blank_translation(json!({ "successMessageTranslations": { "en": " " } }), true)]
    #[case::unknown_language(json!({ "successMessageTranslations": { "fr": "Merci." } }), false)]
    #[case::default_language_twice(json!({ "successMessageTranslations": { "ko": "감사합니다." } }), false)]
    #[case::no_responses(json!({ "maxSubmissionsPerHour": 0 }), false)]
    #[case::no_fields(json!({ "fields": [] }), false)]
    #[case::who_hears_of_it(json!({ "notify": ["a@example.com", " A@example.com ", ""] }), true)]
    #[case::no_address(json!({ "notify": ["a@example"] }), false)]
    #[case::a_period(json!({ "period": { "ofSite": false, "months": 12 } }), true)]
    #[case::no_period_to_choose(json!({ "period": { "ofSite": false, "months": 7 } }), false)]
    #[case::less_than_no_period(json!({ "period": { "ofSite": false, "months": -1 } }), false)]
    #[case::too_many_addresses(json!({ "notify": (0..11).map(|one| format!("{one}@example.com")).collect::<Vec<_>>() }), false)]
    fn forms_are_checked_when_they_are_saved(#[case] changes: Value, #[case] accepted: bool) {
        let values = FormValues::new(request(changes), &[], &languages());
        assert_eq!(values.is_ok(), accepted);
    }

    fn form(success_messages: Value) -> definition::Model {
        let now = chrono::Utc::now().fixed_offset();
        definition::Model {
            id: random_id(),
            name: String::new(),
            description: String::new(),
            fields: json!([]),
            success_message: "접수했습니다.".to_string(),
            success_messages,
            enabled: true,
            max_submissions_per_hour: 100,
            notify: json!(["a@example.com"]),
            keeps_months: Some(3),
            last_number: 0,
            edits: json!({}),
            created_by: String::new(),
            created_at: now,
            updated_at: now,
        }
    }

    #[rstest]
    #[case::default_language(None, "접수했습니다.")]
    #[case::translated(Some("en"), "Thanks.")]
    #[case::not_public_yet(Some("ja"), "접수했습니다.")]
    #[case::unknown(Some("fr"), "접수했습니다.")]
    fn visitors_read_the_message_in_their_language(
        #[case] asked: Option<&str>,
        #[case] expected: &str,
    ) {
        let translated =
            json!({ "ko": "접수했습니다.", "en": "Thanks.", "ja": "受け付けました。" });
        let message = message_for(&form(translated), &languages(), asked);
        assert_eq!(message, expected);
    }

    fn saved() -> FormResponse {
        let mut form = form(json!({ "ko": "접수했습니다.", "en": "Thanks." }));
        form.name = "문의".to_string();
        form.fields = json!([{ "id": "email", "label": "이메일", "kind": "email" }]);
        FormResponse::new(form, 0, &languages(), Period::Endless).unwrap()
    }

    #[rstest]
    #[case::nothing(json!({}), &[])]
    #[case::the_same_again(json!({ "name": " 문의 ", "successMessage": "접수했습니다." }), &[])]
    #[case::the_same_fields(json!({ "fields": [{ "id": "email", "label": "이메일 ", "kind": "email" }] }), &[])]
    #[case::settings(json!({ "name": "문의하기", "description": "답을 드립니다.", "enabled": false, "maxSubmissionsPerHour": 5 }), &["name", "description", "enabled", "maxSubmissionsPerHour"])]
    #[case::fields(json!({ "fields": [{ "id": "email", "label": "이메일", "kind": "email", "required": true }] }), &["fields"])]
    #[case::nobody_hears_of_it(json!({ "notify": [] }), &["notify"])]
    #[case::the_same_people(json!({ "notify": [" a@example.com"] }), &[])]
    #[case::the_period_of_the_site(json!({ "period": { "ofSite": true } }), &["period"])]
    #[case::no_end(json!({ "period": { "ofSite": false } }), &["period"])]
    #[case::the_same_period(json!({ "period": { "ofSite": false, "months": 3 } }), &[])]
    #[case::one_language(json!({ "successMessageTranslations": { "en": "Thank you." } }), &["successMessage.en"])]
    #[case::a_new_language(json!({ "successMessageTranslations": { "ja": "受け付けました。" } }), &["successMessage.ja"])]
    #[case::a_language_removed(json!({ "successMessageTranslations": { "en": "" } }), &["successMessage.en"])]
    #[case::default_language(json!({ "successMessage": "고맙습니다." }), &["successMessage.ko"])]
    fn only_what_differs_counts_as_changed(#[case] request: Value, #[case] parts: &[&str]) {
        let request: UpdateFormRequest = serde_json::from_value(request).unwrap();
        let before = saved();
        let values = FormValues::new(request.onto(&before), &before.fields, &languages()).unwrap();
        assert_eq!(values.changed_from(&before, &languages()).unwrap(), parts);
    }

    #[test]
    fn a_form_from_before_there_were_languages_keeps_its_message() {
        let old = FormResponse::new(form(json!({})), 3, &languages(), Period::Endless).unwrap();
        assert_eq!(old.success_message, "접수했습니다.");
        assert!(old.success_message_translations.is_empty());
        assert_eq!(old.submission_count, 3);
        assert_eq!(
            message_for(&form(json!({})), &languages(), Some("en")),
            "접수했습니다."
        );
    }

    #[test]
    fn public_ids_are_opaque_lowercase_hex() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(canonical_id(id), Some(id.to_string()));
        for invalid in [
            "",
            "0123",
            "0123456789ABCDEF0123456789ABCDEF",
            "../../etc/passwd",
        ] {
            assert_eq!(canonical_id(invalid), None, "accepted `{invalid}`");
        }
    }
}
