//! People who have left, for the screen that shows what goes when.

use sea_orm::{
    ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    QuerySelect,
};
use site::Clock;
use yeollin_plugin::{
    masked_name,
    yeollin_core::{EventTransaction, Period},
    DisposalKind, DisposalWords, Disposing, Mailer, Outlook, PluginError, PluginResult, Upcoming,
    UpcomingLines, WidgetText, WithoutPeriod,
};

use crate::{
    leaving::{erase, Leaving, BEGIN, DISPOSALS},
    models::accounts::{Column, Entity, Model},
};

pub(crate) fn kind() -> DisposalKind {
    DisposalKind::new(
        DISPOSALS,
        DisposalWords {
            title: WidgetText::new("Members who left", "탈퇴 회원 정보"),
            from: WidgetText::new("From the day they leave", "탈퇴한 날부터"),
            after: WidgetText::new("after leaving", "탈퇴 후"),
            without: WithoutPeriod::AtOnce(WidgetText::new(
                "Deleted as soon as they leave",
                "탈퇴하면 바로 파기",
            )),
        },
        BEGIN,
        (
            |db, most| Box::pin(list(db, most)),
            |db, period| Box::pin(foresee(db, period)),
        ),
        (
            // Everyone who has left has a day, or is gone.
            |_, _| Box::pin(async { Ok(()) }),
            |transaction, what| Box::pin(dispose(transaction, what)),
        ),
    )
}

/// Enough to tell people apart, and no more.
fn shown(member: &Model) -> WidgetText {
    let own = |nameless: &str| {
        let name = member
            .name
            .as_deref()
            .map_or_else(|| nameless.to_string(), masked_name);
        match &member.username {
            Some(username) => format!("{name} ({username})"),
            None => name,
        }
    };
    WidgetText::new(own("No name"), own("이름 없음"))
}

async fn list(db: &DatabaseConnection, most: u64) -> PluginResult<UpcomingLines> {
    let clock = Clock::read(db).await?;
    let left = Entity::find().filter(Column::EraseAt.is_not_null());
    let total = left.clone().count(db).await?;
    let next = left
        .order_by_asc(Column::EraseAt)
        .order_by_asc(Column::Id)
        .limit(most);
    let line = |member: Model| {
        let (name, on) = (shown(&member), clock.day_of(member.erase_at?.to_utc()));
        Some(Upcoming {
            warning: WidgetText::new(
                format!(
                    "This deletes the data of {} before the day ({on}). The history keeps \
                     neither the name nor how to reach the person.",
                    name.en
                ),
                format!(
                    "{} 회원의 정보를 예정일({on})보다 먼저 파기합니다. 파기 내역에는 이름과 \
                     연락처를 남기지 않습니다.",
                    name.ko
                ),
            ),
            name,
            on,
            id: member.id,
            items: 1,
            until: None,
        })
    };
    Ok(UpcomingLines {
        next: next.all(db).await?.into_iter().filter_map(line).collect(),
        lines: total,
        items: total,
    })
}

async fn foresee(db: &DatabaseConnection, _: Period) -> PluginResult<Outlook> {
    let planned = Entity::find()
        .filter(Column::EraseAt.is_not_null())
        .count(db)
        .await?;
    Ok(Outlook {
        planned,
        overdue: 0,
    })
}

async fn dispose(transaction: &mut EventTransaction, what: Disposing) -> PluginResult<u32> {
    let is_gone = erase_one(transaction, what.mailer, &what.id).await?;
    Ok(u32::from(is_gone))
}

/// Erase someone who has left. Answers whether there was anyone.
pub(crate) async fn erase_one(
    transaction: &mut EventTransaction,
    mailer: Mailer,
    id: &str,
) -> PluginResult<bool> {
    let own = Entity::find_by_id(id)
        .filter(Column::EraseAt.is_not_null())
        .one(transaction.connection())
        .await?;
    let Some(member) = own else { return Ok(false) };
    let left_at = member.left_at.ok_or_else(PluginError::internal)?;
    let leaving = Leaving {
        left_at,
        erase_at: None,
        barred_until: None,
        by_admin: member.left_by_admin,
    };
    erase(transaction, mailer, &member.id, leaving).await?;
    Ok(true)
}

#[cfg(test)]
pub(crate) mod tests {
    use rstest::rstest;
    use sea_orm::{Database, Set};
    use yeollin_plugin::{
        yeollin_core::{migrate_core, EventBus},
        Mailer,
    };

    use super::*;

    pub(crate) async fn site() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        db
    }

    /// Someone who is erased that many days from now, or a member.
    pub(crate) async fn add(db: &DatabaseConnection, id: &str, days: Option<i64>) {
        let now = chrono::Utc::now().fixed_offset();
        let member = crate::models::accounts::ActiveModel {
            id: Set(id.to_string()),
            name: Set(Some("정하린".to_string())),
            username: Set((id != "nobody").then(|| id.to_string())),
            kind_id: Set("general".to_string()),
            joined_at: Set(now),
            left_at: Set(days.map(|_| now)),
            erase_at: Set(days.map(|days| now + chrono::Duration::days(days))),
            ..Default::default()
        };
        Entity::insert(member)
            .exec_without_returning(db)
            .await
            .unwrap();
    }

    #[rstest]
    #[case::everyone(20, &["정*린 (soon)", "정*린", "정*린 (later)"])]
    #[case::the_first_ones(2, &["정*린 (soon)", "정*린"])]
    #[tokio::test]
    async fn people_who_left_come_by_their_day(#[case] most: u64, #[case] expected: &[&str]) {
        let db = site().await;
        for (id, days) in [
            ("later", Some(90)),
            ("member", None),
            ("soon", Some(3)),
            ("nobody", Some(30)),
        ] {
            add(&db, id, days).await;
        }
        let lines = list(&db, most).await.unwrap();
        let names: Vec<_> = lines
            .next
            .iter()
            .map(|line| line.name.ko.as_str())
            .collect();
        assert_eq!(
            (names.as_slice(), lines.lines, lines.items),
            (expected, 3, 3)
        );
        assert_eq!(
            foresee(&db, Period::AT_ONCE).await.unwrap(),
            Outlook {
                planned: 3,
                overdue: 0
            }
        );
    }

    #[rstest]
    #[case::someone_who_left("left", 1, 0)]
    #[case::a_member_stays("member", 0, 1)]
    #[case::someone_who_is_gone_already("gone", 0, 1)]
    #[tokio::test]
    async fn only_people_who_left_go_before_their_day(
        #[case] id: &str,
        #[case] items: u32,
        #[case] still_planned: u64,
    ) {
        let db = site().await;
        add(&db, "left", Some(30)).await;
        add(&db, "member", None).await;
        let mut transaction = EventBus::new(db.clone(), [])
            .unwrap()
            .begin()
            .await
            .unwrap();
        let what = Disposing {
            id: id.to_string(),
            until: None,
            mailer: Mailer::default(),
            storage: None,
        };
        assert_eq!(dispose(&mut transaction, what).await.unwrap(), items);
        transaction.commit().await.unwrap();
        assert_eq!(list(&db, 20).await.unwrap().lines, still_planned);
        assert!(Entity::find_by_id("member")
            .one(&db)
            .await
            .unwrap()
            .is_some());
    }
}
