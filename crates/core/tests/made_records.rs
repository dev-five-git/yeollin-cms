//! Requests that come again.

use rstest::rstest;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection};
use yeollin_core::{forget_old_requests, migrate_core, requested_as, EventBus, EventError};

const NUMBER: &str = "0b6f0b1e-7d0c-4f8e-9d5a-2f1c8a7b6e5d";

async fn events() -> EventBus {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    migrate_core(&db).await.unwrap();
    EventBus::new(db, []).unwrap()
}

/// Makes a record, as a handler does. Answers with the one that is there if it has before.
async fn make(events: &EventBus, kind: &str, actor: &str, id: &str) -> Result<(), String> {
    let transaction = events.begin().await.unwrap();
    match transaction.expect_new(kind, actor).await {
        Ok(()) => {}
        Err(EventError::AlreadyMade(id)) => return Err(id),
        Err(error) => panic!("{error}"),
    }
    transaction.made(kind, actor, id).await.unwrap();
    transaction.commit().await.unwrap();
    Ok(())
}

async fn count(db: &DatabaseConnection) -> i64 {
    let count = "select count(*) as count from made_records";
    let row = db.query_one_raw(sea_orm::Statement::from_string(db.get_database_backend(), count));
    row.await.unwrap().unwrap().try_get("", "count").unwrap()
}

#[rstest]
#[case::the_same_request(NUMBER, "forms", "kim", Err("first"))]
#[case::another_request("11111111-7d0c-4f8e-9d5a-2f1c8a7b6e5d", "forms", "kim", Ok(()))]
#[case::something_else_that_it_makes(NUMBER, "webhooks", "kim", Ok(()))]
#[case::someone_else_with_the_number(NUMBER, "forms", "lee", Ok(()))]
#[tokio::test]
async fn a_request_makes_something_once(
    #[case] number: &str,
    #[case] kind: &str,
    #[case] actor: &str,
    #[case] expected: Result<(), &str>,
) {
    let events = events().await;
    let first = requested_as(NUMBER.to_string(), make(&events, "forms", "kim", "first"));
    first.await.unwrap();
    let again = requested_as(number.to_string(), make(&events, kind, actor, "second")).await;
    assert_eq!(again, expected.map_err(str::to_string));
}

#[tokio::test]
async fn one_without_a_number_makes_something_every_time() {
    let events = events().await;
    for id in ["first", "second"] {
        make(&events, "forms", "kim", id).await.unwrap();
    }
    assert_eq!(count(events.database()).await, 0);
}

#[tokio::test]
async fn what_was_rolled_back_can_be_made_again() {
    let events = events().await;
    requested_as(NUMBER.to_string(), async {
        let transaction = events.begin().await.unwrap();
        transaction.made("forms", "kim", "undone").await.unwrap();
        transaction.rollback().await.unwrap();
        make(&events, "forms", "kim", "first").await.unwrap();
    })
    .await;
}

#[tokio::test]
async fn the_last_one_counts() {
    let events = events().await;
    requested_as(NUMBER.to_string(), async {
        for id in ["first", "second"] {
            let transaction = events.begin().await.unwrap();
            transaction.made("forms", "kim", id).await.unwrap();
            transaction.commit().await.unwrap();
        }
        assert_eq!(make(&events, "forms", "kim", "third").await, Err("second".to_string()));
    })
    .await;
    assert_eq!(count(events.database()).await, 1);
}

#[rstest]
#[case::within_the_week(6, 1)]
#[case::after_it(8, 0)]
#[tokio::test]
async fn requests_are_forgotten_after_a_week(#[case] days: i64, #[case] left: i64) {
    let events = events().await;
    requested_as(NUMBER.to_string(), make(&events, "forms", "kim", "first")).await.unwrap();
    let then = (chrono::Utc::now() - chrono::Duration::days(days)).to_rfc3339();
    let db = events.database();
    db.execute_unprepared(&format!("update made_records set created_at = '{then}'")).await.unwrap();
    forget_old_requests(db).await.unwrap();
    assert_eq!(count(db).await, left);
}
