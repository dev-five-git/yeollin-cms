//! How long responses stay, and the night on which they go.
//!
//! A form can have a period of its own, as it tells visitors in its consent. The others
//! have the period of the site. A response gets its night when it comes in, and keeps it.

use std::{
    collections::{BTreeSet, HashMap},
    time::Duration,
};

use chrono::{DateTime, Days, Months, NaiveDate, Utc};
use sea_orm::{
    sea_query::{Condition, Query},
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect, Set,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{period_of, DisposalReason, Erasure, EventTransaction, Period},
    DisposalKind, DisposalWords, Disposing, EventBus, JobContext, Outlook, PluginError,
    PluginResult, RuntimeStorage, Upcoming, UpcomingLines, WidgetText, WithoutPeriod,
};

use crate::{
    models::{definition, file, submission},
    submit::delete_files,
    PLUGIN_NAME,
};

/// How the periods and the history of erasures call responses.
const DISPOSALS: &str = PLUGIN_NAME;
/// So that an upgrade erases nothing that was there before.
const BEGIN: Period = Period::Endless;
/// How many responses go in one transaction at night, as visitors wait for it to end.
const BATCH: u64 = 200;
pub(crate) const PAUSE: Duration = Duration::from_secs(10 * 60);

/// How long the responses of a form stay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FormPeriod {
    /// Whether the form has the period of the site, whatever that is. `months` does not
    /// count then.
    pub of_site: bool,
    /// 1, 3, 6, 12, 36, or 60 from the day on which a response comes in. Nothing means that
    /// responses stay until someone erases them.
    pub months: Option<i32>,
}

impl FormPeriod {
    pub(crate) const OF_SITE: Self = Self {
        of_site: true,
        months: None,
    };

    pub(crate) fn stored(keeps_months: Option<i32>) -> Self {
        keeps_months.map_or(Self::OF_SITE, |months| Self {
            of_site: false,
            months: (months > 0).then_some(months),
        })
    }

    pub(crate) fn to_store(self) -> Option<i32> {
        (!self.of_site).then(|| self.months.unwrap_or(0))
    }

    pub(crate) fn checked(self) -> PluginResult<Self> {
        if self.of_site {
            return Ok(Self::OF_SITE);
        }
        match self.own() {
            Some(Period::Months(months)) if !Period::CHOICES.contains(&months) => {
                Err(PluginError::bad_request("Choose another period").with_code("UNKNOWN_PERIOD"))
            }
            _ => Ok(self),
        }
    }

    fn own(self) -> Option<Period> {
        (!self.of_site).then(|| Period::from(self.months))
    }

    /// The period that counts, with the one of the site.
    pub(crate) fn within(self, site: Period) -> Period {
        self.own().unwrap_or(site)
    }
}

pub(crate) async fn period_of_site(db: &impl ConnectionTrait) -> PluginResult<Period> {
    Ok(period_of(db, DISPOSALS, BEGIN).await?)
}

/// When a response of that day goes. What is over already waits for the next night, so that
/// someone who has chosen the wrong period does not lose it within minutes.
pub(crate) fn night_of(clock: &Clock, day: NaiveDate, period: Period) -> Option<DateTime<Utc>> {
    let night = clock.night_of(period.after(day)?);
    Some(night.max(clock.next_night()))
}

/// The first moment whose responses do not go the next night.
fn end_of_overdue(clock: &Clock, period: Period) -> Option<DateTime<Utc>> {
    let Period::Months(months) = period else {
        return None;
    };
    let night = clock.day_of(clock.next_night());
    // The first day of a period does not count, so only the day before this one is over for sure.
    let mut day = night.checked_sub_months(Months::new(months))?.pred_opt()?;
    // Some more may be, as the last days of a long month end together.
    loop {
        let next = day.checked_add_days(Days::new(1))?;
        if period.after(next)? > night {
            return Some(clock.start_of(next));
        }
        day = next;
    }
}

pub(crate) fn of_form(id: &str) -> Condition {
    Condition::all().add(submission::Column::FormId.eq(id))
}

/// Of every form that has the period of the site.
fn of_site() -> Condition {
    let forms = Query::select()
        .column(definition::Column::Id)
        .from(definition::Entity)
        .and_where(definition::Column::KeepsMonths.is_null())
        .to_owned();
    Condition::all().add(submission::Column::FormId.in_subquery(forms))
}

/// What a period would change for these responses.
pub(crate) async fn foresee(
    db: &DatabaseConnection,
    which: Condition,
    period: Period,
) -> PluginResult<Outlook> {
    let all = submission::Entity::find().filter(which);
    let has_night = submission::Column::EraseAt.is_not_null();
    let planned = all.clone().filter(has_night).count(db).await?;
    let overdue = match end_of_overdue(&Clock::read(db).await?, period) {
        Some(end) => {
            let has_none = submission::Column::EraseAt.is_null();
            let is_over = submission::Column::CreatedAt.lt(end);
            all.filter(has_none).filter(is_over).count(db).await?
        }
        None => 0,
    };
    Ok(Outlook { planned, overdue })
}

/// Give a night to every one of these responses that has none.
pub(crate) async fn schedule(
    db: &impl ConnectionTrait,
    which: Condition,
    period: Period,
) -> PluginResult<()> {
    let clock = Clock::read(db).await?;
    let Some(end) = end_of_overdue(&clock, period) else {
        return Ok(());
    };
    let without = || which.clone().add(submission::Column::EraseAt.is_null());
    let plan = |days: Condition, night: DateTime<Utc>| {
        let night = submission::ActiveModel {
            erase_at: Set(Some(night.into())),
            ..Default::default()
        };
        submission::Entity::update_many()
            .set(night)
            .filter(without())
            .filter(days)
            .exec(db)
    };
    let is_over = Condition::all().add(submission::Column::CreatedAt.lt(end));
    plan(is_over, clock.next_night()).await?;
    let times: Vec<DateTime<Utc>> = submission::Entity::find()
        .select_only()
        .column(submission::Column::CreatedAt)
        .filter(without())
        .into_tuple()
        .all(db)
        .await?;
    let days: BTreeSet<_> = times.into_iter().map(|time| clock.day_of(time)).collect();
    for day in days {
        let Some(night) = night_of(&clock, day, period) else {
            continue;
        };
        let of_day = Condition::all()
            .add(submission::Column::CreatedAt.gte(clock.start_of(day)))
            .add(submission::Column::CreatedAt.lt(clock.start_of(day + Days::new(1))));
        plan(of_day, night).await?;
    }
    Ok(())
}

/// Erase up to a batch of these responses with their files. Answers how many are gone.
pub(crate) async fn erase(
    db: &impl ConnectionTrait,
    storage: &RuntimeStorage,
    which: Condition,
) -> PluginResult<u32> {
    let ids: Vec<String> = submission::Entity::find()
        .select_only()
        .column(submission::Column::Id)
        .filter(which)
        .limit(BATCH)
        .into_tuple()
        .all(db)
        .await?;
    if ids.is_empty() {
        return Ok(0);
    }
    let files = Condition::all().add(file::Column::SubmissionId.is_in(&ids));
    delete_files(db, storage, files).await?;
    submission::Entity::delete_many()
        .filter(submission::Column::Id.is_in(&ids))
        .exec(db)
        .await?;
    for id in &ids {
        remember(db, Gone::Response, id).await?;
    }
    Ok(u32::try_from(ids.len()).unwrap_or(u32::MAX))
}

/// What has to go again after someone restores a backup.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Gone {
    /// With all of its responses.
    Form,
    Response,
}

pub(crate) async fn remember(db: &impl ConnectionTrait, what: Gone, id: &str) -> PluginResult<()> {
    let what = match what {
        Gone::Form => "form",
        Gone::Response => "response",
    };
    let note = serde_json::json!({ "what": what });
    Ok(Erasure::new(PLUGIN_NAME, id, note).remember(db).await?)
}

/// A backup brings back forms and responses that have been deleted since it was made.
pub(crate) async fn erase_again(
    context: JobContext,
    erased: Vec<Erasure>,
) -> anyhow::Result<()> {
    let Some(storage) = context.storage else { return Ok(()) };
    let of = |what: &str| {
        let own = erased.iter().filter(|erasure| erasure.note["what"] == what);
        own.map(|erasure| erasure.record_id.clone()).collect::<Vec<_>>()
    };
    let (forms, responses) = (of("form"), of("response"));
    for some in forms.chunks(BATCH as usize) {
        let whose = submission::Column::FormId.is_in(some);
        erase_all(&context.events, &storage, whose.into()).await?;
        definition::Entity::delete_many()
            .filter(definition::Column::Id.is_in(some))
            .exec(&context.db)
            .await?;
    }
    for some in responses.chunks(BATCH as usize) {
        erase_all(&context.events, &storage, submission::Column::Id.is_in(some).into()).await?;
    }
    Ok(())
}

async fn erase_all(
    events: &EventBus,
    storage: &RuntimeStorage,
    which: Condition,
) -> anyhow::Result<()> {
    loop {
        let transaction = events.begin().await?;
        let gone = erase(transaction.connection(), storage, which.clone())
            .await
            .map_err(|error| anyhow::anyhow!("{error:?}"))?;
        transaction.commit().await?;
        if gone == 0 {
            return Ok(());
        }
    }
}

pub(crate) async fn run(context: JobContext) -> anyhow::Result<()> {
    // Nobody can send files to an application without it.
    let Some(storage) = context.storage else {
        return Ok(());
    };
    erase_due(&context.events, &storage)
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))
}

/// A server that was off at night does it once it is on again.
async fn erase_due(events: &EventBus, storage: &RuntimeStorage) -> PluginResult<()> {
    let clock = Clock::read(events.database()).await?;
    let is_due = || Condition::all().add(submission::Column::EraseAt.lte(clock.now));
    let all = submission::Entity::find().filter(is_due());
    while all.clone().count(events.database()).await? > 0 {
        let transaction = events.begin().await?;
        let db = transaction.connection();
        let items = erase(db, storage, is_due()).await?;
        // One entry for the night.
        kind()
            .disposed(items, DisposalReason::Expired, None)
            .record_since(db, clock.now)
            .await?;
        transaction.commit().await?;
    }
    Ok(())
}

pub(crate) fn kind() -> DisposalKind {
    DisposalKind::new(
        DISPOSALS,
        DisposalWords {
            title: WidgetText::new("Form responses", "폼 응답"),
            from: WidgetText::new("From the day they come in", "제출한 날부터"),
            after: WidgetText::new("after the response", "제출 후"),
            without: WithoutPeriod::Endless(WidgetText::new(
                "Only responses that come in after you save stay until someone deletes them.",
                "저장한 뒤 들어오는 응답만 자동으로 파기하지 않습니다.",
            )),
        },
        BEGIN,
        (
            |db, most| Box::pin(list(db, most)),
            |db, period| Box::pin(foresee(db, of_site(), period)),
        ),
        (
            |transaction, period| {
                Box::pin(async move { schedule(transaction.connection(), of_site(), period).await })
            },
            |transaction, what| Box::pin(dispose(transaction, what)),
        ),
    )
    .with_exceptions(
        |db, site| Box::pin(count_others(db, site)),
        WidgetText::new(
            "Each form can have another one",
            "폼마다 다르게 정할 수 있습니다",
        ),
        WidgetText::new(
            "forms with their own period: {count}",
            "다르게 정한 폼 {count}개",
        ),
    )
}

/// How many forms have another period than the site.
async fn count_others(db: &DatabaseConnection, site: Period) -> PluginResult<u64> {
    let own: Vec<Option<i32>> = definition::Entity::find()
        .select_only()
        .column(definition::Column::KeepsMonths)
        .filter(definition::Column::KeepsMonths.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let others = own
        .into_iter()
        .filter(|months| FormPeriod::stored(*months).within(site) != site);
    Ok(others.count() as u64)
}

/// Responses of a form that go in the same night are one line.
async fn list(db: &DatabaseConnection, most: u64) -> PluginResult<UpcomingLines> {
    let clock = Clock::read(db).await?;
    let lines = submission::Entity::find()
        .select_only()
        .column(submission::Column::FormId)
        .column(submission::Column::EraseAt)
        .column_as(submission::Column::Id.count(), "items")
        .column_as(submission::Column::Number.max(), "latest")
        .filter(submission::Column::EraseAt.is_not_null())
        .group_by(submission::Column::FormId)
        .group_by(submission::Column::EraseAt);
    let count = lines.clone().count(db).await?;
    let all = submission::Entity::find().filter(submission::Column::EraseAt.is_not_null());
    let items = all.count(db).await?;
    let next: Vec<(String, DateTime<Utc>, i64, i32)> = lines
        .order_by_asc(submission::Column::EraseAt)
        .order_by_asc(submission::Column::FormId)
        .limit(most)
        .into_tuple()
        .all(db)
        .await?;
    let ids: BTreeSet<&str> = next.iter().map(|(form, ..)| form.as_str()).collect();
    let names: HashMap<String, String> = definition::Entity::find()
        .select_only()
        .column(definition::Column::Id)
        .column(definition::Column::Name)
        .filter(definition::Column::Id.is_in(ids))
        .into_tuple()
        .all(db)
        .await?
        .into_iter()
        .collect();
    let line = |(form, night, items, latest): (String, DateTime<Utc>, i64, i32)| {
        let name = names.get(&form).map_or("", String::as_str);
        let on = clock.day_of(night);
        let counted = if items == 1 { "response" } else { "responses" };
        Upcoming {
            warning: WidgetText::new(
                format!(
                    "This deletes {items} {counted} to {name} with the files before the day \
                     ({on}). The history does not keep what was answered."
                ),
                format!(
                    "{name}의 응답 {items}건과 첨부 파일을 예정일({on})보다 먼저 파기합니다. \
                     파기 내역에는 응답 내용을 남기지 않습니다."
                ),
            ),
            name: WidgetText::new(
                format!("{name}: {items} {counted}"),
                format!("{name} 응답 {items}건"),
            ),
            id: format!("{form}@{}", night.timestamp()),
            on,
            items: u32::try_from(items).unwrap_or(u32::MAX),
            until: Some(latest.into()),
        }
    };
    Ok(UpcomingLines {
        next: next.into_iter().map(line).collect(),
        lines: count,
        items,
    })
}

async fn dispose(transaction: &mut EventTransaction, what: Disposing) -> PluginResult<u32> {
    let Some(until) = what.until else {
        let missing = "Send `until` as the line has it";
        return Err(PluginError::bad_request(missing).with_code("UNTIL_MISSING"));
    };
    let night = |time: &str| DateTime::from_timestamp(time.parse().ok()?, 0);
    let line = what
        .id
        .split_once('@')
        .and_then(|(form, time)| Some((form, night(time)?)));
    let Some((form, night)) = line else {
        return Ok(0);
    };
    let storage = what.storage.ok_or_else(PluginError::internal)?;
    let seen = of_form(form)
        .add(submission::Column::EraseAt.eq(night))
        .add(submission::Column::Number.lte(until));
    let mut gone = 0;
    loop {
        match erase(transaction.connection(), &storage, seen.clone()).await? {
            0 => return Ok(gone),
            more => gone += more,
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::{extract::Path, Extension, Json};
    use rstest::rstest;
    use sea_orm::Database;
    use serde_json::json;
    use tempfile::TempDir;
    use yeollin_plugin::{
        yeollin_core::{disposals, migrate_core, set_period},
        CurrentUser, Mailer,
    };

    use super::*;
    use crate::routes::{delete_form, foresee_form, random_id, update_form, FormOutlookQuery};

    struct Site {
        db: DatabaseConnection,
        events: EventBus,
        storage: RuntimeStorage,
        clock: Clock,
        _folder: TempDir,
    }

    fn user(role: &str) -> Extension<CurrentUser> {
        let sub = "haneul".to_string();
        Extension(CurrentUser {
            sub,
            role: Some(role.to_string()),
            data: None,
        })
    }

    impl Site {
        async fn new() -> Self {
            let db = Database::connect("sqlite::memory:").await.unwrap();
            migrate_core(&db).await.unwrap();
            vespertide::vespertide_migration!(&db).await.unwrap();
            let folder = TempDir::new().unwrap();
            let storage = RuntimeStorage::new(folder.path());
            storage.initialize().await.unwrap();
            let events = EventBus::new(db.clone(), []).unwrap();
            let clock = Clock::read(&db).await.unwrap();
            Self {
                db,
                events,
                storage,
                clock,
                _folder: folder,
            }
        }

        /// A form with a response from each of so many days ago, in that order.
        async fn form(&self, name: &str, keeps_months: Option<i32>, ages: &[u64]) -> String {
            let id = random_id();
            let now = self.clock.now.into();
            let form = definition::ActiveModel {
                id: Set(id.clone()),
                name: Set(name.to_string()),
                description: Set(String::new()),
                fields: Set(json!([{ "id": "name", "label": "이름", "kind": "text" }])),
                success_message: Set("접수했습니다.".to_string()),
                success_messages: Set(json!({})),
                enabled: Set(true),
                max_submissions_per_hour: Set(100),
                notify: Set(json!([])),
                keeps_months: Set(keeps_months),
                last_number: Set(i32::try_from(ages.len()).unwrap()),
                edits: Set(json!({})),
                created_by: Set("haneul".to_string()),
                created_at: Set(now),
                updated_at: Set(now),
            };
            definition::Entity::insert(form)
                .exec_without_returning(&self.db)
                .await
                .unwrap();
            for (number, age) in (1..).zip(ages) {
                self.respond(&id, number, *age, None).await;
            }
            id
        }

        async fn respond(&self, form: &str, number: i32, age: u64, night: Option<DateTime<Utc>>) {
            let response = submission::ActiveModel {
                id: Set(format!("{}-{number}", &form[..8])),
                form_id: Set(form.to_string()),
                number: Set(number),
                form_name: Set(String::new()),
                form_fields: Set(json!([])),
                values: Set(json!({})),
                created_at: Set((self.clock.now - Days::new(age)).into()),
                erase_at: Set(night.map(Into::into)),
            };
            submission::Entity::insert(response)
                .exec_without_returning(&self.db)
                .await
                .unwrap();
        }

        /// Days until the night of each response, by its number.
        async fn nights(&self, form: &str) -> Vec<Option<i64>> {
            let all = submission::Entity::find()
                .filter(of_form(form))
                .order_by_asc(submission::Column::Number);
            let next = self.clock.next_night();
            let days = |night: DateTime<Utc>| (night - next).num_days();
            let all = all.all(&self.db).await.unwrap().into_iter();
            all.map(|own| own.erase_at.map(|night| days(night.to_utc())))
                .collect()
        }

        async fn change(&self, role: &str, form: &str, period: FormPeriod) -> PluginResult<()> {
            let request = serde_json::from_value(json!({ "period": period })).unwrap();
            let (events, id) = (Extension(self.events.clone()), Path(form.to_string()));
            update_form(events, user(role), id, Json(request))
                .await
                .map(|_| ())
        }

        async fn dispose(&self, line: &Upcoming) -> u32 {
            let mut transaction = self.events.begin().await.unwrap();
            let what = Disposing {
                id: line.id.clone(),
                until: line.until,
                mailer: Mailer::default(),
                storage: Some(self.storage.clone()),
            };
            let gone = dispose(&mut transaction, what).await.unwrap();
            transaction.commit().await.unwrap();
            gone
        }
    }

    const fn own(months: Option<i32>) -> FormPeriod {
        FormPeriod {
            of_site: false,
            months,
        }
    }

    #[rstest]
    #[case::of_the_site(None, FormPeriod::OF_SITE)]
    #[case::without_end(Some(0), own(None))]
    #[case::for_a_while(Some(3), own(Some(3)))]
    fn periods_are_stored_as_they_are(#[case] stored: Option<i32>, #[case] period: FormPeriod) {
        assert_eq!(FormPeriod::stored(stored), period);
        assert_eq!(period.to_store(), stored);
    }

    /// Which days end together differs from month to month, so today alone tells little.
    #[tokio::test]
    async fn what_is_over_goes_the_next_night_and_nothing_earlier() {
        let mut clock = Site::new().await.clock;
        for _ in 0..1_500 {
            clock.now += chrono::Duration::days(1);
            let night = clock.day_of(clock.next_night());
            for months in Period::CHOICES.map(Period::Months) {
                let end = clock.day_of(end_of_overdue(&clock, months).unwrap());
                let last = end.pred_opt().unwrap();
                assert!(
                    months.after(last).unwrap() <= night,
                    "{last} is over on {night}"
                );
                assert!(
                    months.after(end).unwrap() > night,
                    "{end} is not over on {night}"
                );
                assert_eq!(night_of(&clock, last, months), Some(clock.next_night()));
            }
        }
    }

    #[tokio::test]
    async fn a_period_of_the_site_is_for_forms_without_their_own() {
        let site = Site::new().await;
        let follows = site.form("문의", None, &[400, 100, 0]).await;
        let endless = site.form("설문", Some(0), &[400]).await;
        let planned = site.clock.next_night() + Days::new(9);
        site.respond(&follows, 4, 500, Some(planned)).await;

        let period = Period::Months(3);
        let outlook = foresee(&site.db, of_site(), period).await.unwrap();
        assert_eq!(
            outlook,
            Outlook {
                planned: 1,
                overdue: 2
            }
        );
        let nothing = foresee(&site.db, of_site(), Period::Endless).await.unwrap();
        assert_eq!(
            nothing,
            Outlook {
                planned: 1,
                overdue: 0
            }
        );

        schedule(&site.db, of_site(), period).await.unwrap();
        let nights = site.nights(&follows).await;
        assert_eq!(
            (nights[0], nights[1], nights[3]),
            (Some(0), Some(0), Some(9))
        );
        assert!(
            nights[2].is_some_and(|days| (89..=93).contains(&days)),
            "{nights:?}"
        );
        assert_eq!(site.nights(&endless).await, [None]);

        // Whatever comes later, the nights stay.
        schedule(&site.db, of_site(), Period::Months(60))
            .await
            .unwrap();
        assert_eq!(site.nights(&follows).await, nights);
        assert_eq!(count_others(&site.db, period).await.unwrap(), 1);
        assert_eq!(count_others(&site.db, Period::Endless).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn a_form_can_have_a_period_of_its_own() {
        let site = Site::new().await;
        let form = site.form("행사 신청", None, &[400, 0]).await;
        let other = site.form("문의", None, &[400]).await;
        let query = FormOutlookQuery {
            of_site: false,
            months: Some(1),
        };
        let (db, id) = (Extension(site.db.clone()), Path(form.clone()));
        let answer = foresee_form(db, user("user"), id, axum::extract::Query(query)).await;
        let answer = answer.unwrap().0;
        assert_eq!((answer.planned, answer.overdue), (0, 1));
        assert_eq!(answer.site_months, None);

        site.change("admin", &form, own(Some(1))).await.unwrap();
        let nights = site.nights(&form).await;
        assert_eq!(nights[0], Some(0));
        assert!(
            nights[1].is_some_and(|days| (28..=32).contains(&days)),
            "{nights:?}"
        );
        assert_eq!(site.nights(&other).await, [None]);
        site.change("admin", &form, own(None)).await.unwrap();
        assert_eq!(site.nights(&form).await, nights);
    }

    #[tokio::test]
    async fn a_form_back_with_the_site_gets_the_nights_of_the_site() {
        let site = Site::new().await;
        set_period(&site.db, DISPOSALS, Period::Months(12))
            .await
            .unwrap();
        let form = site.form("문의", Some(0), &[400, 0]).await;
        site.change("admin", &form, FormPeriod::OF_SITE)
            .await
            .unwrap();
        let nights = site.nights(&form).await;
        assert_eq!(nights[0], Some(0));
        assert!(
            nights[1].is_some_and(|days| (365..=367).contains(&days)),
            "{nights:?}"
        );
    }

    #[rstest]
    #[case::before_the_first_response("user", &[], None)]
    #[case::after_it("user", &[0], Some("HAS_RESPONSES"))]
    #[case::administrators("admin", &[0], None)]
    #[tokio::test]
    async fn only_administrators_shorten_the_life_of_responses(
        #[case] role: &str,
        #[case] ages: &[u64],
        #[case] refused: Option<&str>,
    ) {
        let site = Site::new().await;
        let form = site.form("문의", None, ages).await;
        let result = site.change(role, &form, own(Some(1))).await;
        assert_eq!(result.as_ref().err().map(PluginError::code), refused);
        if refused.is_some() {
            let same = site.change(role, &form, FormPeriod::OF_SITE).await;
            assert!(same.is_ok(), "the same again is no change");
        }
    }

    #[tokio::test]
    async fn responses_of_a_night_are_one_line() {
        let site = Site::new().await;
        let (soon, later) = (
            site.clock.next_night(),
            site.clock.next_night() + Days::new(5),
        );
        let one = site.form("행사 신청", Some(3), &[]).await;
        let other = site.form("문의", None, &[1]).await;
        for (number, night) in [(1, soon), (2, soon), (3, later), (4, soon)] {
            site.respond(&one, number, 1, Some(night)).await;
        }
        site.respond(&other, 2, 1, Some(later)).await;

        let UpcomingLines {
            next: lines,
            lines: total,
            items,
        } = list(&site.db, 20).await.unwrap();
        assert_eq!((lines.len(), total, items), (3, 3, 5));
        let first = &lines[0];
        assert_eq!((first.items, first.until), (3, Some(4)));
        assert_eq!(
            first.name,
            WidgetText::new("행사 신청: 3 responses", "행사 신청 응답 3건")
        );
        assert_eq!(first.on, site.clock.day_of(soon));
        let some = list(&site.db, 1).await.unwrap();
        assert_eq!(
            (some.next.as_slice(), some.lines, some.items),
            (&lines[..1], 3, 5)
        );
    }

    #[tokio::test]
    async fn only_what_was_in_the_line_goes() {
        let site = Site::new().await;
        let night = site.clock.next_night() + Days::new(5);
        let form = site.form("행사 신청", Some(3), &[]).await;
        for number in 1..=3 {
            site.respond(&form, number, 1, Some(night)).await;
        }
        let source = site._folder.path().join("source");
        std::fs::write(&source, "hello").unwrap();
        let key = random_id();
        site.storage
            .store_file(PLUGIN_NAME, &key, &source)
            .await
            .unwrap();
        let file = file::ActiveModel {
            id: Set(key.clone()),
            form_id: Set(form.clone()),
            submission_id: Set(format!("{}-2", &form[..8])),
            field_id: Set("file".to_string()),
            name: Set("a.txt".to_string()),
            mime_type: Set("text/plain".to_string()),
            size_bytes: Set(5),
            created_at: Set(site.clock.now.into()),
        };
        file::Entity::insert(file)
            .exec_without_returning(&site.db)
            .await
            .unwrap();
        let lines = list(&site.db, 20).await.unwrap().next;
        // They come in while the administrator thinks about it.
        site.respond(&form, 4, 0, Some(night)).await;
        site.respond(&form, 5, 0, Some(night + Days::new(1))).await;

        assert_eq!(site.dispose(&lines[0]).await, 3);
        assert_eq!(site.nights(&form).await, [Some(5), Some(6)]);
        assert!(site.storage.open_file(PLUGIN_NAME, &key).await.is_err());
        assert_eq!(file::Entity::find().count(&site.db).await.unwrap(), 0);
        assert_eq!(site.dispose(&lines[0]).await, 0, "someone was faster");
        let broken = Upcoming {
            id: "nothing".to_string(),
            ..lines[0].clone()
        };
        assert_eq!(site.dispose(&broken).await, 0);
    }

    #[tokio::test]
    async fn a_night_is_one_entry_however_many_go() {
        let site = Site::new().await;
        let form = site.form("문의", None, &[]).await;
        let past = site.clock.now - Days::new(2);
        let many = i32::try_from(BATCH).unwrap() * 2 + 1;
        for number in 1..=many {
            site.respond(&form, number, 9, Some(past)).await;
        }
        site.respond(&form, many + 1, 0, None).await;
        for _ in 0..2 {
            erase_due(&site.events, &site.storage).await.unwrap();
        }
        assert_eq!(site.nights(&form).await, [None]);
        let (entries, total) = disposals(&site.db, 1, 20).await.unwrap();
        assert_eq!(
            (total, entries[0].what.items),
            (1, u32::try_from(many).unwrap())
        );
        assert_eq!(entries[0].what.reason, DisposalReason::Expired);
    }

    #[tokio::test]
    async fn a_deleted_form_stays_gone_after_a_restore() {
        let site = Site::new().await;
        let form = site.form("문의", None, &[1, 1]).await;
        let (events, storage) = (
            Extension(site.events.clone()),
            Extension(site.storage.clone()),
        );
        let _ = delete_form(events, storage, user("user"), Path(form.clone()))
            .await
            .unwrap();
        yeollin_plugin::yeollin_core::write_down_erasures(&site.db, &site.storage)
            .await
            .unwrap();
        let list = yeollin_plugin::yeollin_core::read_erasures(&site.storage)
            .await
            .unwrap();
        let [gone] = &list[..] else {
            panic!("one entry for the form: {list:?}")
        };
        assert_eq!(
            (gone.record_id.as_str(), &gone.note),
            (form.as_str(), &json!({ "what": "form" }))
        );
    }
}
