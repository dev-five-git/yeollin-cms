//! Taking in an inquiry, with or without files.

use std::collections::BTreeMap;

use sea_orm::{
    sea_query::OnConflict, ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use tokio::io::{AsyncRead, AsyncReadExt};
use vespera::Schema;
use yeollin_plugin::{
    uploads::Upload,
    yeollin_core::{in_same_request, is_email, random_id, ContentLanguages, EventTransaction},
    Event, EventBus, Mail, MailText, Mailer, PluginError, PluginResult, RuntimeStorage,
};

use crate::{
    mails,
    models::{entries, files, numbers},
    settings::InquirySettings,
    state::{period, to_store, InquiryState},
    PLUGIN_NAME,
};

/// Everyone can send them, and they must fill neither the list nor the disk.
const MAX_PER_HOUR: u64 = 100;
const MAX_FILE_BYTES_PER_HOUR: i64 = 500 * 1024 * 1024;
/// As many as a field of a form can take.
const MAX_FILES: usize = 3;
/// Name of the parts with files.
const FILES: &str = "files";

const MAX_NAME_CHARS: usize = 50;
const MAX_EMAIL_CHARS: usize = 254;
const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_CHARS: usize = 10_000;

/// How requests call what they make.
const MADE: &str = "inquiries";

#[derive(Clone, Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmitInquiryRequest {
    pub name: Option<String>,
    /// Where the answer goes.
    pub email: Option<String>,
    pub title: Option<String>,
    pub body: Option<String>,
    /// Whether the person agrees to the consent of `GET /public`. Nobody can send an inquiry
    /// without that.
    pub agreed: Option<bool>,
    /// Language of the person, in which the answer goes out.
    pub locale: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SubmitInquiryResponse {
    pub inquiry_id: String,
}

/// Neither who asks nor what, as webhooks send it on.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InquiryReceived {
    inquiry_id: String,
    number: i32,
}

impl Event for InquiryReceived {
    const NAME: &'static str = "inquiries.received";
}

/// What someone asks, once nothing is wrong with it.
struct Asked {
    name: String,
    email: String,
    title: String,
    body: String,
    locale: Option<String>,
    member_id: Option<String>,
}

fn written(text: Option<String>, most: usize) -> Result<String, &'static str> {
    let text = text.unwrap_or_default();
    match text.chars().count() {
        _ if text.trim().is_empty() => Err("missing"),
        length if length > most => Err("tooLong"),
        _ => Ok(text),
    }
}

/// In one line, as it goes into a mail.
fn line(text: Option<String>, most: usize) -> Result<String, &'static str> {
    let text = text.unwrap_or_default();
    written(Some(text.split_whitespace().collect::<Vec<_>>().join(" ")), most)
}

fn email(text: Option<String>) -> Result<String, &'static str> {
    let email = line(text, MAX_EMAIL_CHARS)?;
    if is_email(&email) { Ok(email) } else { Err("format") }
}

impl Asked {
    fn new(
        request: SubmitInquiryRequest,
        member_id: Option<String>,
        languages: &ContentLanguages,
    ) -> PluginResult<Self> {
        let mut problems = BTreeMap::new();
        let mut take = |field, own: Result<String, &'static str>| {
            own.unwrap_or_else(|problem| {
                problems.insert(field, problem);
                String::new()
            })
        };
        let asked = Self {
            name: take("name", line(request.name, MAX_NAME_CHARS)),
            email: take("email", email(request.email)),
            title: take("title", line(request.title, MAX_TITLE_CHARS)),
            body: take("body", written(request.body, MAX_BODY_CHARS)),
            locale: request.locale.filter(|code| languages.shows(code)),
            member_id,
        };
        if request.agreed != Some(true) {
            problems.insert("agreed", "missing");
        }
        if problems.is_empty() { Ok(asked) } else { Err(PluginError::invalid_fields(problems)) }
    }

    fn is(&self, before: &entries::Model) -> bool {
        (&self.name, &self.email, &self.title, &self.body, &self.locale, &self.member_id)
            == (
                &before.name,
                &before.email,
                &before.title,
                &before.body,
                &before.locale,
                &before.member_id,
            )
    }
}

/// For the parts with files, before and after each of them.
pub(crate) fn check_file(part: &str, count: usize) -> PluginResult<()> {
    if part != FILES {
        return Err(PluginError::bad_request(format!("Files must be called `{FILES}`")));
    }
    if count > MAX_FILES {
        return Err(PluginError::bad_request("An inquiry takes at most 3 files")
            .with_code("TOO_MANY_FILES"));
    }
    Ok(())
}

/// Refuse if there is too much already within the last hour.
pub(crate) async fn check_room(db: &impl ConnectionTrait, file_bytes: i64) -> PluginResult<()> {
    let since = chrono::Utc::now() - chrono::Duration::hours(1);
    let count = entries::Entity::find()
        .filter(entries::Column::CreatedAt.gte(since))
        .count(db)
        .await?;
    let bytes = files::Entity::find()
        .select_only()
        .column_as(files::Column::SizeBytes.sum(), "bytes")
        .filter(files::Column::CreatedAt.gte(since))
        .into_tuple::<Option<i64>>()
        .one(db)
        .await?
        .flatten()
        .unwrap_or_default();
    if count >= MAX_PER_HOUR || (file_bytes > 0 && bytes + file_bytes > MAX_FILE_BYTES_PER_HOUR) {
        return Err(PluginError::too_many_requests(
            "There are too many inquiries right now. Please try again later.",
        ));
    }
    Ok(())
}

/// Files that are in the storage under these IDs.
pub(crate) type Stored = [(String, Upload)];

/// The inquiry that this request has made before, if it said the same. Someone who has
/// changed the text since means another one, as nobody can change what was sent.
async fn same_before(
    transaction: &EventTransaction,
    storage: Option<&RuntimeStorage>,
    asked: &Asked,
    uploads: &Stored,
) -> PluginResult<Option<String>> {
    let db = transaction.connection();
    let Some(made) = transaction.made_before(MADE, "").await? else { return Ok(None) };
    let before = entries::Entity::find_by_id(&made.record_id).one(db).await?;
    let Some(before) = before.filter(|before| asked.is(before)) else { return Ok(None) };
    let own = files::Entity::find()
        .filter(files::Column::EntryId.eq(&before.id))
        .order_by_asc(files::Column::Id)
        .all(db)
        .await?;
    if own.len() != uploads.len() {
        return Ok(None);
    }
    let mut left: Vec<&files::Model> = own.iter().collect();
    for (_, upload) in uploads {
        let Some(storage) = storage else { return Ok(None) };
        let mut found = None;
        for (index, file) in left.iter().enumerate() {
            if file.name == upload.name
                && file.size_bytes == upload.size_bytes
                && has_same_bytes(storage, file, upload).await?
            {
                found = Some(index);
                break;
            }
        }
        let Some(index) = found else { return Ok(None) };
        left.swap_remove(index);
    }
    Ok(Some(before.id))
}

async fn has_same_bytes(
    storage: &RuntimeStorage,
    file: &files::Model,
    upload: &Upload,
) -> PluginResult<bool> {
    let before = storage.open_file(PLUGIN_NAME, &file.id).await?;
    let now = tokio::fs::File::open(upload.file.path()).await.map_err(unreadable)?;
    same_bytes(before, now).await.map_err(unreadable)
}

fn unreadable(error: std::io::Error) -> PluginError {
    tracing::error!(%error, "Could not read a file of an inquiry");
    PluginError::internal()
}

async fn same_bytes(
    one: impl AsyncRead + Unpin,
    other: impl AsyncRead + Unpin,
) -> std::io::Result<bool> {
    let size = 64 * 1024;
    let (mut one, mut other) = (one.take(u64::MAX), other.take(u64::MAX));
    loop {
        let (mut first, mut second) = (Vec::with_capacity(size), Vec::with_capacity(size));
        (&mut one).take(size as u64).read_to_end(&mut first).await?;
        (&mut other).take(size as u64).read_to_end(&mut second).await?;
        if first != second {
            return Ok(false);
        }
        if first.is_empty() {
            return Ok(true);
        }
    }
}

/// Nobody else writes until the transaction is done, so no number is given twice.
async fn next_number(db: &impl ConnectionTrait) -> PluginResult<i32> {
    let last = numbers::Entity::find_by_id(PLUGIN_NAME).one(db).await?;
    let number = last.map_or(0, |own| own.last) + 1;
    let own = numbers::ActiveModel { id: Set(PLUGIN_NAME.to_string()), last: Set(number) };
    numbers::Entity::insert(own)
        .on_conflict(
            OnConflict::column(numbers::Column::Id)
                .update_column(numbers::Column::Last)
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    Ok(number)
}

/// Whether these files belong to the inquiry now, or to nothing.
pub(crate) struct Saved {
    pub response: SubmitInquiryResponse,
    pub keeps_files: bool,
}

/// Store an inquiry whose files are in the storage.
pub(crate) async fn save(
    events: &EventBus,
    mailer: Mailer,
    storage: Option<&RuntimeStorage>,
    request: SubmitInquiryRequest,
    member_id: Option<String>,
    uploads: &Stored,
) -> PluginResult<Saved> {
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let languages = ContentLanguages::load(db).await?;
    let settings = InquirySettings::read(db).await?;
    let period = period(db).await?;
    let consent = settings.consent_in(&languages, request.locale.as_deref(), period);
    let asked = Asked::new(request, member_id, &languages)?;
    if let Some(inquiry_id) = same_before(&transaction, storage, &asked, uploads).await? {
        let response = SubmitInquiryResponse { inquiry_id };
        return Ok(Saved { response, keeps_files: false });
    }
    check_room(db, uploads.iter().map(|(_, upload)| upload.size_bytes).sum()).await?;

    let (id, number) = (random_id(), next_number(db).await?);
    let clock = Clock::read(db).await?;
    let now = clock.now;
    entries::ActiveModel {
        id: Set(id.clone()),
        number: Set(number),
        name: Set(asked.name),
        email: Set(asked.email),
        title: Set(asked.title),
        body: Set(asked.body),
        locale: Set(asked.locale),
        member_id: Set(asked.member_id),
        consent: Set(consent.label),
        consent_details: Set(consent.details),
        state: Set(InquiryState::Received.name().to_string()),
        assignee: Set(None),
        draft: Set(None),
        draft_by: Set(None),
        draft_at: Set(None),
        draft_revision: Set(0),
        keeps_months: Set(to_store(period)),
        done_at: Set(None),
        erase_at: Set(None),
        created_at: Set(now.into()),
    }
    .insert(db)
    .await?;
    for (file_id, upload) in uploads {
        files::ActiveModel {
            id: Set(file_id.clone()),
            entry_id: Set(id.clone()),
            name: Set(upload.name.clone()),
            mime_type: Set(upload.mime_type.to_string()),
            size_bytes: Set(upload.size_bytes),
            created_at: Set(now.into()),
        }
        .insert(db)
        .await?;
    }
    for address in settings.notify {
        let mail = Mail {
            template: mails::RECEIVED,
            to: address,
            locale: None,
            values: vec![
                (mails::RECEIVED_AT, MailText::Plain(clock.shown(now))),
                (mails::LINK, MailText::AdminPage(format!("/inquiries/{id}"))),
            ],
            until: None,
            person: None,
            about: None,
        };
        mailer.send(db, mail).await?;
    }
    transaction.made(MADE, "", &id).await?;
    transaction.emit(&InquiryReceived { inquiry_id: id.clone(), number }).await?;
    transaction.commit().await?;
    Ok(Saved { response: SubmitInquiryResponse { inquiry_id: id }, keeps_files: true })
}

/// Put the files into the storage and save the inquiry. The files go again if they belong to
/// nothing after that.
///
/// This runs on even if the sender hangs up, who would otherwise leave files behind.
pub(crate) async fn save_with_files(
    events: EventBus,
    mailer: Mailer,
    storage: RuntimeStorage,
    request: SubmitInquiryRequest,
    member_id: Option<String>,
    uploads: Vec<Upload>,
) -> PluginResult<SubmitInquiryResponse> {
    let run = async move {
        let uploads: Vec<_> = uploads.into_iter().map(|upload| (random_id(), upload)).collect();
        let result = async {
            for (id, upload) in &uploads {
                storage.store_file(PLUGIN_NAME, id, upload.file.path()).await?;
            }
            save(&events, mailer, Some(&storage), request, member_id, &uploads).await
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
        tracing::error!(%error, "Saving an inquiry with files broke off");
        PluginError::internal()
    })?
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use rstest::rstest;
    use sea_orm::{Database, DatabaseConnection};
    use vespera::tempfile::{tempdir, NamedTempFile, TempDir};
    use yeollin_plugin::yeollin_core::{migrate_core, requested_as};

    use super::*;

    struct Site {
        events: EventBus,
        storage: RuntimeStorage,
        folder: TempDir,
    }

    const NUMBER: &str = "0b6f0b1e-7d0c-4f8e";

    impl Site {
        async fn new() -> Self {
            let db = Database::connect("sqlite::memory:").await.unwrap();
            migrate_core(&db).await.unwrap();
            vespertide::vespertide_migration!(&db).await.unwrap();
            let folder = tempdir().unwrap();
            let storage = RuntimeStorage::new(folder.path());
            Self { events: EventBus::new(db, []).unwrap(), storage, folder }
        }

        fn db(&self) -> &DatabaseConnection {
            self.events.database()
        }

        async fn send(&self, title: &str, uploads: &[&str]) -> PluginResult<String> {
            let request = request(title);
            let mailer = Mailer::default();
            if uploads.is_empty() {
                let saved = save(&self.events, mailer, None, request, None, &[]).await?;
                return Ok(saved.response.inquiry_id);
            }
            let uploads = uploads.iter().map(|text| upload(text)).collect();
            let (events, storage) = (self.events.clone(), self.storage.clone());
            let sent = save_with_files(events, mailer, storage, request, None, uploads).await?;
            Ok(sent.inquiry_id)
        }

        async fn numbers(&self) -> Vec<i32> {
            let all = entries::Entity::find().order_by_asc(entries::Column::Number);
            all.all(self.db()).await.unwrap().into_iter().map(|own| own.number).collect()
        }

        fn stored_files(&self) -> usize {
            fn count(path: &std::path::Path) -> usize {
                let Ok(all) = std::fs::read_dir(path) else { return 0 };
                all.map(|own| own.unwrap().path())
                    .map(|path| if path.is_dir() { count(&path) } else { 1 })
                    .sum()
            }
            count(self.folder.path())
        }
    }

    fn request(title: &str) -> SubmitInquiryRequest {
        let text = |own: &str| Some(own.to_string());
        SubmitInquiryRequest {
            name: text(" Sky  Lark "),
            email: text("skylark@example.com"),
            title: text(title),
            body: text("Are you open?\n  On Sunday?"),
            agreed: Some(true),
            locale: text("ko"),
        }
    }

    fn upload(text: &str) -> Upload {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(text.as_bytes()).unwrap();
        Upload {
            field_id: FILES.to_string(),
            name: "ticket.txt".to_string(),
            mime_type: "text/plain",
            size_bytes: text.len() as i64,
            file,
        }
    }

    #[tokio::test]
    async fn an_inquiry_has_what_the_person_wrote_and_agreed_to() {
        let site = Site::new().await;
        let id = site.send("Opening\r\nhours", &["one", "two"]).await.unwrap();
        let own = entries::Entity::find_by_id(&id).one(site.db()).await.unwrap().unwrap();
        assert_eq!((own.name.as_str(), own.title.as_str()), ("Sky Lark", "Opening hours"));
        assert_eq!(own.body, "Are you open?\n  On Sunday?");
        assert_eq!((own.state.as_str(), own.erase_at), ("received", None));
        assert_eq!(own.consent, "개인정보 수집·이용에 동의합니다.");
        assert!(own.consent_details.contains("보유 기간"));
        assert_eq!(files::Entity::find().count(site.db()).await.unwrap(), 2);
        assert_eq!(site.stored_files(), 2);
    }

    #[rstest]
    #[case::same("Hours", &[], 1, 0)]
    #[case::same_with_files("Hours", &["one", "two"], 1, 2)]
    #[case::other_text("Prices", &[], 2, 0)]
    #[case::other_text_with_files("Prices", &["one", "two"], 2, 4)]
    #[tokio::test]
    async fn the_same_request_counts_once_unless_it_says_something_else(
        #[case] title: &str,
        #[case] uploads: &[&str],
        #[case] count: usize,
        #[case] stored: usize,
    ) {
        let site = Site::new().await;
        let send = |title| requested_as(NUMBER.to_string(), site.send(title, uploads));
        let first = send("Hours").await.unwrap();
        let second = send(title).await.unwrap();
        // And once more, as people do.
        assert_eq!(send(title).await.unwrap(), second);
        assert_eq!(first == second, count == 1);
        assert_eq!(site.numbers().await.len(), count);
        assert_eq!(site.stored_files(), stored, "nothing is left of what came twice");
    }

    #[rstest]
    #[case::same_in_another_order(&["two", "one"], 1)]
    #[case::another_of_the_same_size(&["one", "six"], 2)]
    #[case::one_less(&["one"], 2)]
    #[case::one_twice(&["one", "one"], 2)]
    #[case::none(&[], 2)]
    #[tokio::test]
    async fn files_are_part_of_what_someone_says(#[case] again: &[&str], #[case] count: usize) {
        let site = Site::new().await;
        for uploads in [&["one", "two"], again] {
            requested_as(NUMBER.to_string(), site.send("Hours", uploads)).await.unwrap();
        }
        assert_eq!(site.numbers().await.len(), count);
    }

    #[tokio::test]
    async fn requests_without_a_number_are_all_new() {
        let site = Site::new().await;
        for _ in 0..2 {
            site.send("Hours", &[]).await.unwrap();
        }
        assert_eq!(site.numbers().await, [1, 2]);
    }

    #[tokio::test]
    async fn the_number_of_a_deleted_inquiry_is_not_used_again() {
        let site = Site::new().await;
        let send = || requested_as(NUMBER.to_string(), site.send("Hours", &[]));
        let first = send().await.unwrap();
        entries::Entity::delete_by_id(first).exec(site.db()).await.unwrap();
        send().await.unwrap();
        assert_eq!(site.numbers().await, [2]);
    }

    #[tokio::test]
    async fn there_is_an_end_to_how_many_come_in() {
        let site = Site::new().await;
        for _ in 0..MAX_PER_HOUR {
            site.send("Hours", &[]).await.unwrap();
        }
        assert!(site.send("Hours", &["one"]).await.is_err());
        assert_eq!(site.stored_files(), 0);
        let long_ago = chrono::Utc::now() - chrono::Duration::hours(2);
        let past = entries::ActiveModel { created_at: Set(long_ago.into()), ..Default::default() };
        entries::Entity::update_many().set(past).exec(site.db()).await.unwrap();
        assert!(site.send("Hours", &["one"]).await.is_ok());
    }

    #[test]
    fn everything_that_is_wrong_is_told_at_once() {
        let request = SubmitInquiryRequest {
            name: Some("n".repeat(MAX_NAME_CHARS + 1)),
            email: Some("skylark@".to_string()),
            body: Some(" \n ".to_string()),
            ..Default::default()
        };
        let error = Asked::new(request, None, &ContentLanguages::default()).err().unwrap();
        let told = format!("{error:?}");
        for (field, problem) in [
            ("name", "tooLong"),
            ("email", "format"),
            ("title", "missing"),
            ("body", "missing"),
            ("agreed", "missing"),
        ] {
            assert!(told.contains(&format!("\"{field}\": \"{problem}\"")), "{field} in {told}");
        }
    }
}
