//! Taking in a response, with or without files.

use std::collections::BTreeMap;

use sea_orm::{
    sea_query::{Condition, Expr},
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QuerySelect, Set,
};
use serde::Serialize;
use serde_json::Value;
use site::Clock;
use yeollin_plugin::{
    uploads::{are_same, Earlier, Upload},
    yeollin_core::{in_same_request, ContentLanguages, EventTransaction},
    Event, EventBus, Mail, MailText, Mailer, PluginError, PluginResult, RuntimeStorage,
};

use crate::{
    fields::validate_answers,
    keeping::{night_of, period_of_site, FormPeriod},
    mails,
    models::{definition, file, submission},
    routes::{
        canonical_id, decode_addresses, decode_fields, message_for, random_id, SubmitFormRequest, SubmitFormResponse,
    },
    PLUGIN_NAME,
};

/// What a form takes in files within an hour. Everyone can send them, and they
/// must not fill the disk.
const MAX_FILE_BYTES_PER_HOUR: i64 = 500 * 1024 * 1024;

/// How requests call what they make.
pub(crate) const MADE: &str = "forms/submissions";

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

/// The form if visitors can see it.
pub(crate) async fn open_form(
    connection: &impl ConnectionTrait,
    id: &str,
) -> PluginResult<definition::Model> {
    let closed = || PluginError::not_found("Form not found");
    let id = canonical_id(id).ok_or_else(closed)?;
    definition::Entity::find_by_id(&id)
        .one(connection)
        .await?
        .filter(|form| form.enabled)
        .ok_or_else(closed)
}

/// Refuse if the form takes no other response with this many bytes of files.
pub(crate) async fn check_room(
    connection: &impl ConnectionTrait,
    form: &definition::Model,
    file_bytes: i64,
) -> PluginResult<()> {
    let since = chrono::Utc::now() - chrono::Duration::hours(1);
    let responses = submission::Entity::find()
        .filter(submission::Column::FormId.eq(&form.id))
        .filter(submission::Column::CreatedAt.gte(since))
        .count(connection)
        .await?;
    let bytes = file::Entity::find()
        .select_only()
        .column_as(file::Column::SizeBytes.sum(), "bytes")
        .filter(file::Column::FormId.eq(&form.id))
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
    Ok(())
}

/// The response that this request has made before, if it said the same. Someone who has
/// changed an answer since means another one, as nobody can change what was sent.
async fn same_before(
    transaction: &EventTransaction,
    storage: Option<&RuntimeStorage>,
    form_id: &str,
    values: &Value,
    uploads: &[(String, Upload)],
) -> PluginResult<Option<String>> {
    let db = transaction.connection();
    let Some(made) = transaction.made_before(MADE, "").await? else { return Ok(None) };
    let before = submission::Entity::find_by_id(&made.record_id).one(db).await?;
    let is_same = |own: &submission::Model| own.form_id == form_id && own.values == *values;
    let Some(before) = before.filter(is_same) else { return Ok(None) };
    let own = file::Entity::find().filter(file::Column::SubmissionId.eq(&before.id)).all(db).await?;
    let own = own.iter().map(|file| Earlier {
        key: &file.id,
        part: &file.field_id,
        name: &file.name,
        size_bytes: file.size_bytes,
    });
    let is_same = are_same(storage, PLUGIN_NAME, own.collect(), uploads).await?;
    Ok(is_same.then_some(before.id))
}

pub(crate) struct Saved {
    pub response: SubmitFormResponse,
    /// Whether the files belong to the response now, or to nothing.
    pub keeps_files: bool,
}

/// Store a response whose files are in the storage under these ids.
pub(crate) async fn save(
    events: &EventBus,
    mailer: Mailer,
    storage: Option<&RuntimeStorage>,
    request: SubmitFormRequest,
    uploads: &[(String, Upload)],
) -> PluginResult<Saved> {
    let mut transaction = events.begin().await?;
    let form = open_form(transaction.connection(), &request.form_id).await?;
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, upload) in uploads {
        let of_field = names.entry(upload.field_id.clone()).or_default();
        of_field.push(upload.name.clone());
    }
    let fields = decode_fields(form.fields.clone())?;
    let values = validate_answers(&fields, &request.values, &names)?;
    let languages = ContentLanguages::load(transaction.connection()).await?;
    let success_message = message_for(&form, &languages, request.locale.as_deref());
    let before = same_before(&transaction, storage, &form.id, &values, uploads).await?;
    if let Some(submission_id) = before {
        let response = SubmitFormResponse { submission_id, success_message };
        return Ok(Saved { response, keeps_files: false });
    }
    let file_bytes = uploads.iter().map(|(_, upload)| upload.size_bytes).sum();
    check_room(transaction.connection(), &form, file_bytes).await?;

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
    transaction.made(MADE, "", &submission_id).await?;
    transaction
        .emit(&FormSubmitted {
            form_id: form.id,
            form_name: form.name,
            submission_id: submission_id.clone(),
            number,
        })
        .await?;
    transaction.commit().await?;
    let response = SubmitFormResponse { submission_id, success_message };
    Ok(Saved { response, keeps_files: true })
}

/// Put the files into the storage and save the response. The files go again if
/// they belong to nothing after that.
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
            save(&events, mailer, Some(&storage), request, &uploads).await
        }
        .await;
        if !result.as_ref().is_ok_and(|saved| saved.keeps_files) {
            for (id, _) in &uploads {
                if let Err(error) = storage.remove_file(PLUGIN_NAME, id).await {
                    tracing::error!(%error, %id, "Could not remove a file that belongs to nothing");
                }
            }
        }
        result.map(|saved| saved.response)
    };
    tokio::spawn(in_same_request(run)).await.map_err(|error| {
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

#[cfg(test)]
mod tests {
    use std::io::Write;

    use rstest::rstest;
    use sea_orm::Database;
    use serde_json::json;
    use vespera::tempfile::{tempdir, NamedTempFile};
    use yeollin_plugin::yeollin_core::{migrate_core, requested_as};

    use super::*;

    const NUMBER: &str = "0b6f0b1e-7d0c-4f8e";
    const FORM: &str = "0123456789abcdef0123456789abcdef";

    async fn site(most: i32) -> EventBus {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        definition::ActiveModel {
            id: Set(FORM.to_string()),
            name: Set("신청".to_string()),
            description: Set(String::new()),
            fields: Set(json!([
                { "id": "name", "label": "이름", "kind": "text", "required": true },
                { "id": "ticket", "label": "파일", "kind": "file", "maxFiles": 2 },
            ])),
            success_message: Set("접수했습니다.".to_string()),
            success_messages: Set(json!({ "ko": "접수했습니다." })),
            enabled: Set(true),
            max_submissions_per_hour: Set(most),
            notify: Set(json!([])),
            last_number: Set(0),
            created_at: Set(chrono::Utc::now().into()),
            updated_at: Set(chrono::Utc::now().into()),
            created_by: Set("admin".to_string()),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        EventBus::new(db, []).unwrap()
    }

    fn upload(text: &str) -> Upload {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(text.as_bytes()).unwrap();
        Upload {
            field_id: "ticket".to_string(),
            name: "ticket.txt".to_string(),
            mime_type: "text/plain",
            size_bytes: text.len() as i64,
            file,
        }
    }

    #[rstest]
    #[case::same(Some(NUMBER), "하늘", &[], 1)]
    #[case::same_with_files(Some(NUMBER), "하늘", &["one", "two"], 1)]
    #[case::other_answer(Some(NUMBER), "바다", &[], 2)]
    #[case::other_answer_with_files(Some(NUMBER), "바다", &["one"], 2)]
    #[case::without_a_number(None, "하늘", &[], 2)]
    #[tokio::test]
    async fn the_same_response_counts_once(
        #[case] number: Option<&str>,
        #[case] name: &str,
        #[case] files: &[&str],
        #[case] count: usize,
    ) {
        // No room for a third one, which what comes again does not need.
        let events = site(i32::try_from(count).unwrap()).await;
        let folder = tempdir().unwrap();
        let storage = RuntimeStorage::new(folder.path());
        let mut messages = vec![];
        for name in ["하늘", name] {
            let request: SubmitFormRequest = serde_json::from_value(json!({
                "formId": FORM,
                "values": { "name": name },
            }))
            .unwrap();
            let uploads: Vec<_> = files.iter().map(|text| upload(text)).collect();
            let (events, storage) = (events.clone(), storage.clone());
            let send = async {
                match uploads.is_empty() {
                    true => save(&events, Mailer::default(), None, request, &[]).await.map(|own| own.response),
                    false => save_with_files(events, Mailer::default(), storage, request, uploads).await,
                }
            };
            let sent = match number {
                Some(number) => requested_as(number.to_string(), send).await,
                None => send.await,
            };
            messages.push(sent.unwrap().success_message);
        }
        assert_eq!(messages, ["접수했습니다."; 2]);
        let db = events.database();
        assert_eq!(submission::Entity::find().count(db).await.unwrap(), count as u64);
        let stored = file::Entity::find().all(db).await.unwrap();
        assert_eq!(stored.len(), count * files.len());
        for file in stored {
            assert!(storage.open_file(PLUGIN_NAME, &file.id).await.is_ok());
        }
    }
}
