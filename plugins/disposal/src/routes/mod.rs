//! When personal data goes, mounted at `/api/disposal`. Administrators only.

use axum::{extract::Query, Extension, Json};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        disposals, period_of, set_period, DisposalReason, Disposed, Period, FORGOTTEN_ACCOUNT,
    },
    Authorize, CurrentUser, DisposalKind, DisposalKinds, Disposing, EventBus, IntakeWords, Mailer,
    PluginError, PluginResult, RuntimeStorage, Upcoming, WidgetText, WithoutPeriod,
};

use crate::audit::{DataDisposed, PeriodChanged};

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;
/// So that nobody asks for more lines than there is memory.
const MAX_PAGE: u64 = 1_000;
const MAX_DETAIL_CHARS: usize = 200;

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DisposalPageQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

impl DisposalPageQuery {
    fn checked(&self) -> (u64, u64) {
        let size = self
            .page_size
            .unwrap_or(DEFAULT_PAGE_SIZE)
            .clamp(1, MAX_PAGE_SIZE);
        (self.page.unwrap_or(1).clamp(1, MAX_PAGE), size)
    }
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPeriod {
    /// Such as `members`.
    pub kind: String,
    pub title: WidgetText,
    /// From when on it counts, such as "From the day they leave".
    pub from: WidgetText,
    /// The same right beside a period, such as "after leaving" and "탈퇴 후".
    pub after: WidgetText,
    /// What to call it if the data goes at once. The others can stay until someone erases them.
    pub at_once: Option<WidgetText>,
    /// What to say to someone who turns the period off. Nothing for what goes at once.
    pub endless: Option<WidgetText>,
    /// How long it stays. 0 means that it goes at once, and nothing that it stays until
    /// someone erases it.
    pub months: Option<i32>,
    /// Nothing if all of it has the same period.
    pub exceptions: Option<PeriodExceptions>,
    /// What to say if each item keeps the period of the day on which it came in.
    pub intake: Option<IntakeWords>,
}

/// Data with another period of its own, such as responses of some forms.
#[derive(Debug, Serialize, Schema)]
pub struct PeriodExceptions {
    pub count: u64,
    /// Says that this is possible.
    pub note: WidgetText,
    /// Says how many there are, with {count} for the number.
    pub counted: WidgetText,
}

#[derive(Debug, Serialize, Schema)]
pub struct RetentionPeriodsResponse {
    /// Of every installed plugin with such data. What goes soonest unless someone has chosen
    /// another period comes first.
    pub periods: Vec<RetentionPeriod>,
}

/// How long each kind of personal data stays.
#[vespera::route(get, path = "/periods", tags = ["disposal"])]
pub async fn list_retention_periods(
    Extension(db): Extension<DatabaseConnection>,
    Extension(kinds): Extension<DisposalKinds>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<RetentionPeriodsResponse>, PluginError> {
    current.require_role("admin")?;
    Ok(Json(periods(&db, &kinds).await?))
}

/// As the screen has them, whatever the order of the plugins: what goes soonest unless
/// someone has chosen another period comes first.
fn in_order(kinds: &DisposalKinds) -> Vec<&DisposalKind> {
    let mut kinds: Vec<_> = kinds.iter().collect();
    kinds.sort_by_key(|kind| match kind.begin() {
        Period::Months(months) => months,
        Period::Endless => u32::MAX,
    });
    kinds
}

async fn periods(
    db: &DatabaseConnection,
    kinds: &DisposalKinds,
) -> PluginResult<RetentionPeriodsResponse> {
    let mut periods = vec![];
    for kind in in_order(kinds) {
        let period = period_of(db, kind.name(), kind.begin()).await?;
        let exceptions = match kind.exceptions() {
            Some(own) => Some(PeriodExceptions {
                count: (own.count())(db, period).await?,
                note: own.note().clone(),
                counted: own.counted().clone(),
            }),
            None => None,
        };
        let words = kind.words().clone();
        let (at_once, endless) = match words.without {
            WithoutPeriod::AtOnce(name) => (Some(name), None),
            WithoutPeriod::Endless(note) => (None, Some(note)),
        };
        periods.push(RetentionPeriod {
            kind: kind.name().to_string(),
            title: words.title,
            from: words.from,
            after: words.after,
            at_once,
            endless,
            months: period.into(),
            exceptions,
            intake: kind.intake().cloned(),
        });
    }
    Ok(RetentionPeriodsResponse { periods })
}

#[derive(Debug, Deserialize, Schema)]
pub struct ChosenPeriod {
    pub kind: String,
    /// 0, 1, 3, 6, 12, 36, or 60. Leave it out if the data stays until someone erases it.
    pub months: Option<i32>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct SaveRetentionPeriodsRequest {
    /// Only those that change.
    pub periods: Vec<ChosenPeriod>,
}

/// Choose how long personal data stays. What has its day already keeps it. What has none
/// gets one, and may go the next night.
#[vespera::route(patch, path = "/periods", tags = ["disposal"])]
pub async fn save_retention_periods(
    Extension(events): Extension<EventBus>,
    Extension(kinds): Extension<DisposalKinds>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SaveRetentionPeriodsRequest>,
) -> Result<Json<RetentionPeriodsResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    for chosen in &request.periods {
        let kind = find(&kinds, &chosen.kind)?;
        let period = checked(kind, chosen.months)?;
        let before = period_of(transaction.connection(), kind.name(), kind.begin()).await?;
        set_period(transaction.connection(), kind.name(), period).await?;
        if period != Period::Endless {
            (kind.schedule())(&mut transaction, period).await?;
        }
        if before != period {
            transaction
                .emit(&PeriodChanged {
                    actor: current.sub.clone(),
                    kind: chosen.kind.clone(),
                    title: kind.words().title.clone(),
                    before: before.into(),
                    after: period.into(),
                })
                .await?;
        }
    }
    transaction.commit().await?;
    Ok(Json(periods(events.database(), &kinds).await?))
}

fn find<'a>(kinds: &'a DisposalKinds, name: &str) -> PluginResult<&'a DisposalKind> {
    kinds
        .get(name)
        .ok_or_else(|| PluginError::bad_request("There is no such data").with_code("UNKNOWN_KIND"))
}

fn checked(kind: &DisposalKind, months: Option<i32>) -> PluginResult<Period> {
    let period = Period::from(months);
    let fits = match period {
        Period::Endless => !kind.goes_at_once(),
        Period::AT_ONCE => kind.goes_at_once() && months == Some(0),
        Period::Months(months) => Period::CHOICES.contains(&months),
    };
    let refused = || PluginError::bad_request("Choose another period").with_code("UNKNOWN_PERIOD");
    fits.then_some(period).ok_or_else(refused)
}

#[derive(Debug, Deserialize, Schema)]
pub struct OutlookQuery {
    pub kind: String,
    /// As in `PATCH /periods`.
    pub months: Option<i32>,
}

/// What a period would change, to tell before someone saves it.
#[derive(Debug, Serialize, Schema)]
pub struct OutlookResponse {
    /// How many have their day already. It stays.
    pub planned: u64,
    /// How many would go the next night, as their time would be over by now.
    pub overdue: u64,
}

#[vespera::route(get, path = "/outlook", tags = ["disposal"])]
pub async fn foresee_disposal(
    Extension(db): Extension<DatabaseConnection>,
    Extension(kinds): Extension<DisposalKinds>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<OutlookQuery>,
) -> Result<Json<OutlookResponse>, PluginError> {
    current.require_role("admin")?;
    let kind = find(&kinds, &query.kind)?;
    let outlook = (kind.foresee())(&db, checked(kind, query.months)?).await?;
    Ok(Json(OutlookResponse {
        planned: outlook.planned,
        overdue: outlook.overdue,
    }))
}

/// Personal data that goes on the same day.
#[derive(Debug, Serialize, Schema)]
pub struct UpcomingDisposal {
    pub id: String,
    pub kind: String,
    pub name: WidgetText,
    /// The day on which it goes, at three at night.
    pub on: String,
    pub items: u32,
    /// What to tell someone who is about to erase it before that day.
    pub warning: WidgetText,
    /// Send it back to erase only what the line stands for now.
    pub until: Option<i64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingDisposalsResponse {
    /// Soonest first.
    pub items: Vec<UpcomingDisposal>,
    /// How many lines there are.
    pub total: u64,
    /// How many items all of the lines stand for.
    pub item_count: u64,
    pub page: u64,
    pub page_size: u64,
}

/// What goes when.
#[vespera::route(get, path = "/upcoming", tags = ["disposal"])]
pub async fn list_upcoming_disposals(
    Extension(db): Extension<DatabaseConnection>,
    Extension(kinds): Extension<DisposalKinds>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<DisposalPageQuery>,
) -> Result<Json<UpcomingDisposalsResponse>, PluginError> {
    current.require_role("admin")?;
    let (page, page_size) = query.checked();
    let mut all: Vec<(&str, Upcoming)> = vec![];
    let (mut total, mut item_count) = (0, 0);
    for kind in in_order(&kinds) {
        // Any of them may have every line up to this page.
        let own = (kind.list())(&db, page * page_size).await?;
        all.extend(own.next.into_iter().map(|line| (kind.name(), line)));
        total += own.lines;
        item_count += own.items;
    }
    all.sort_by_key(|(_, line)| line.on);
    let skipped = usize::try_from((page - 1) * page_size).unwrap_or(usize::MAX);
    let shown = usize::try_from(page_size).unwrap_or(usize::MAX);
    let items = all
        .into_iter()
        .skip(skipped)
        .take(shown)
        .map(|(kind, line)| UpcomingDisposal {
            id: line.id,
            kind: kind.to_string(),
            name: line.name,
            on: line.on.to_string(),
            items: line.items,
            warning: line.warning,
            until: line.until,
        });
    Ok(Json(UpcomingDisposalsResponse {
        items: items.collect(),
        total,
        item_count,
        page,
        page_size,
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum EraseReason {
    /// The person asked for it.
    Request,
    /// There is no reason to keep it anymore.
    Unneeded,
    /// Needs `detail`.
    Other,
}

#[derive(Debug, Deserialize, Schema)]
pub struct EraseNowRequest {
    pub kind: String,
    /// ID of a line of `GET /upcoming`.
    pub id: String,
    /// As the line has it.
    pub until: Option<i64>,
    pub reason: EraseReason,
    /// In your own words, for `other`. Leave out names and contacts, as it stays.
    pub detail: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct EraseNowResponse {
    pub items: u32,
}

/// Erase personal data before its day. Nobody can take it back.
#[vespera::route(post, path = "/erase", tags = ["disposal"])]
pub async fn erase_now(
    Extension(events): Extension<EventBus>,
    Extension(kinds): Extension<DisposalKinds>,
    Extension(mailer): Extension<Mailer>,
    storage: Option<Extension<RuntimeStorage>>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<EraseNowRequest>,
) -> Result<Json<EraseNowResponse>, PluginError> {
    current.require_role("admin")?;
    let kind = find(&kinds, &request.kind)?;
    let (name, detail, reason) = why(request.reason, request.detail)?;
    let mut transaction = events.begin().await?;
    let what = Disposing {
        id: request.id,
        until: request.until,
        mailer,
        storage: storage.map(|Extension(storage)| storage),
    };
    let items = (kind.dispose())(&mut transaction, what).await?;
    if items == 0 {
        // The night or someone else was faster.
        return Err(PluginError::not_found("It is gone already").with_code("GONE_ALREADY"));
    }
    let actor = current.sub.clone();
    kind.disposed(items, reason, Some(actor.clone()))
        .record(transaction.connection())
        .await?;
    let title = kind.words().title.clone();
    let kind = request.kind;
    transaction
        .emit(&DataDisposed {
            actor,
            kind,
            title,
            items,
            reason: name,
            detail,
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(EraseNowResponse { items }))
}

fn why(
    reason: EraseReason,
    detail: Option<String>,
) -> PluginResult<(&'static str, Option<String>, DisposalReason)> {
    let detail = detail.unwrap_or_default().trim().to_string();
    Ok(match reason {
        EraseReason::Request => ("request", None, DisposalReason::Request),
        EraseReason::Unneeded => ("unneeded", None, DisposalReason::Unneeded),
        EraseReason::Other if detail.is_empty() => {
            return Err(PluginError::invalid_fields([("detail", "missing")]))
        }
        EraseReason::Other if detail.chars().count() > MAX_DETAIL_CHARS => {
            return Err(PluginError::invalid_fields([("detail", "tooLong")]))
        }
        EraseReason::Other => ("other", Some(detail.clone()), DisposalReason::Other(detail)),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum PastReason {
    /// Its period was over.
    Expired,
    /// Someone left a site that keeps nothing.
    Left,
    Request,
    Unneeded,
    /// See `detail`.
    Other,
}

#[derive(Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PastDisposal {
    pub at: String,
    pub kind: String,
    /// What it was called then. The plugin with the data may be gone by now.
    pub title: Option<WidgetText>,
    pub items: u32,
    pub reason: PastReason,
    pub detail: Option<String>,
    /// Whether it happened without an administrator.
    pub by_itself: bool,
    /// Username of the administrator. Nothing if the account is long gone.
    pub actor: Option<String>,
}

impl From<Disposed> for PastDisposal {
    fn from(Disposed { at, what }: Disposed) -> Self {
        let (reason, detail) = match what.reason {
            DisposalReason::Expired => (PastReason::Expired, None),
            DisposalReason::Left => (PastReason::Left, None),
            DisposalReason::Request => (PastReason::Request, None),
            DisposalReason::Unneeded => (PastReason::Unneeded, None),
            DisposalReason::Other(detail) => (PastReason::Other, Some(detail)),
        };
        Self {
            at: at.to_rfc3339(),
            kind: what.kind,
            title: what
                .title
                .and_then(|title| serde_json::from_value(title).ok()),
            items: what.items,
            reason,
            detail,
            by_itself: what.actor.is_none(),
            actor: what.actor.filter(|actor| actor != FORGOTTEN_ACCOUNT),
        }
    }
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PastDisposalsResponse {
    /// Latest first.
    pub items: Vec<PastDisposal>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

/// What was erased. It never tells whose data it was.
#[vespera::route(get, path = "/history", tags = ["disposal"])]
pub async fn list_past_disposals(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<DisposalPageQuery>,
) -> Result<Json<PastDisposalsResponse>, PluginError> {
    current.require_role("admin")?;
    let (page, page_size) = query.checked();
    let (past, total) = disposals(&db, page, page_size).await?;
    let items = past.into_iter().map(PastDisposal::from).collect();
    Ok(Json(PastDisposalsResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::Database;
    use yeollin_plugin::{yeollin_core::migrate_core, DisposalWords, Outlook, UpcomingLines};

    use super::*;

    /// As an application may list its plugins, which is not the order on the screen.
    const KINDS: [(&str, Period); 2] = [("forms", Period::Endless), ("members", Period::AT_ONCE)];

    /// Kinds with two lines each, of which `gone` is not there anymore.
    fn kinds() -> DisposalKinds {
        let kind = |(name, begin)| {
            let title = WidgetText::new(name, name);
            let words = DisposalWords {
                from: title.clone(),
                after: title.clone(),
                without: if begin == Period::AT_ONCE {
                    WithoutPeriod::AtOnce(title.clone())
                } else {
                    WithoutPeriod::Endless(title.clone())
                },
                title,
            };
            DisposalKind::new(
                name,
                words,
                begin,
                (
                    |_, most| {
                        Box::pin(async move {
                            let line = |day: u32| Upcoming {
                                id: format!("line-{day}"),
                                name: WidgetText::new("Someone", "누군가"),
                                on: chrono::NaiveDate::from_ymd_opt(2027, 1, day).unwrap(),
                                items: day,
                                warning: WidgetText::new("Gone", "파기합니다"),
                                until: None,
                            };
                            let most = usize::try_from(most).unwrap();
                            Ok(UpcomingLines {
                                next: [1, 9].map(line).into_iter().take(most).collect(),
                                lines: 2,
                                items: 10,
                            })
                        })
                    },
                    |_, _| {
                        Box::pin(async {
                            Ok(Outlook {
                                planned: 3,
                                overdue: 128,
                            })
                        })
                    },
                ),
                (
                    |_, _| Box::pin(async { Ok(()) }),
                    |_, what| Box::pin(async move { Ok(if what.id == "gone" { 0 } else { 2 }) }),
                ),
            )
        };
        DisposalKinds::new(KINDS.map(kind).to_vec())
    }

    struct Site {
        db: DatabaseConnection,
        events: EventBus,
    }

    impl Site {
        async fn new() -> Self {
            let db = Database::connect("sqlite::memory:").await.unwrap();
            migrate_core(&db).await.unwrap();
            Self {
                events: EventBus::new(db.clone(), []).unwrap(),
                db,
            }
        }

        async fn choose(
            &self,
            role: &str,
            kind: &str,
            months: Option<i32>,
        ) -> PluginResult<Vec<Option<i32>>> {
            let periods = vec![ChosenPeriod {
                kind: kind.to_string(),
                months,
            }];
            let saved = save_retention_periods(
                Extension(self.events.clone()),
                Extension(kinds()),
                Extension(user(role)),
                Json(SaveRetentionPeriodsRequest { periods }),
            );
            Ok(saved
                .await?
                .0
                .periods
                .into_iter()
                .map(|own| own.months)
                .collect())
        }

        async fn erase(
            &self,
            role: &str,
            id: &str,
            reason: EraseReason,
            detail: &str,
        ) -> PluginResult<u32> {
            let request = EraseNowRequest {
                kind: "forms".to_string(),
                id: id.to_string(),
                until: None,
                reason,
                detail: Some(detail.to_string()),
            };
            let erased = erase_now(
                Extension(self.events.clone()),
                Extension(kinds()),
                Extension(Mailer::default()),
                None,
                Extension(user(role)),
                Json(request),
            );
            Ok(erased.await?.0.items)
        }

        async fn past(&self) -> Vec<PastDisposal> {
            let query = Query(DisposalPageQuery::default());
            let past =
                list_past_disposals(Extension(self.db.clone()), Extension(user("admin")), query);
            past.await.unwrap().0.items
        }
    }

    fn user(role: &str) -> CurrentUser {
        serde_json::from_value(serde_json::json!({
            "sub": "haneul", "role": role, "exp": 0, "iat": 0
        }))
        .unwrap()
    }

    #[rstest]
    #[case::members_for_a_while("members", Some(6), Some(vec![Some(6), None]))]
    #[case::members_at_once("members", Some(0), Some(vec![Some(0), None]))]
    #[case::members_forever("members", None, None)]
    #[case::forms_for_a_while("forms", Some(12), Some(vec![Some(0), Some(12)]))]
    #[case::forms_until_someone_erases_them("forms", None, Some(vec![Some(0), None]))]
    #[case::forms_at_once("forms", Some(0), None)]
    #[case::not_one_to_choose("forms", Some(7), None)]
    #[case::less_than_nothing("members", Some(-3), None)]
    #[case::of_a_plugin_that_is_not_there("inquiries", Some(6), None)]
    #[tokio::test]
    async fn periods_that_administrators_choose(
        #[case] kind: &str,
        #[case] months: Option<i32>,
        #[case] expected: Option<Vec<Option<i32>>>,
    ) {
        let site = Site::new().await;
        assert_eq!(site.choose("admin", kind, months).await.ok(), expected);
    }

    #[rstest]
    #[case::the_first_page(1, 3, &[("members", 1), ("forms", 1), ("members", 9)])]
    #[case::the_second_page(2, 3, &[("forms", 9)])]
    #[case::behind_the_last_one(3, 3, &[])]
    #[tokio::test]
    async fn lines_of_every_kind_come_by_their_day(
        #[case] page: u64,
        #[case] page_size: u64,
        #[case] expected: &[(&str, u32)],
    ) {
        let query = DisposalPageQuery {
            page: Some(page),
            page_size: Some(page_size),
        };
        let answer = list_upcoming_disposals(
            Extension(Site::new().await.db),
            Extension(kinds()),
            Extension(user("admin")),
            Query(query),
        );
        let answer = answer.await.unwrap().0;
        let lines: Vec<_> = answer
            .items
            .iter()
            .map(|own| (own.kind.as_str(), own.items))
            .collect();
        assert_eq!(
            (lines.as_slice(), answer.total, answer.item_count),
            (expected, 4, 20)
        );
    }

    #[rstest]
    #[case::asked_for("line-1", EraseReason::Request, "", Some((PastReason::Request, None)))]
    #[case::not_needed("line-1", EraseReason::Unneeded, "left out", Some((PastReason::Unneeded, None)))]
    #[case::in_own_words("line-1", EraseReason::Other, " a test ", Some((PastReason::Other, Some("a test"))))]
    #[case::without_words("line-1", EraseReason::Other, "  ", None)]
    #[case::too_many_words("line-1", EraseReason::Other, &"가".repeat(201), None)]
    #[case::gone_already("gone", EraseReason::Request, "", None)]
    #[tokio::test]
    async fn the_history_has_what_administrators_erase(
        #[case] id: &str,
        #[case] reason: EraseReason,
        #[case] detail: &str,
        #[case] expected: Option<(PastReason, Option<&str>)>,
    ) {
        let site = Site::new().await;
        assert_eq!(
            site.erase("admin", id, reason, detail).await.is_ok(),
            expected.is_some()
        );
        let past = site.past().await;
        let told: Vec<_> = past
            .iter()
            .map(|own| (own.reason, own.detail.as_deref()))
            .collect();
        assert_eq!(told, expected.into_iter().collect::<Vec<_>>());
        let title = past.first().and_then(|own| own.title.as_ref());
        assert_eq!(
            title.map(|title| title.ko.as_str()),
            expected.map(|_| "forms")
        );
        assert!(past.iter().all(|own| {
            (own.items, own.by_itself, own.actor.as_deref()) == (2, false, Some("haneul"))
        }));
    }

    #[tokio::test]
    async fn standard_administrators_cannot_do_any_of_it() {
        let site = Site::new().await;
        assert!(site.choose("user", "members", Some(6)).await.is_err());
        assert!(site
            .erase("user", "line-1", EraseReason::Request, "")
            .await
            .is_err());
        let (db, own) = (Extension(site.db.clone()), Extension(user("user")));
        let query = || Query(DisposalPageQuery::default());
        let answer = list_retention_periods(db.clone(), Extension(kinds()), own.clone());
        assert!(answer.await.is_err());
        let answer = list_upcoming_disposals(db.clone(), Extension(kinds()), own.clone(), query());
        assert!(answer.await.is_err());
        assert!(list_past_disposals(db, own, query()).await.is_err());
        assert!(site.past().await.is_empty());
    }
}
