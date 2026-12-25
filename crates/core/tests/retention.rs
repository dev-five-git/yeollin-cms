//! How long personal data stays, and what is told about it afterwards.

use chrono::{Duration, NaiveDate, Utc};
use rstest::rstest;
use sea_orm::{Database, DatabaseConnection, TransactionTrait};
use yeollin_core::{
    disposals, forget_who_erased, migrate_core, period_of, set_period, Disposal, DisposalReason,
    Period, FORGOTTEN_ACTOR,
};

async fn database() -> DatabaseConnection {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    migrate_core(&db).await.unwrap();
    db
}

fn erased(items: u32, reason: DisposalReason, actor: Option<&str>) -> Disposal {
    Disposal {
        kind: "members".to_string(),
        items,
        reason,
        actor: actor.map(str::to_string),
    }
}

#[rstest]
#[case::endless(Period::Endless, "2026-12-26", None)]
#[case::at_once(Period::AT_ONCE, "2026-12-26", Some("2026-12-26"))]
#[case::six_months(Period::Months(6), "2026-08-03", Some("2027-02-03"))]
#[case::a_shorter_month(Period::Months(1), "2027-01-31", Some("2027-02-28"))]
#[case::a_leap_day(Period::Months(12), "2028-02-29", Some("2029-02-28"))]
fn periods_follow_the_calendar(
    #[case] period: Period,
    #[case] start: &str,
    #[case] expected: Option<&str>,
) {
    let day = |text: &str| text.parse::<NaiveDate>().unwrap();
    assert_eq!(period.after(day(start)), expected.map(day));
}

#[rstest]
#[case::endless(Period::Endless)]
#[case::at_once(Period::AT_ONCE)]
#[case::three_years(Period::Months(36))]
#[tokio::test]
async fn a_period_stays_as_someone_has_chosen_it(#[case] chosen: Period) {
    let db = database().await;
    let begin = Period::Months(1);
    assert_eq!(period_of(&db, "members", begin).await.unwrap(), begin);
    set_period(&db, "members", Period::Months(6)).await.unwrap();
    set_period(&db, "members", chosen).await.unwrap();
    assert_eq!(period_of(&db, "members", begin).await.unwrap(), chosen);
    assert_eq!(
        period_of(&db, "forms", begin).await.unwrap(),
        begin,
        "only of that kind"
    );
}

#[tokio::test]
async fn the_history_has_what_was_committed() {
    let db = database().await;
    let undone = db.begin().await.unwrap();
    erased(1, DisposalReason::Expired, None)
        .record(&undone)
        .await
        .unwrap();
    undone.rollback().await.unwrap();
    erased(0, DisposalReason::Expired, None)
        .record(&db)
        .await
        .unwrap();
    assert_eq!(disposals(&db, 1, 20).await.unwrap(), (vec![], 0));

    let all = [
        erased(12, DisposalReason::Expired, None),
        erased(1, DisposalReason::Request, Some("haneul")),
        erased(
            3,
            DisposalReason::Other("only a test".to_string()),
            Some("haneul"),
        ),
    ];
    for one in all.clone() {
        one.record(&db).await.unwrap();
    }
    let (first, total) = disposals(&db, 1, 2).await.unwrap();
    let (second, _) = disposals(&db, 2, 2).await.unwrap();
    let told: Vec<_> = first
        .into_iter()
        .chain(second)
        .map(|entry| entry.what)
        .collect();
    assert_eq!(total, 3);
    assert_eq!(told, all.into_iter().rev().collect::<Vec<_>>());
}

#[tokio::test]
async fn people_who_leave_on_one_day_are_one_entry() {
    let db = database().await;
    let today = Utc::now() - Duration::hours(1);
    let tomorrow = Utc::now() + Duration::hours(1);
    let left = |actor| erased(1, DisposalReason::Left, actor);
    left(None).record_since(&db, today).await.unwrap();
    left(None).record_since(&db, today).await.unwrap();
    left(Some("haneul")).record_since(&db, today).await.unwrap();
    erased(1, DisposalReason::Expired, None)
        .record_since(&db, today)
        .await
        .unwrap();
    left(None).record_since(&db, tomorrow).await.unwrap();

    let (entries, _) = disposals(&db, 1, 20).await.unwrap();
    let mut told: Vec<_> = entries
        .into_iter()
        .map(|entry| {
            (
                entry.what.reason == DisposalReason::Left,
                entry.what.actor,
                entry.what.items,
            )
        })
        .collect();
    told.sort_unstable();
    let haneul = Some("haneul".to_string());
    assert_eq!(
        told,
        [
            (false, None, 1),
            (true, None, 1),
            (true, None, 2),
            (true, haneul, 1)
        ]
    );
}

#[tokio::test]
async fn nobody_else_becomes_the_one_who_erased_something() {
    let db = database().await;
    erased(1, DisposalReason::Request, Some("haneul"))
        .record(&db)
        .await
        .unwrap();
    erased(1, DisposalReason::Request, Some("seojun"))
        .record(&db)
        .await
        .unwrap();
    erased(1, DisposalReason::Expired, None)
        .record(&db)
        .await
        .unwrap();
    forget_who_erased(&db, &["haneul".to_string()])
        .await
        .unwrap();
    let (entries, _) = disposals(&db, 1, 20).await.unwrap();
    let actors: Vec<_> = entries
        .iter()
        .map(|entry| entry.what.actor.as_deref())
        .collect();
    assert_eq!(actors, [None, Some("seojun"), Some(FORGOTTEN_ACTOR)]);
}
