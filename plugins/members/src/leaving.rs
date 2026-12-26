//! Members who leave, and what stays of them.
//!
//! Everything that ends a membership comes through here: the person, an administrator, the
//! day on which the rest is erased, and a restored backup from before. No table has a key
//! that deletes rows of others, so [`erase`] has to know every table with members.

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Utc};
use sea_orm::{
    sea_query::{Expr, OnConflict},
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, Set,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use yeollin_plugin::{
    yeollin_core::{period_of, random_id, Disposal, DisposalReason, Erasure, EventTransaction, Period},
    Event, Mailer, PluginError, PluginResult,
};

use crate::{
    digest::{Digester, Of},
    models::{
        accounts, barred, consents, logins, notes, resets, restrictions, retired_usernames,
        sessions,
    },
    rules::email_key,
    PLUGIN_NAME,
};

/// How the periods and the history of erasures call people who have left.
pub(crate) const DISPOSALS: &str = PLUGIN_NAME;
/// Sites keep nothing unless they say so in their privacy policy, and choose it here.
pub(crate) const BEGIN: Period = Period::AT_ONCE;

/// The longest that someone cannot join again, also after a restriction without an end.
const LONGEST_BAR: Duration = Duration::days(365);

/// How someone leaves. The list of erasures has it as it is, so it tells nothing about
/// the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Leaving {
    pub left_at: DateTime<FixedOffset>,
    /// When to erase what is known about the person. At once without one.
    pub erase_at: Option<DateTime<FixedOffset>>,
    /// Until when the same person cannot join again.
    pub barred_until: Option<DateTime<FixedOffset>>,
    /// Whether an administrator did it, but not who.
    #[serde(default)]
    pub by_admin: bool,
}

impl Leaving {
    /// With the period that the site has now. One that changes later changes nothing.
    pub(crate) async fn now(
        db: &impl ConnectionTrait,
        member: &accounts::Model,
    ) -> PluginResult<Self> {
        let now = Utc::now().fixed_offset();
        let restriction = restriction_of(db, &member.id, now).await?;
        let erase_at = match period_of(db, DISPOSALS, BEGIN).await? {
            Period::AT_ONCE => None,
            period => {
                let clock = Clock::read(db).await?;
                let day = period.after(clock.today()).unwrap_or(NaiveDate::MAX);
                Some(clock.night_of(day).into())
            }
        };
        Ok(Self {
            left_at: now,
            erase_at,
            barred_until: restriction.map(|own| {
                let longest = now + LONGEST_BAR;
                own.ends_at.map_or(longest, |end| end.min(longest))
            }),
            by_admin: false,
        })
    }
}

/// The last day before that moment, which is the first of the day after. People say until
/// when something lasts, and not when the next day begins.
pub(crate) fn last_day(clock: &Clock, end: DateTime<FixedOffset>) -> NaiveDate {
    clock.day_of(end.to_utc() - Duration::seconds(1))
}

/// Why someone cannot sign in now, if there is a reason. The one that ends last counts.
pub(crate) async fn restriction_of(
    db: &impl ConnectionTrait,
    member_id: &str,
    now: DateTime<FixedOffset>,
) -> PluginResult<Option<restrictions::Model>> {
    let open = Condition::any()
        .add(restrictions::Column::EndsAt.is_null())
        .add(restrictions::Column::EndsAt.gt(now));
    let mut found = restrictions::Entity::find()
        .filter(restrictions::Column::MemberId.eq(member_id))
        .filter(restrictions::Column::LiftedAt.is_null())
        .filter(restrictions::Column::StartsAt.lte(now))
        .filter(open)
        .order_by_desc(restrictions::Column::EndsAt)
        .all(db)
        .await?;
    // Without an end is the longest, wherever the database puts those.
    let endless = found.iter().position(|own| own.ends_at.is_none()).unwrap_or(0);
    Ok((!found.is_empty()).then(|| found.swap_remove(endless)))
}

/// The values that stay of someone. They take a moment, so compute them before the
/// transaction.
pub(crate) struct Traces {
    username: Option<String>,
    /// Nothing if the person can come back at once.
    barred: Vec<String>,
}

impl Traces {
    pub(crate) async fn of(
        db: &impl ConnectionTrait,
        digester: &Digester,
        member: &accounts::Model,
        leaving: &Leaving,
    ) -> PluginResult<Self> {
        let username = match &member.username {
            Some(username) => Some(digester.digest(Of::Username, username).await?),
            None => None,
        };
        let mut own = vec![];
        if leaving.barred_until.is_some_and(|until| until > Utc::now()) {
            if let Some(email) = &member.email {
                own.push(digester.digest(Of::Email, &email_key(email)).await?);
            }
            let logins = logins::Entity::find()
                .filter(logins::Column::MemberId.eq(&member.id))
                .all(db)
                .await?;
            for key in logins.into_iter().filter_map(|login| login.subject_key) {
                own.push(digester.digest(Of::Login, &key).await?);
            }
        }
        Ok(Self { username, barred: own })
    }
}

/// End a membership, in the transaction of whoever asks for it.
///
/// `by` is the administrator, or nobody if the person did it.
pub(crate) async fn leave(
    transaction: &mut EventTransaction,
    mailer: Mailer,
    member: &accounts::Model,
    leaving: Leaving,
    traces: Traces,
    by: Option<(&str, &str)>,
) -> PluginResult<()> {
    let leaving = Leaving { by_admin: leaving.by_admin || by.is_some(), ..leaving };
    let db = transaction.connection();
    let own = accounts::Entity::find_by_id(&member.id).filter(accounts::Column::LeftAt.is_null());
    if own.one(db).await?.is_none() {
        // Someone else was faster.
        return Err(PluginError::not_found("Member not found").with_code("UNKNOWN_MEMBER"));
    }
    if let Some(digest) = traces.username {
        retired_usernames::Entity::insert(retired_usernames::ActiveModel {
            digest: Set(digest),
            retired_at: Set(leaving.left_at),
        })
        .on_conflict(OnConflict::column(retired_usernames::Column::Digest).do_nothing().to_owned())
        .exec_without_returning(db)
        .await?;
    }
    if let Some(until) = leaving.barred_until {
        let person = random_id();
        for digest in traces.barred {
            let mut again = OnConflict::column(barred::Column::Digest);
            again.update_columns([barred::Column::Until, barred::Column::Person]);
            barred::Entity::insert(barred::ActiveModel {
                digest: Set(digest),
                person: Set(person.clone()),
                until: Set(until),
            })
            .on_conflict(again)
            .exec_without_returning(db)
            .await?;
        }
    }

    let Some(erase_at) = leaving.erase_at else {
        erase(transaction, mailer, &member.id, leaving).await?;
        let db = transaction.connection();
        let disposal = disposal(DisposalReason::Left, by.map(|(who, _)| who.to_string()));
        return if by.is_some() {
            Ok(disposal.record(db).await?)
        } else {
            // One entry a day, as nobody would find anything else on a busy site.
            let clock = Clock::read(db).await?;
            Ok(disposal.record_since(db, clock.start_of(clock.today())).await?)
        };
    };
    accounts::Entity::update_many()
        .set(accounts::ActiveModel {
            // Others can have the address from now on, and nobody signs in with these.
            username_key: Set(None),
            email_key: Set(None),
            password_hash: Set(None),
            left_at: Set(Some(leaving.left_at)),
            left_by: Set(by.map(|(who, _)| who.to_string())),
            left_by_admin: Set(leaving.by_admin),
            left_reason: Set(by.map(|(_, reason)| reason.to_string())),
            erase_at: Set(Some(erase_at)),
            ..Default::default()
        })
        .filter(accounts::Column::Id.eq(&member.id))
        .exec(db)
        .await?;
    logins::Entity::update_many()
        .col_expr(logins::Column::SubjectKey, Expr::value(None::<String>))
        .col_expr(logins::Column::RefreshToken, Expr::value(None::<String>))
        .filter(logins::Column::MemberId.eq(&member.id))
        .exec(db)
        .await?;
    sign_out(db, &member.id).await?;
    resets::Entity::delete_many().filter(resets::Column::MemberId.eq(&member.id)).exec(db).await?;
    remember(db, &member.id, leaving).await
}

/// Tell that one member is gone. Belongs into the transaction of [`erase`], as it is often
/// the only record that someone has left.
pub(crate) fn disposal(reason: DisposalReason, actor: Option<String>) -> Disposal {
    crate::disposing::kind().disposed(1, reason, actor)
}

/// Until when the person with this value cannot join again, if that is so.
pub(crate) async fn barred_until(
    db: &impl ConnectionTrait,
    digest: &str,
) -> PluginResult<Option<DateTime<FixedOffset>>> {
    let own = barred::Entity::find_by_id(digest).one(db).await?;
    Ok(own.map(|own| own.until).filter(|until| *until > Utc::now()))
}

/// Let someone join again before that, with the address and every other service. Only
/// administrators do, by registering the person themselves.
pub(crate) async fn let_back(db: &impl ConnectionTrait, digest: &str) -> PluginResult<()> {
    if let Some(own) = barred::Entity::find_by_id(digest).one(db).await? {
        barred::Entity::delete_many()
            .filter(barred::Column::Person.eq(own.person))
            .exec(db)
            .await?;
    }
    Ok(())
}

/// Everywhere at once.
pub(crate) async fn sign_out(db: &impl ConnectionTrait, member_id: &str) -> PluginResult<()> {
    sessions::Entity::delete_many()
        .filter(sessions::Column::MemberId.eq(member_id))
        .exec(db)
        .await?;
    Ok(())
}

/// Someone is gone. Plugins that know members by their ID forget it with an inline
/// subscriber, which is part of the same transaction.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MemberErased<'a> {
    member_id: &'a str,
}

impl Event for MemberErased<'_> {
    const NAME: &'static str = "members.erased";
}

/// Delete everything that is known about someone, and every mail to the person.
pub(crate) async fn erase(
    transaction: &mut EventTransaction,
    mailer: Mailer,
    member_id: &str,
    leaving: Leaving,
) -> PluginResult<()> {
    let db = transaction.connection();
    macro_rules! forget {
        ($($table:ident),*) => {
            $($table::Entity::delete_many()
                .filter($table::Column::MemberId.eq(member_id))
                .exec(db)
                .await?;)*
        };
    }
    forget!(consents, logins, notes, resets, restrictions, sessions);
    mailer.forget(db, member_id).await?;
    accounts::Entity::delete_by_id(member_id).exec(db).await?;
    remember(db, member_id, Leaving { erase_at: None, ..leaving }).await?;
    transaction.emit(&MemberErased { member_id }).await?;
    Ok(())
}

async fn remember(
    db: &impl ConnectionTrait,
    member_id: &str,
    leaving: Leaving,
) -> PluginResult<()> {
    let note = serde_json::to_value(leaving).map_err(|_| PluginError::internal())?;
    Ok(Erasure::new(PLUGIN_NAME, member_id, note).remember(db).await?)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::{
        Database, DatabaseConnection, DbBackend, PaginatorTrait, Statement,
    };
    use yeollin_plugin::{
        yeollin_core::{disposals, migrate_core, set_period},
        EventBus, SubscriberRegistration,
    };

    use super::*;

    async fn site() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        db
    }

    /// Someone with a row in every table.
    async fn join(db: &DatabaseConnection, id: &str) -> accounts::Model {
        let now = Utc::now().fixed_offset();
        let name = format!("{id}-name");
        let email = format!("{id}@Example.com");
        let member = accounts::ActiveModel {
            id: Set(id.to_string()),
            username: Set(Some(name.clone())),
            username_key: Set(Some(name)),
            email: Set(Some(email.clone())),
            email_key: Set(Some(email_key(&email))),
            password_hash: Set(Some("hash".to_string())),
            kind_id: Set("general".to_string()),
            joined_at: Set(now),
            ..Default::default()
        };
        accounts::Entity::insert(member).exec_without_returning(db).await.unwrap();
        for table in tables_with_members(db).await {
            let text = match table.as_str() {
                "members_consents" => "(member_id, kind_id, version_id, number, decision) VALUES (?, 'k', 'v', 1, 'agreed')",
                "members_logins" => "(member_id, provider, subject_key) VALUES (?1, 'kakao', 'kakao:' || ?1)",
                "members_notes" => "(member_id, author, text) VALUES (?, 'admin', 'called')",
                "members_resets" => "(member_id, token_hash, expires_at) VALUES (?1, 'r' || ?1, '2030-01-01T00:00:00Z')",
                "members_restrictions" => "(member_id, reason, created_by, lifted_at) VALUES (?, 'old', 'admin', '2020-01-01T00:00:00Z')",
                "members_sessions" => "(member_id, token_hash, stays, expires_at) VALUES (?1, 's' || ?1, 0, '2030-01-01T00:00:00Z')",
                other => panic!("add {other} to this test and to `erase`"),
            };
            let sql = format!("INSERT INTO {table} {text}");
            let row = Statement::from_sql_and_values(DbBackend::Sqlite, sql, [id.into()]);
            db.execute_raw(row).await.unwrap();
        }
        accounts::Entity::find_by_id(id).one(db).await.unwrap().unwrap()
    }

    async fn tables_with_members(db: &DatabaseConnection) -> Vec<String> {
        let sql = "SELECT m.name AS name FROM sqlite_master m JOIN pragma_table_info(m.name) c \
                   WHERE m.type = 'table' AND c.name = 'member_id' ORDER BY m.name";
        let rows = db.query_all_raw(Statement::from_string(DbBackend::Sqlite, sql)).await.unwrap();
        rows.iter().map(|row| row.try_get("", "name").unwrap()).collect()
    }

    async fn rows_of(db: &DatabaseConnection, id: &str) -> i64 {
        let mut count = 0;
        for table in tables_with_members(db).await {
            let sql = format!("SELECT COUNT(*) AS rows FROM {table} WHERE member_id = ?");
            let query = Statement::from_sql_and_values(DbBackend::Sqlite, sql, [id.into()]);
            let row = db.query_one_raw(query).await.unwrap().unwrap();
            count += row.try_get::<i64>("", "rows").unwrap();
        }
        count
    }

    async fn restrict(db: &DatabaseConnection, id: &str, days: Option<i64>) {
        let now = Utc::now().fixed_offset();
        restrictions::Entity::insert(restrictions::ActiveModel {
            member_id: Set(id.to_string()),
            reason: Set("spam".to_string()),
            starts_at: Set(now),
            ends_at: Set(days.map(|days| now + Duration::days(days))),
            created_by: Set("admin".to_string()),
            ..Default::default()
        })
        .exec_without_returning(db)
        .await
        .unwrap();
    }

    const ADMIN: Option<(&str, &str)> = Some(("admin", "asked for it"));

    async fn go_by(
        db: &DatabaseConnection,
        member: &accounts::Model,
        by: Option<(&str, &str)>,
    ) -> Leaving {
        let digester = Digester::of_site(db).await.unwrap();
        let leaving = Leaving::now(db, member).await.unwrap();
        let traces = Traces::of(db, &digester, member, &leaving).await.unwrap();
        let mut transaction = EventBus::new(db.clone(), []).unwrap().begin().await.unwrap();
        leave(&mut transaction, Mailer::default(), member, leaving, traces, by).await.unwrap();
        transaction.commit().await.unwrap();
        leaving
    }

    async fn go(db: &DatabaseConnection, member: &accounts::Model) -> Leaving {
        go_by(db, member, ADMIN).await
    }

    async fn keep_for(db: &DatabaseConnection, months: u32) {
        set_period(db, DISPOSALS, Period::Months(months)).await.unwrap();
    }

    async fn told(db: &DatabaseConnection) -> Vec<(DisposalReason, Option<String>, u32)> {
        let (entries, _) = disposals(db, 1, 20).await.unwrap();
        let all = entries.into_iter().map(|own| own.what);
        all.map(|own| (own.reason, own.actor, own.items)).collect()
    }

    #[tokio::test]
    async fn nothing_is_left_of_someone_who_is_erased() {
        let db = site().await;
        let (one, other) = (join(&db, "one").await, join(&db, "other").await);
        go(&db, &one).await;

        assert!(accounts::Entity::find_by_id("one").one(&db).await.unwrap().is_none());
        assert_eq!(rows_of(&db, "one").await, 0);
        assert_eq!(rows_of(&db, &other.id).await, 6, "others stay as they are");
        let kept = retired_usernames::Entity::find().all(&db).await.unwrap();
        assert_eq!(kept.len(), 1);
        assert!(!kept[0].digest.contains("one"));
        assert_eq!(barred::Entity::find().count(&db).await.unwrap(), 0, "they can come back");
    }

    /// Others that know members by their ID, such as one whose rows only lose it.
    #[rstest]
    #[case::hears_of_it("one", true)]
    #[case::fails("other", false)]
    #[tokio::test]
    async fn plugins_forget_someone_together_with_this_one(
        #[case] known: &'static str,
        #[case] is_gone: bool,
    ) {
        let db = site().await;
        let one = join(&db, "one").await;
        let forgets = SubscriberRegistration::inline("forget", ["members.erased"], move |event, _| {
            Box::pin(async move {
                anyhow::ensure!(event.payload == serde_json::json!({ "memberId": known }));
                Ok(())
            })
        });
        let events = EventBus::new(db.clone(), [forgets.for_plugin("test")]).unwrap();
        let digester = Digester::of_site(&db).await.unwrap();
        let leaving = Leaving::now(&db, &one).await.unwrap();
        let traces = Traces::of(&db, &digester, &one, &leaving).await.unwrap();
        let mut transaction = events.begin().await.unwrap();
        let left = leave(&mut transaction, Mailer::default(), &one, leaving, traces, None).await;
        assert_eq!(left.is_ok(), is_gone);
        assert_eq!(transaction.commit().await.is_ok(), is_gone);
        let found = accounts::Entity::find_by_id("one").one(&db).await.unwrap();
        assert_eq!(found.is_none(), is_gone, "all of them forget someone, or nobody does");
    }

    #[tokio::test]
    async fn someone_who_left_is_known_until_the_day() {
        let db = site().await;
        let one = join(&db, "one").await;
        keep_for(&db, 6).await;
        let leaving = go(&db, &one).await;
        // Those who have left already keep the day that they were told.
        keep_for(&db, 1).await;

        let left = accounts::Entity::find_by_id("one").one(&db).await.unwrap().unwrap();
        assert_eq!(left.email, one.email);
        assert_eq!((left.email_key, left.username_key, left.password_hash), (None, None, None));
        assert_eq!(left.erase_at, leaving.erase_at);
        assert_eq!(left.left_by.as_deref(), Some("admin"));
        // Agreements, notes, restrictions, and which services it was stay for administrators.
        assert_eq!(rows_of(&db, "one").await, 4);
        let clock = Clock::read(&db).await.unwrap();
        let end = leaving.erase_at.unwrap().to_utc();
        assert_eq!(Some(clock.day_of(end)), Period::Months(6).after(clock.today()));
        assert!(clock.shown(end).ends_with("03:00"));
        assert!(told(&db).await.is_empty(), "nothing is erased yet");
    }

    #[tokio::test]
    async fn the_history_tells_how_many_were_erased_at_once() {
        let db = site().await;
        for (id, by) in [("a", None), ("b", ADMIN), ("c", None), ("d", ADMIN), ("e", None)] {
            let member = join(&db, id).await;
            go_by(&db, &member, by).await;
        }
        let mut told = told(&db).await;
        told.sort_by_key(|(_, _, items)| *items);
        let admin = (DisposalReason::Left, Some("admin".to_string()), 1);
        assert_eq!(told, [admin.clone(), admin, (DisposalReason::Left, None, 3)]);
    }

    #[rstest]
    #[case::never_restricted(None, None)]
    #[case::for_a_month(Some(Some(30)), Some(30))]
    #[case::for_longer_than_a_year(Some(Some(900)), Some(365))]
    #[case::without_an_end(Some(None), Some(365))]
    #[tokio::test]
    async fn restricted_people_cannot_come_back_at_once(
        #[case] restriction: Option<Option<i64>>,
        #[case] days: Option<i64>,
    ) {
        let db = site().await;
        let one = join(&db, "one").await;
        if let Some(length) = restriction {
            restrict(&db, "one", length).await;
        }
        let leaving = go(&db, &one).await;

        let until = leaving.barred_until.map(|until| (until - leaving.left_at).num_hours());
        assert_eq!(until.map(|hours| (hours + 12) / 24), days);
        // The address and the other service.
        let values = barred::Entity::find().all(&db).await.unwrap();
        assert_eq!(values.len(), if days.is_some() { 2 } else { 0 });
        assert!(values.iter().all(|value| !value.digest.contains("one")));
    }

    #[tokio::test]
    async fn a_restriction_lasts_until_the_end_of_its_last_day() {
        let clock = Clock::read(&site().await).await.unwrap();
        let day = clock.today();
        let end = clock.start_of(day.succ_opt().unwrap());
        assert_eq!(last_day(&clock, end.into()), day);
    }

    #[tokio::test]
    async fn an_administrator_can_let_someone_back() {
        let db = site().await;
        for id in ["one", "other"] {
            let member = join(&db, id).await;
            restrict(&db, id, None).await;
            go(&db, &member).await;
        }
        let digester = Digester::of_site(&db).await.unwrap();
        let address = digester.digest(Of::Email, "one@example.com").await.unwrap();
        let service = digester.digest(Of::Login, "kakao:one").await.unwrap();
        assert!(barred_until(&db, &address).await.unwrap().is_some());
        assert!(barred_until(&db, &service).await.unwrap().is_some());

        let_back(&db, &address).await.unwrap();
        assert!(barred_until(&db, &address).await.unwrap().is_none());
        assert!(barred_until(&db, &service).await.unwrap().is_none(), "the same person");
        assert_eq!(barred::Entity::find().count(&db).await.unwrap(), 2, "not the other one");
    }

    #[rstest]
    #[case::erased_at_once(0)]
    #[case::kept_for_a_month(1)]
    #[tokio::test]
    async fn nobody_leaves_twice(#[case] months: u32) {
        let db = site().await;
        let one = join(&db, "one").await;
        keep_for(&db, months).await;
        let leaving = go(&db, &one).await;
        let digester = Digester::of_site(&db).await.unwrap();
        let traces = Traces::of(&db, &digester, &one, &leaving).await.unwrap();
        let mut transaction = EventBus::new(db.clone(), []).unwrap().begin().await.unwrap();
        let again = leave(&mut transaction, Mailer::default(), &one, leaving, traces, None).await;
        assert!(again.is_err());
    }
}
