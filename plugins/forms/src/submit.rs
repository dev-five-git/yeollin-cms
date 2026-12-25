//! Taking in a response, with or without files.

use std::collections::BTreeMap;

use sea_orm::{
    sea_query::{Condition, Expr},
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QuerySelect, Set,
};
use serde::Serialize;
use site::Clock;
use yeollin_plugin::{
    yeollin_core::ContentLanguages, Event, EventBus, Mail, MailText, Mailer, PluginError,
    PluginResult, RuntimeStorage,
};

use crate::{
    fields::validate_answers,
    keeping::{night_of, period_of_site, FormPeriod},
    mails,
    models::{definition, file, submission},
    routes::{
        canonical_id, decode_addresses, decode_fields, message_for, random_id, SubmitFormRequest, SubmitFormResponse,
    },
    uploads::Upload,
    PLUGIN_NAME,
};

/// What a form takes in files within an hour. Everyone can send them, and they
/// must not fill the disk.
const MAX_FILE_BYTES_PER_HOUR: i64 = 500 * 1024 * 1024;

/// Public submissions deliberately omit values from the event envelope so PII
/// cannot accidentally reach audit history. Webhooks send the name of the form
/// and the number of the response.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormSubmitted {
    form_id: String,
    form_name: String,
    submission_id: String,
    number: i32,
}

impl Event for FormSubmitted {
    const NAME: &'static str = "forms.submitted";
}

/// The form if it takes another response with this many bytes of files.
pub(crate) async fn open_form(
    connection: &impl ConnectionTrait,
    id: &str,
    file_bytes: i64,
) -> PluginResult<definition::Model> {
    let closed = || PluginError::not_found("Form not found");
    let id = canonical_id(id).ok_or_else(closed)?;
    let form = definition::Entity::find_by_id(&id)
        .one(connection)
        .await?
        .filter(|form| form.enabled)
        .ok_or_else(closed)?;

    let since = chrono::Utc::now() - chrono::Duration::hours(1);
    let responses = submission::Entity::find()
        .filter(submission::Column::FormId.eq(&id))
        .filter(submission::Column::CreatedAt.gte(since))
        .count(connection)
        .await?;
    let bytes = file::Entity::find()
        .select_only()
        .column_as(file::Column::SizeBytes.sum(), "bytes")
        .filter(file::Column::FormId.eq(&id))
        .filter(file::Column::CreatedAt.gte(since))
        .into_tuple::<Option<i64>>()
        .one(connection)
        .await?
        .flatten()
        .unwrap_or_default();
    if responses >= u64::try_from(form.max_submissions_per_hour).unwrap_or_default()
        || (file_bytes > 0 && bytes + file_bytes > MAX_FILE_BYTES_PER_HOUR)
    {
        return Err(PluginError::too_many_requests(
            "This form has reached its submission limit. Please try again later.",
        ));
    }
    Ok(form)
}

/// Store a response whose files are in the storage under these ids.
pub(crate) async fn save(
    events: &EventBus,
    mailer: Mailer,
    request: SubmitFormRequest,
    uploads: &[(String, Upload)],
) -> PluginResult<SubmitFormResponse> {
    let mut transaction = events.begin().await?;
    let file_bytes = uploads.iter().map(|(_, upload)| upload.size_bytes).sum();
    let form = open_form(transaction.connection(), &request.form_id, file_bytes).await?;
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, upload) in uploads {
        let of_field = names.entry(upload.field_id.clone()).or_default();
        of_field.push(upload.name.clone());
    }
    let fields = decode_fields(form.fields.clone())?;
    let values = validate_answers(&fields, &request.values, &names)?;
    let languages = ContentLanguages::load(transaction.connection()).await?;
    let success_message = message_for(&form, &languages, request.locale.as_deref());

    // Nobody else writes until this is done, so no number is given twice.
    let number = form.last_number + 1;
    definition::Entity::update_many()
        .col_expr(definition::Column::LastNumber, Expr::value(number))
        .filter(definition::Column::Id.eq(&form.id))
        .exec(transaction.connection())
        .await?;
    let submission_id = random_id();
    let clock = Clock::read(transaction.connection()).await?;
    let now = clock.now;
    let site = period_of_site(transaction.connection()).await?;
    let period = FormPeriod::stored(form.keeps_months).within(site);
    submission::ActiveModel {
        id: Set(submission_id.clone()),
        form_id: Set(form.id.clone()),
        number: Set(number),
        form_name: Set(form.name.clone()),
        form_fields: Set(form.fields),
        values: Set(values),
        created_at: Set(now.into()),
        erase_at: Set(night_of(&clock, clock.today(), period).map(Into::into)),
    }
    .insert(transaction.connection())
    .await?;
    for (id, upload) in uploads {
        file::ActiveModel {
            id: Set(id.clone()),
            form_id: Set(form.id.clone()),
            submission_id: Set(submission_id.clone()),
            field_id: Set(upload.field_id.clone()),
            name: Set(upload.name.clone()),
            mime_type: Set(upload.mime_type.to_string()),
            size_bytes: Set(upload.size_bytes),
            created_at: Set(now.into()),
        }
        .insert(transaction.connection())
        .await?;
    }
    if mailer.is_there() {
        for address in decode_addresses(form.notify)? {
            let page = format!("/forms/submissions?form={}&response={submission_id}", form.id);
            let mail = Mail {
                template: mails::RECEIVED,
                to: address,
                locale: None,
                values: vec![
                    (mails::FORM_NAME, MailText::Plain(form.name.clone())),
                    (mails::NUMBER, MailText::Plain(number.to_string())),
                    (mails::RECEIVED_AT, MailText::Plain(clock.shown(now))),
                    (mails::LINK, MailText::AdminPage(page)),
                ],
                until: None,
                person: None,
                about: None,
            };
            mailer.send(transaction.connection(), mail).await?;
        }
    }
    transaction
        .emit(&FormSubmitted {
            form_id: form.id,
            form_name: form.name,
            submission_id: submission_id.clone(),
            number,
        })
        .await?;
    transaction.commit().await?;
    Ok(SubmitFormResponse {
        submission_id,
        success_message,
    })
}

/// Put the files into the storage and save the response. The files go again if
/// it is refused.
///
/// This runs on even if the sender hangs up, who would otherwise leave files
/// that belong to nothing.
pub(crate) async fn save_with_files(
    events: EventBus,
    mailer: Mailer,
    storage: RuntimeStorage,
    request: SubmitFormRequest,
    uploads: Vec<Upload>,
) -> PluginResult<SubmitFormResponse> {
    let run = async move {
        let uploads: Vec<_> = uploads
            .into_iter()
            .map(|upload| (random_id(), upload))
            .collect();
        let result = async {
            for (id, upload) in &uploads {
                storage
                    .store_file(PLUGIN_NAME, id, upload.file.path())
                    .await?;
            }
            save(&events, mailer, request, &uploads).await
        }
        .await;
        if result.is_err() {
            for (id, _) in &uploads {
                if let Err(error) = storage.remove_file(PLUGIN_NAME, id).await {
                    tracing::error!(%error, %id, "Could not remove a file of a refused response");
                }
            }
        }
        result
    };
    tokio::spawn(run).await.map_err(|error| {
        tracing::error!(%error, "Saving a response with files broke off");
        PluginError::internal()
    })?
}

/// Delete files for good, before the rows that lead to them. If one cannot be
/// removed, its response stays, so nobody thinks that it is gone.
pub(crate) async fn delete_files(
    connection: &impl ConnectionTrait,
    storage: &RuntimeStorage,
    which: Condition,
) -> PluginResult<()> {
    let files = file::Entity::find()
        .filter(which.clone())
        .all(connection)
        .await?;
    for file in files {
        storage.remove_file(PLUGIN_NAME, &file.id).await?;
    }
    file::Entity::delete_many()
        .filter(which)
        .exec(connection)
        .await?;
    Ok(())
}
