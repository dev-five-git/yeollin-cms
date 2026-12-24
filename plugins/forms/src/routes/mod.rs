//! Form definitions, public submission, and administrator inbox routes.

pub mod submissions;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use axum::{extract::Query, Extension, Json};
use sea_orm::{
    sea_query::Expr, ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::ContentLanguages, Authorize, CurrentUser, Event, EventBus, PluginError,
    PluginResult,
};

use crate::{
    fields::{bounded_text, validate_answers, validate_fields, FormField},
    models::{definition, submission},
};

const DEFAULT_PAGE_SIZE: u64 = 25;
const MAX_PAGE_SIZE: u64 = 100;
const ID_BYTES: usize = 16;
const MAX_FORM_NAME_CHARS: usize = 120;
const MAX_DESCRIPTION_CHARS: usize = 500;
const MAX_SUCCESS_MESSAGE_CHARS: usize = 240;
const DEFAULT_SUBMISSIONS_PER_HOUR: i32 = 100;
const MAX_SUBMISSIONS_PER_HOUR: i32 = 10_000;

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
}

#[derive(Clone, Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFormRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub fields: Vec<FormField>,
    /// In the default language of the site.
    pub success_message: String,
    /// In the other languages of the site, by code. Those left out are removed.
    #[serde(default)]
    pub success_message_translations: BTreeMap<String, String>,
    pub enabled: bool,
    pub max_submissions_per_hour: i32,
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
    /// How many responses there are.
    pub submission_count: u64,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListFormsResponse {
    pub forms: Vec<FormResponse>,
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

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListFormSubmissionsQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FormSubmissionResponse {
    pub id: String,
    pub form_id: String,
    pub form_name: String,
    pub fields: Vec<FormField>,
    pub values: Value,
    pub created_at: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListFormSubmissionsResponse {
    pub submissions: Vec<FormSubmissionResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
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
}

impl Event for FormChanged {
    const NAME: &'static str = "forms.changed";
    const AUDIT: bool = true;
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
}

/// Public submissions deliberately omit values from the event envelope so PII
/// cannot accidentally reach audit history or a generic webhook subscriber.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormSubmitted {
    form_id: String,
    submission_id: String,
}

impl Event for FormSubmitted {
    const NAME: &'static str = "forms.submitted";
}

/// List every administrator-managed form.
#[vespera::route(get, tags = ["forms"])]
pub async fn list_forms(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListFormsResponse>, PluginError> {
    current.require_staff()?;
    let languages = ContentLanguages::load(&db).await?;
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
            FormResponse::new(form, u64::try_from(count).unwrap_or_default(), &languages)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(ListFormsResponse { forms }))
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
    let languages = ContentLanguages::load(transaction.connection()).await?;
    let values = FormValues::new(
        UpdateFormRequest {
            name: request.name,
            description: request.description,
            fields: request.fields,
            success_message: request.success_message,
            success_message_translations: request.success_message_translations,
            enabled: request.enabled,
            max_submissions_per_hour: request.max_submissions_per_hour,
        },
        &[],
        &languages,
    )?;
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
        last_number: Set(0),
        created_by: Set(current.sub.clone()),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
    }
    .insert(transaction.connection())
    .await?;
    let response = FormResponse::new(model, 0, &languages)?;
    transaction
        .emit(&FormChanged {
            actor: current.sub,
            form_id: response.id.clone(),
            name: response.name.clone(),
            enabled: response.enabled,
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
    let form = find_form(&db, &id).await?;
    let languages = ContentLanguages::load(&db).await?;
    let count = count_submissions(&db, &form.id).await?;
    Ok(Json(FormResponse::new(form, count, &languages)?))
}

/// Replace a form definition while preserving submissions with their original field snapshots.
#[vespera::route(put, path = "/{id}", tags = ["forms"])]
pub async fn update_form(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(request): Json<UpdateFormRequest>,
) -> Result<Json<FormResponse>, PluginError> {
    current.require_staff()?;
    let id = canonical_id(&id).ok_or_else(|| PluginError::not_found("Form not found"))?;
    let mut transaction = events.begin().await?;
    let Some(existing) = definition::Entity::find_by_id(&id)
        .one(transaction.connection())
        .await?
    else {
        return Err(PluginError::not_found("Form not found"));
    };
    let languages = ContentLanguages::load(transaction.connection()).await?;
    let before = decode_fields(existing.fields.clone())?;
    let values = FormValues::new(request, &before, &languages)?;
    ensure_name_available(transaction.connection(), &values.name, Some(&id)).await?;
    let mut active: definition::ActiveModel = existing.into();
    active.name = Set(values.name);
    active.description = Set(values.description);
    active.fields = Set(values.fields);
    active.success_message = Set(values.success_message);
    active.success_messages = Set(values.success_messages);
    active.enabled = Set(values.enabled);
    active.max_submissions_per_hour = Set(values.max_submissions_per_hour);
    active.updated_at = Set(chrono::Utc::now().into());
    let model = active.update(transaction.connection()).await?;
    let count = count_submissions(transaction.connection(), &id).await?;
    let response = FormResponse::new(model, count, &languages)?;
    transaction
        .emit(&FormChanged {
            actor: current.sub,
            form_id: response.id.clone(),
            name: response.name.clone(),
            enabled: response.enabled,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(response))
}

/// Delete a form and its submissions in the same transaction.
#[vespera::route(delete, path = "/{id}", tags = ["forms"])]
pub async fn delete_form(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<DeleteFormResponse>, PluginError> {
    current.require_staff()?;
    let id = canonical_id(&id).ok_or_else(|| PluginError::not_found("Form not found"))?;
    let mut transaction = events.begin().await?;
    let Some(form) = definition::Entity::find_by_id(&id)
        .one(transaction.connection())
        .await?
    else {
        return Err(PluginError::not_found("Form not found"));
    };
    let deleted = submission::Entity::delete_many()
        .filter(submission::Column::FormId.eq(&id))
        .exec(transaction.connection())
        .await?;
    definition::Entity::delete_by_id(&id)
        .exec(transaction.connection())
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

/// Validate and store one public form submission.
#[vespera::route(post, path = "/submit", tags = ["forms"])]
pub async fn submit_form(
    Extension(events): Extension<EventBus>,
    Json(request): Json<SubmitFormRequest>,
) -> Result<Json<SubmitFormResponse>, PluginError> {
    let form_id =
        canonical_id(&request.form_id).ok_or_else(|| PluginError::not_found("Form not found"))?;
    let mut transaction = events.begin().await?;
    let Some(form) = definition::Entity::find_by_id(&form_id)
        .one(transaction.connection())
        .await?
    else {
        return Err(PluginError::not_found("Form not found"));
    };
    if !form.enabled {
        return Err(PluginError::not_found("Form not found"));
    }
    let fields = decode_fields(form.fields.clone())?;
    let values = validate_answers(&fields, &request.values)?;
    let submitted_since = chrono::Utc::now() - chrono::Duration::hours(1);
    let submissions_this_hour = submission::Entity::find()
        .filter(submission::Column::FormId.eq(&form_id))
        .filter(submission::Column::CreatedAt.gte(submitted_since))
        .count(transaction.connection())
        .await?;
    if submissions_this_hour >= u64::try_from(form.max_submissions_per_hour).unwrap_or_default() {
        return Err(PluginError::too_many_requests(
            "This form has reached its submission limit. Please try again later.",
        ));
    }

    let languages = ContentLanguages::load(transaction.connection()).await?;
    let success_message = message_for(&form, &languages, request.locale.as_deref());
    // Nobody else writes until this is done, so no number is given twice.
    let number = form.last_number + 1;
    definition::Entity::update_many()
        .col_expr(definition::Column::LastNumber, Expr::value(number))
        .filter(definition::Column::Id.eq(&form_id))
        .exec(transaction.connection())
        .await?;
    let submission_id = random_id();
    let now = chrono::Utc::now();
    submission::ActiveModel {
        id: Set(submission_id.clone()),
        form_id: Set(form_id.clone()),
        number: Set(number),
        form_name: Set(form.name),
        form_fields: Set(form.fields),
        values: Set(values),
        created_at: Set(now.into()),
    }
    .insert(transaction.connection())
    .await?;
    transaction
        .emit(&FormSubmitted {
            form_id,
            submission_id: submission_id.clone(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(SubmitFormResponse {
        submission_id,
        success_message,
    }))
}

/// Read preserved submission snapshots for one form. The current admin screen
/// uses it until the new inbox takes its place.
#[vespera::route(get, path = "/{id}/submissions", tags = ["forms"])]
pub async fn list_form_submissions(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Query(query): Query<ListFormSubmissionsQuery>,
) -> Result<Json<ListFormSubmissionsResponse>, PluginError> {
    current.require_staff()?;
    let form = find_form(&db, &id).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let paginator = submission::Entity::find()
        .filter(submission::Column::FormId.eq(form.id))
        .order_by(submission::Column::CreatedAt, Order::Desc)
        .paginate(&db, page_size);
    let total = paginator.num_items().await?;
    let submissions = paginator
        .fetch_page(page - 1)
        .await?
        .into_iter()
        .map(FormSubmissionResponse::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(ListFormSubmissionsResponse {
        submissions,
        total,
        page,
        page_size,
    }))
}

impl FormResponse {
    fn new(
        model: definition::Model,
        submission_count: u64,
        languages: &ContentLanguages,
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
            submission_count,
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
fn message_for(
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

impl TryFrom<submission::Model> for FormSubmissionResponse {
    type Error = PluginError;

    fn try_from(model: submission::Model) -> Result<Self, Self::Error> {
        Ok(Self {
            id: model.id,
            form_id: model.form_id,
            form_name: model.form_name,
            fields: decode_fields(model.form_fields)?,
            values: model.values,
            created_at: model.created_at.to_rfc3339(),
        })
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
}

impl FormValues {
    /// `before` are the fields that the form had.
    fn new(
        request: UpdateFormRequest,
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
        })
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

async fn find_form(db: &DatabaseConnection, id: &str) -> PluginResult<definition::Model> {
    let id = canonical_id(id).ok_or_else(|| PluginError::not_found("Form not found"))?;
    definition::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Form not found"))
}

fn decode_fields(value: Value) -> PluginResult<Vec<FormField>> {
    serde_json::from_value(value).map_err(|error| {
        tracing::error!(%error, "Stored form field definition is invalid");
        PluginError::internal()
    })
}

fn internal_serialize(error: serde_json::Error) -> PluginError {
    tracing::error!(%error, "Could not serialize validated form fields");
    PluginError::internal()
}

fn canonical_id(value: &str) -> Option<String> {
    let value = value.trim();
    (value.len() == ID_BYTES * 2
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    .then(|| value.to_string())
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

    fn request(changes: Value) -> UpdateFormRequest {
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
            last_number: 0,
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

    #[test]
    fn a_form_from_before_there_were_languages_keeps_its_message() {
        let old = FormResponse::new(form(json!({})), 3, &languages()).unwrap();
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
