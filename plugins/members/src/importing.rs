//! People whom an administrator registers at once, from a file.
//!
//! The file knows people who are no members yet. So it stays in the memory of the server only,
//! for half an hour, and nobody but the administrator who sent it can ask for it.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

use chrono::Utc;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    QueryFilter, Set,
};
use serde::Deserialize;
use tokio::task::JoinSet;
use vespera::Schema;
use yeollin_plugin::{yeollin_core::random_id, EventBus, JobContext, PluginError, PluginResult};

use crate::{
    audit::MembersRegistered,
    digest::{Digester, Of},
    joining::default_kind,
    leaving::let_back,
    models::{accounts, barred, retired_usernames},
    rules::{self, email_key, Problem},
    settings::{MemberSettings, Usernames},
};

/// Of one file. A server with two processors needs about three minutes for as many if it has to
/// compare them with people who have left, and no time at all if nobody has.
pub(crate) const MOST_ROWS: usize = 5_000;
/// Since the last check, or since they were registered.
const KEPT: Duration = Duration::from_secs(30 * 60);
/// Between two looks at whose time is over.
pub(crate) const PAUSE: Duration = Duration::from_secs(60);
/// Values in one question to the database, which takes no more than 32,766.
const CHUNK: usize = 1_000;
const NEW_AT_ONCE: usize = 500;

/// A row of the file, as someone has written it.
#[derive(Clone, Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ImportRow {
    /// In the file, for messages about it.
    pub line: u32,
    /// Only where people choose one.
    pub username: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
}

#[derive(Clone, Debug)]
struct Person {
    line: u32,
    username: Option<String>,
    name: String,
    email: String,
    phone: Option<String>,
    /// Only computed if there is anything to compare it with.
    username_digest: Option<String>,
    email_digest: Option<String>,
}

/// What a check has found.
#[derive(Clone, Debug, Default)]
pub(crate) struct Findings {
    /// Whether the site had usernames then.
    chosen: bool,
    people: Vec<Person>,
    /// Lines with the field that is wrong. A line may be there more than once.
    pub problems: Vec<(u32, &'static str, Problem)>,
    /// Of those that are `Repeated`, by line and field.
    pub repeats: HashMap<(u32, &'static str), Repeat>,
    /// Lines of people who left while they were restricted, and could not join again yet.
    pub returning: Vec<u32>,
}

/// Where else a value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Repeat {
    /// The first other line.
    pub line: u32,
    /// How many other lines have it.
    pub count: usize,
}

impl Findings {
    pub(crate) fn people(&self) -> usize {
        self.people.len()
    }
}

#[derive(Clone, Debug)]
pub(crate) enum State {
    Checking,
    Checked(Arc<Findings>),
    Registering(Arc<Findings>),
    /// This many.
    Registered(usize),
    /// Someone has joined since then who is in the file. It needs another check.
    Outdated,
    /// The server could not check it.
    Failed,
}

#[derive(Clone, Debug)]
pub(crate) struct Import {
    owner: String,
    rows: Arc<Vec<ImportRow>>,
    /// Goes up with every check, so that one that nobody waits for anymore stops.
    round: u32,
    pub total: usize,
    pub checked: usize,
    pub state: State,
    until: Instant,
}

static IMPORTS: LazyLock<Mutex<HashMap<String, Import>>> = LazyLock::new(Mutex::default);

/// Everything goes through here, so nobody finds one whose time is over.
fn with<R>(f: impl FnOnce(&mut HashMap<String, Import>) -> R) -> R {
    let mut all = IMPORTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = Instant::now();
    all.retain(|_, own| own.until > now);
    f(&mut all)
}

/// Forget those whose time is over, also if nobody asks.
pub(crate) async fn tidy(_: JobContext) -> anyhow::Result<()> {
    with(|_| ());
    Ok(())
}

fn over() -> PluginError {
    PluginError::not_found("This file has been forgotten. Send it again.").with_code("IMPORT_OVER")
}

/// The one with this ID, for whoever sent it.
fn own<'a>(
    all: &'a mut HashMap<String, Import>,
    id: &str,
    by: &str,
) -> PluginResult<&'a mut Import> {
    all.get_mut(id).filter(|own| own.owner == by).ok_or_else(over)
}

pub(crate) fn find(id: &str, by: &str) -> PluginResult<Import> {
    with(|all| own(all, id, by).cloned())
}

/// Stop, and forget the people.
pub(crate) fn forget(id: &str, by: &str) {
    with(|all| {
        if own(all, id, by).is_ok() {
            all.remove(id);
        }
    });
}

/// Begin to check a file. Answers its ID at once.
pub(crate) fn start(db: DatabaseConnection, by: String, rows: Vec<ImportRow>) -> String {
    let id = random_id();
    let rows = Arc::new(rows);
    let import = Import {
        owner: by,
        rows: rows.clone(),
        round: 0,
        total: rows.len(),
        checked: 0,
        state: State::Checking,
        until: Instant::now() + KEPT,
    };
    with(|all| all.insert(id.clone(), import));
    tokio::spawn(examine(db, id.clone(), 0, rows));
    id
}

/// Check the same rows once more.
pub(crate) fn start_again(db: DatabaseConnection, id: &str, by: &str) -> PluginResult<()> {
    let (round, rows) = with(|all| {
        let own = own(all, id, by)?;
        if matches!(own.state, State::Registering(_) | State::Registered(_)) {
            return Err(PluginError::conflict("These people are members already")
                .with_code("REGISTERED"));
        }
        own.round += 1;
        own.checked = 0;
        own.state = State::Checking;
        own.until = Instant::now() + KEPT;
        Ok((own.round, own.rows.clone()))
    })?;
    tokio::spawn(examine(db, id.to_string(), round, rows));
    Ok(())
}

/// Change the import while it is still in this round. Tells whether it is.
fn change(id: &str, round: u32, f: impl FnOnce(&mut Import)) -> bool {
    with(|all| match all.get_mut(id).filter(|own| own.round == round) {
        Some(own) => {
            own.until = Instant::now() + KEPT;
            f(own);
            true
        }
        None => false,
    })
}

async fn examine(db: DatabaseConnection, id: String, round: u32, rows: Arc<Vec<ImportRow>>) {
    let progress = |checked: usize| change(&id, round, |own| own.checked = checked);
    let state = match check(&db, &rows, progress).await {
        Ok(Some(findings)) => State::Checked(Arc::new(findings)),
        Ok(None) => return,
        Err(error) => {
            tracing::error!(?error, "Could not check people to register");
            State::Failed
        }
    };
    change(&id, round, |own| {
        own.checked = own.total;
        own.state = state;
    });
}

/// Those that more than one row has, with their lines.
fn repeated(keys: &[(u32, String)]) -> HashMap<String, Vec<u32>> {
    let mut lines: HashMap<String, Vec<u32>> = HashMap::new();
    for (line, key) in keys {
        lines.entry(key.clone()).or_default().push(*line);
    }
    lines.retain(|_, own| own.len() > 1);
    lines
}

fn username_of(row: &ImportRow) -> Result<String, Problem> {
    rules::username(row.username.as_deref().unwrap_or_default())
}

fn email_of(row: &ImportRow) -> Result<String, Problem> {
    rules::email(row.email.as_deref().unwrap_or_default())
}

/// Which of the values another member has.
async fn taken(
    db: &impl ConnectionTrait,
    column: accounts::Column,
    keys: &[String],
) -> PluginResult<HashSet<String>> {
    let mut found = HashSet::new();
    for some in keys.chunks(CHUNK) {
        let members = accounts::Entity::find().filter(column.is_in(some)).all(db).await?;
        found.extend(members.into_iter().filter_map(|member| match column {
            accounts::Column::UsernameKey => member.username_key,
            _ => member.email_key,
        }));
    }
    Ok(found)
}

async fn retired_among(
    db: &impl ConnectionTrait,
    digests: &[String],
) -> PluginResult<HashSet<String>> {
    let mut found = HashSet::new();
    for some in digests.chunks(CHUNK) {
        let own = retired_usernames::Column::Digest.is_in(some);
        let retired = retired_usernames::Entity::find().filter(own).all(db).await?;
        found.extend(retired.into_iter().map(|own| own.digest));
    }
    Ok(found)
}

async fn barred_among(
    db: &impl ConnectionTrait,
    digests: &[String],
) -> PluginResult<HashSet<String>> {
    let mut found = HashSet::new();
    for some in digests.chunks(CHUNK) {
        let own = barred::Column::Digest.is_in(some);
        let still = barred::Column::Until.gt(Utc::now());
        let people = barred::Entity::find().filter(own).filter(still).all(db).await?;
        found.extend(people.into_iter().map(|own| own.digest));
    }
    Ok(found)
}

/// Whether there is any username that nobody can have again, and anyone who cannot come back.
async fn anyone_left(db: &impl ConnectionTrait) -> PluginResult<(bool, bool)> {
    let barred = barred::Entity::find().filter(barred::Column::Until.gt(Utc::now()));
    Ok((
        retired_usernames::Entity::find().one(db).await?.is_some(),
        barred.one(db).await?.is_some(),
    ))
}

/// Look at every row. `progress` hears how many are done, and tells whether to go on.
async fn check(
    db: &DatabaseConnection,
    rows: &[ImportRow],
    progress: impl Fn(usize) -> bool,
) -> PluginResult<Option<Findings>> {
    let chosen = MemberSettings::read(db).await?.usernames == Usernames::Chosen;
    let usernames: Vec<_> = rows
        .iter()
        .filter(|_| chosen)
        .filter_map(|row| Some((row.line, username_of(row).ok()?)))
        .collect();
    let emails: Vec<_> =
        rows.iter().filter_map(|row| Some((row.line, email_key(&email_of(row).ok()?)))).collect();
    let twice = (repeated(&usernames), repeated(&emails));
    let keys = |all: Vec<(u32, String)>| all.into_iter().map(|(_, key)| key).collect::<Vec<_>>();
    let others = (
        taken(db, accounts::Column::UsernameKey, &keys(usernames)).await?,
        taken(db, accounts::Column::EmailKey, &keys(emails)).await?,
    );
    let free = |key: &String, twice: &HashMap<String, Vec<u32>>, others: &HashSet<String>| {
        if others.contains(key) {
            Err(Problem::Taken)
        } else if twice.contains_key(key) {
            Err(Problem::Repeated)
        } else {
            Ok(())
        }
    };

    let mut findings = Findings { chosen, ..Findings::default() };
    for (field, twice) in [("username", &twice.0), ("email", &twice.1)] {
        for lines in twice.values() {
            for own in lines {
                let line = lines.iter().find(|line| *line != own).unwrap_or(own);
                let repeat = Repeat { line: *line, count: lines.len() - 1 };
                findings.repeats.insert((*own, field), repeat);
            }
        }
    }
    for row in rows {
        let mut note = |field, problem| findings.problems.push((row.line, field, problem));
        let username = chosen.then(|| {
            username_of(row).and_then(|own| free(&own, &twice.0, &others.0).map(|()| own))
        });
        let username = username.transpose().map_err(|problem| note("username", problem));
        let name = rules::name(row.name.as_deref().unwrap_or_default());
        let name = name.map_err(|problem| note("name", problem));
        let email = email_of(row)
            .and_then(|own| free(&email_key(&own), &twice.1, &others.1).map(|()| own))
            .map_err(|problem| note("email", problem));
        let phone = rules::phone(row.phone.as_deref().unwrap_or_default());
        let phone = phone.map_err(|problem| note("phone", problem));
        if let (Ok(username), Ok(name), Ok(email), Ok(phone)) = (username, name, email, phone) {
            findings.people.push(Person {
                line: row.line,
                username,
                name,
                email,
                phone,
                username_digest: None,
                email_digest: None,
            });
        }
    }

    // Each of these values takes a moment, on purpose. Most sites need none of them.
    let (retired, barred) = anyone_left(db).await?;
    if (retired && chosen) || barred {
        let done = rows.len() - findings.people.len();
        let digester = Digester::of_site(db).await?;
        let go_on = |digested: usize| progress(done + digested);
        if !digest(&digester, &mut findings.people, [retired, barred], go_on).await? {
            return Ok(None);
        }
        let digests = |of: fn(&Person) -> &Option<String>| -> Vec<String> {
            findings.people.iter().filter_map(|person| of(person).clone()).collect()
        };
        let retired = retired_among(db, &digests(|person| &person.username_digest)).await?;
        let barred = barred_among(db, &digests(|person| &person.email_digest)).await?;
        let is_in = |all: &HashSet<String>, digest: &Option<String>| {
            digest.as_ref().is_some_and(|digest| all.contains(digest))
        };
        let (gone, people): (Vec<_>, Vec<_>) = findings
            .people
            .into_iter()
            .partition(|person| is_in(&retired, &person.username_digest));
        findings.problems.extend(gone.iter().map(|own| (own.line, "username", Problem::Taken)));
        findings.problems.sort_by_key(|(line, ..)| *line);
        findings.returning = people
            .iter()
            .filter(|person| is_in(&barred, &person.email_digest))
            .map(|person| person.line)
            .collect();
        findings.people = people;
    }
    Ok(Some(findings))
}

/// Compute the values of usernames and emails, some at the same time. The rest of the server
/// keeps half of the processors.
async fn digest(
    digester: &Digester,
    people: &mut [Person],
    [usernames, emails]: [bool; 2],
    go_on: impl Fn(usize) -> bool,
) -> PluginResult<bool> {
    let width = std::thread::available_parallelism().map_or(1, |all| (all.get() / 2).clamp(1, 8));
    let mut done = 0;
    for some in people.chunks_mut(width) {
        let mut work = JoinSet::new();
        for (index, person) in some.iter().enumerate() {
            let digester = digester.clone();
            let username = person.username.clone().filter(|_| usernames);
            let email = emails.then(|| email_key(&person.email));
            work.spawn(async move {
                let username = match username {
                    Some(own) => Some(digester.digest(Of::Username, &own).await?),
                    None => None,
                };
                let email = match email {
                    Some(own) => Some(digester.digest(Of::Email, &own).await?),
                    None => None,
                };
                PluginResult::Ok((index, username, email))
            });
        }
        while let Some(own) = work.join_next().await {
            let (index, username, email) = own.map_err(|_| PluginError::internal())??;
            some[index].username_digest = username;
            some[index].email_digest = email;
        }
        done += some.len();
        if !go_on(done) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Make everyone whose row was right a member, or nobody. Asking again for the same file does
/// it only once. It goes on if whoever asked does not wait for the answer.
pub(crate) async fn register(events: EventBus, id: &str, by: &str) -> PluginResult<()> {
    let begun = with(|all| {
        let own = own(all, id, by)?;
        let findings = match &own.state {
            State::Checked(findings) => findings.clone(),
            State::Registering(_) | State::Registered(_) | State::Outdated => return Ok(None),
            State::Checking | State::Failed => {
                return Err(PluginError::conflict("This file is not checked yet")
                    .with_code("NOT_CHECKED"));
            }
        };
        if findings.people.is_empty() {
            return Err(PluginError::conflict("There is nobody to register").with_code("NOBODY"));
        }
        own.state = State::Registering(findings.clone());
        own.until = Instant::now() + KEPT;
        Ok(Some((own.round, findings)))
    })?;
    let Some((round, findings)) = begun else { return Ok(()) };
    let (id, by) = (id.to_string(), by.to_string());
    let work = tokio::spawn(async move {
        let result = register_all(&events, &findings, &by).await;
        change(&id, round, |own| {
            own.state = match &result {
                Ok(true) => {
                    own.rows = Arc::default();
                    State::Registered(findings.people.len())
                }
                Ok(false) => State::Outdated,
                Err(_) => State::Checked(findings),
            };
        });
        result
    });
    work.await.map_err(|_| PluginError::internal())??;
    Ok(())
}

/// They choose their password on that page, so nobody could sign in without it. Their number
/// also decides what people sign in with, which someone has to have thought about first.
pub(crate) fn needs_page(settings: &MemberSettings) -> PluginResult<()> {
    if settings.reset_url.is_empty() {
        return Err(PluginError::conflict("The settings need the page for a new password first")
            .with_code("RESET_URL_MISSING"));
    }
    Ok(())
}

async fn register_all(events: &EventBus, findings: &Findings, by: &str) -> PluginResult<bool> {
    let mut transaction = events.begin().await?;
    needs_page(&MemberSettings::read(transaction.connection()).await?)?;
    if !is_still_right(transaction.connection(), findings).await? {
        return Ok(false);
    }
    insert(transaction.connection(), findings, by).await?;
    transaction
        .emit(&MembersRegistered {
            actor: by.to_string(),
            count: findings.people.len(),
            returning: findings.returning.len(),
        })
        .await?;
    transaction.commit().await?;
    Ok(true)
}

/// Whether nothing has happened since the check that would change what it said.
async fn is_still_right(db: &DatabaseTransaction, findings: &Findings) -> PluginResult<bool> {
    let people = &findings.people;
    let usernames: Vec<_> = people.iter().filter_map(|own| own.username.clone()).collect();
    let emails: Vec<_> = people.iter().map(|own| email_key(&own.email)).collect();
    let chosen = MemberSettings::read(db).await?.usernames == Usernames::Chosen;
    if chosen != findings.chosen
        || !taken(db, accounts::Column::UsernameKey, &usernames).await?.is_empty()
        || !taken(db, accounts::Column::EmailKey, &emails).await?.is_empty()
    {
        return Ok(false);
    }
    let (retired, barred) = anyone_left(db).await?;
    let digests: Vec<_> = people.iter().filter_map(|own| own.username_digest.clone()).collect();
    if (retired && digests.len() < usernames.len())
        || !retired_among(db, &digests).await?.is_empty()
    {
        return Ok(false);
    }
    let digests: Vec<_> = people.iter().filter_map(|own| own.email_digest.clone()).collect();
    if barred && digests.len() < people.len() {
        return Ok(false);
    }
    // The administrator has seen the others, and lets them come back.
    let barred = barred_among(db, &digests).await?;
    Ok(people.iter().all(|own| {
        let is_barred = own.email_digest.as_ref().is_some_and(|digest| barred.contains(digest));
        !is_barred || findings.returning.contains(&own.line)
    }))
}

async fn insert(db: &DatabaseTransaction, findings: &Findings, by: &str) -> PluginResult<()> {
    let kind = default_kind(db).await?;
    let now = Utc::now().fixed_offset();
    for some in findings.people.chunks(NEW_AT_ONCE) {
        let members = some.iter().map(|own| accounts::ActiveModel {
            id: Set(random_id()),
            username: Set(own.username.clone()),
            username_key: Set(own.username.clone()),
            name: Set(Some(own.name.clone())),
            email: Set(Some(own.email.clone())),
            email_key: Set(Some(email_key(&own.email))),
            phone: Set(own.phone.clone()),
            kind_id: Set(kind.id.clone()),
            joined_at: Set(now),
            registered_by: Set(Some(by.to_string())),
            ..Default::default()
        });
        accounts::Entity::insert_many(members).exec_without_returning(db).await?;
    }
    for own in &findings.people {
        if let Some(digest) = own.email_digest.as_ref().filter(|_| findings.returning.contains(&own.line)) {
            let_back(db, digest).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::{Database, PaginatorTrait, TransactionTrait};
    use yeollin_plugin::yeollin_core::migrate_core;

    use super::*;
    use crate::models::kinds;

    async fn site() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        let general = kinds::ActiveModel {
            id: Set("general".to_string()),
            slug: Set("general".to_string()),
            name: Set("일반".to_string()),
            place: Set(0),
            is_default: Set(true),
        };
        kinds::Entity::insert(general).exec_without_returning(&db).await.unwrap();
        db
    }

    fn row(line: u32, username: &str, name: &str, email: &str) -> ImportRow {
        let some = |text: &str| Some(text.to_string());
        ImportRow { line, username: some(username), name: some(name), email: some(email), phone: None }
    }

    async fn checked(db: &DatabaseConnection, rows: &[ImportRow]) -> Findings {
        check(db, rows, |_| true).await.unwrap().unwrap()
    }

    async fn registered(db: &DatabaseConnection, findings: &Findings) -> bool {
        let transaction = db.begin().await.unwrap();
        let right = is_still_right(&transaction, findings).await.unwrap();
        if right {
            insert(&transaction, findings, "admin").await.unwrap();
        }
        transaction.commit().await.unwrap();
        right
    }

    #[rstest]
    #[case::right(row(2, "Rain-1", "이비", "rain@example.com"), &[])]
    #[case::empty(row(2, "", "", ""), &[("username", Problem::Missing), ("name", Problem::Missing), ("email", Problem::Missing)])]
    #[case::short(row(2, "abc", "이비", "rain@example.com"), &[("username", Problem::TooShort)])]
    #[case::someone_has_it(row(2, "SKY1004", "이비", "Sky@Example.com"), &[("username", Problem::Taken), ("email", Problem::Taken)])]
    #[tokio::test]
    async fn a_row_is_right_or_tells_why_not(
        #[case] own: ImportRow,
        #[case] expected: &[(&'static str, Problem)],
    ) {
        let db = site().await;
        let sky = checked(&db, &[row(1, "sky1004", "김하늘", "sky@example.com")]).await;
        assert!(registered(&db, &sky).await);
        let found = checked(&db, &[own]).await;
        let problems: Vec<_> = found.problems.iter().map(|(_, field, own)| (*field, *own)).collect();
        assert_eq!(problems, expected);
        assert_eq!(found.people(), usize::from(expected.is_empty()));
    }

    #[tokio::test]
    async fn nobody_guesses_which_of_two_rows_is_right() {
        let db = site().await;
        let found = checked(&db, &[
            row(2, "Rain", "이비", "rain@example.com"),
            row(3, "rain", "이비", "other@example.com"),
            row(4, "snow", "박눈", "snow@example.com"),
            row(5, "RAIN", "이비", "third@example.com"),
        ])
        .await;
        let repeated = |line| (line, "username", Problem::Repeated);
        assert_eq!(found.problems, [repeated(2), repeated(3), repeated(5)]);
        assert_eq!(found.people(), 1);
        for (own, line) in [(2, 3), (3, 2), (5, 2)] {
            assert_eq!(found.repeats[&(own, "username")], Repeat { line, count: 2 });
        }
    }

    #[tokio::test]
    async fn a_check_does_not_hold_once_someone_has_joined() {
        let db = site().await;
        let rows = [row(2, "rain", "이비", "rain@example.com"), row(3, "snow", "박눈", "snow@example.com")];
        let before = checked(&db, &rows).await;
        assert!(registered(&db, &checked(&db, &rows[..1]).await).await);
        assert!(!registered(&db, &before).await);
        assert_eq!(accounts::Entity::find().count(&db).await.unwrap(), 1, "all or nobody");
        assert!(registered(&db, &checked(&db, &rows[1..]).await).await);
        let snow = accounts::Entity::find()
            .filter(accounts::Column::UsernameKey.eq("snow"))
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(snow.registered_by.as_deref(), Some("admin"));
        assert_eq!((snow.password_hash, snow.age_checked_at), (None, None));
    }

    #[tokio::test]
    async fn people_who_left_come_back_only_if_someone_knows() {
        let db = site().await;
        let rows = [
            row(2, "rain", "이비", "Rain@example.com"),
            row(3, "gone", "박눈", "snow@example.com"),
            row(4, "wind", "최바람", "wind@example.com"),
        ];
        let before = checked(&db, &rows).await;
        assert_eq!((before.people(), before.returning.len()), (3, 0));

        let digester = Digester::of_site(&db).await.unwrap();
        let until = Utc::now().fixed_offset() + chrono::Duration::days(1);
        for (of, text) in [(Of::Email, "rain@example.com"), (Of::Login, "kakao:rain")] {
            barred::Entity::insert(barred::ActiveModel {
                digest: Set(digester.digest(of, text).await.unwrap()),
                person: Set("rain".to_string()),
                until: Set(until),
            })
            .exec_without_returning(&db)
            .await
            .unwrap();
        }
        retired_usernames::Entity::insert(retired_usernames::ActiveModel {
            digest: Set(digester.digest(Of::Username, "gone").await.unwrap()),
            retired_at: Set(until),
        })
        .exec_without_returning(&db)
        .await
        .unwrap();

        assert!(!registered(&db, &before).await, "that check did not know of them");
        let after = checked(&db, &rows).await;
        assert_eq!(after.problems, [(3, "username", Problem::Taken)]);
        assert_eq!(after.returning, [2]);
        assert!(registered(&db, &after).await);
        let left = barred::Entity::find().count(&db).await.unwrap();
        assert_eq!(left, 0, "the other ways to sign in are free again as well");
    }

    #[tokio::test]
    async fn a_check_stops_when_nobody_waits_for_it() {
        let db = site().await;
        retired_usernames::Entity::insert(retired_usernames::ActiveModel {
            digest: Set("someone".to_string()),
            retired_at: Set(Utc::now().into()),
        })
        .exec_without_returning(&db)
        .await
        .unwrap();
        let rows = [row(2, "rain", "이비", "rain@example.com")];
        assert!(check(&db, &rows, |_| false).await.unwrap().is_none());
    }
}
