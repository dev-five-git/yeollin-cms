//! How long inquiries stay, and the night on which they go.
//!
//! An inquiry keeps the period that the site had when it came in, as the person agreed to
//! that one. It counts from the day on which the inquiry is done. One that came in while the
//! site had none gets the next period that an administrator chooses.

use std::{collections::BTreeSet, time::Duration};

use chrono::{DateTime, Days, Utc};
use sea_orm::{
    sea_query::Condition, ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use site::Clock;
use yeollin_plugin::{
    masked_name,
    yeollin_core::{DisposalReason, EventTransaction, Period},
    DisposalKind, DisposalWords, Disposing, EventBus, IntakeWords, JobContext, Mailer, Outlook,
    PluginError, PluginResult, RuntimeStorage, Upcoming, UpcomingLines, WidgetText, WithoutPeriod,
};

use crate::{
    erasing::erase,
    models::entries::{ActiveModel, Column, Entity, Model},
    state::{forget_long_gone, night_of, to_store, BEGIN},
    PLUGIN_NAME,
};

pub(crate) const PAUSE: Duration = Duration::from_secs(10 * 60);
/// How many go in one transaction at night, as visitors wait for it to end.
const BATCH: u64 = 100;

fn without_period() -> Condition {
    Condition::all().add(Column::KeepsMonths.is_null())
}

/// Days on which inquiries without a period were done.
async fn days_done(db: &impl sea_orm::ConnectionTrait, clock: &Clock) -> PluginResult<BTreeSet<chrono::NaiveDate>> {
    let times: Vec<DateTime<Utc>> = Entity::find()
        .select_only()
        .column(Column::DoneAt)
        .filter(without_period())
        .filter(Column::DoneAt.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    Ok(times.into_iter().map(|time| clock.day_of(time)).collect())
}

fn done_on(clock: &Clock, day: chrono::NaiveDate) -> Condition {
    without_period()
        .add(Column::DoneAt.gte(clock.start_of(day)))
        .add(Column::DoneAt.lt(clock.start_of(day + Days::new(1))))
}

/// Those with a period all go one day, also if nobody has done them yet. Of the others, only
/// what is done can be over.
async fn foresee(db: &DatabaseConnection, period: Period) -> PluginResult<Outlook> {
    let planned = Entity::find().filter(Column::KeepsMonths.is_not_null()).count(db).await?;
    let clock = Clock::read(db).await?;
    let night = clock.day_of(clock.next_night());
    let mut overdue = 0;
    for day in days_done(db, &clock).await? {
        if period.after(day).is_some_and(|end| end <= night) {
            overdue += Entity::find().filter(done_on(&clock, day)).count(db).await?;
        }
    }
    Ok(Outlook { planned, overdue })
}

/// Give the period to every inquiry that came in without one. They keep it from then on.
async fn schedule(db: &DatabaseTransaction, period: Period) -> PluginResult<()> {
    let Some(months) = to_store(period) else { return Ok(()) };
    let clock = Clock::read(db).await?;
    for day in days_done(db, &clock).await? {
        let night = ActiveModel {
            erase_at: Set(night_of(&clock, day, period).map(Into::into)),
            ..Default::default()
        };
        Entity::update_many().set(night).filter(done_on(&clock, day)).exec(db).await?;
    }
    let own = ActiveModel { keeps_months: Set(Some(months)), ..Default::default() };
    Entity::update_many().set(own).filter(without_period()).exec(db).await?;
    Ok(())
}

pub(crate) fn kind() -> DisposalKind {
    DisposalKind::new(
        PLUGIN_NAME,
        DisposalWords {
            title: WidgetText::new("Inquiries", "1:1 문의"),
            from: WidgetText::new("From the day they are done", "처리를 마친 날부터"),
            after: WidgetText::new("after they are done", "처리 후"),
            without: WithoutPeriod::Endless(WidgetText::new(
                "Only inquiries that come in after you save stay until someone deletes them.",
                "저장한 뒤 접수하는 문의만 자동으로 파기하지 않습니다.",
            )),
        },
        BEGIN,
        (
            |db, most| Box::pin(list(db, most)),
            |db, period| Box::pin(foresee(db, period)),
        ),
        (
            |transaction, period| {
                Box::pin(async move { schedule(transaction.connection(), period).await })
            },
            |transaction, what| Box::pin(dispose(transaction, what)),
        ),
    )
    .from_intake(IntakeWords {
        changed: WidgetText::new(
            "The inquiries that are there keep their period",
            "이미 접수한 문의의 기간은 바뀌지 않습니다",
        ),
        changed_note: WidgetText::new(
            "Another period is only for inquiries that come in after you save. Check the period in the consent of the inquiry settings, too.",
            "바꾼 기간은 저장한 뒤 접수하는 문의부터 적용됩니다. 문의 설정의 동의 문구에 적힌 기간도 확인하세요.",
        ),
        off: WidgetText::new(
            "Inquiries that are still deleted after the period they came in with: {count}",
            "이미 접수한 문의 {count}건은 접수할 때의 기간대로 파기합니다",
        ),
        first: WidgetText::new(
            "Also applies to inquiries that came in without a period",
            "기간 없이 접수한 문의에도 적용합니다",
        ),
        first_overdue: WidgetText::new(
            "The period of {count} of them is over already. They are deleted at the next 3 a.m., which cannot be undone.",
            "기간이 벌써 지난 문의 {count}건은 다음 새벽 3시에 파기하고, 되돌릴 수 없습니다.",
        ),
        first_note: WidgetText::new(
            "They keep this period even if you choose another one later.",
            "이 기간은 나중에 바꿔도 이미 접수한 문의에는 그대로 적용됩니다.",
        ),
    })
}

async fn list(db: &DatabaseConnection, most: u64) -> PluginResult<UpcomingLines> {
    let clock = Clock::read(db).await?;
    let all = Entity::find().filter(Column::EraseAt.is_not_null());
    let total = all.clone().count(db).await?;
    let next = all.order_by_asc(Column::EraseAt).order_by_asc(Column::Number).limit(most);
    let line = |own: Model| {
        let on = clock.day_of(own.erase_at?.to_utc());
        let (name, number) = (masked_name(&own.name), own.number);
        Some(Upcoming {
            name: WidgetText::new(format!("{name} (#{number})"), format!("{name} (#{number})")),
            warning: WidgetText::new(
                format!(
                    "This deletes the inquiry of {name} (#{number}) with its files, answers, and \
                     notes before the day ({on}). The history does not keep who asked or what."
                ),
                format!(
                    "{name} 님의 문의(#{number})를 첨부 파일, 답변, 메모와 함께 예정일({on})보다 먼저 \
                     파기합니다. 파기 내역에는 이름과 문의 내용을 남기지 않습니다."
                ),
            ),
            id: own.id,
            on,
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

async fn dispose(transaction: &mut EventTransaction, what: Disposing) -> PluginResult<u32> {
    let db = transaction.connection();
    let own = Entity::find_by_id(&what.id).filter(Column::EraseAt.is_not_null()).one(db).await?;
    // Someone may have opened it again.
    let Some(own) = own else { return Ok(0) };
    let storage = what.storage.ok_or_else(PluginError::internal)?;
    erase(db, what.mailer, &storage, &own.id).await?;
    Ok(1)
}

pub(crate) async fn run(context: JobContext) -> anyhow::Result<()> {
    forget_long_gone(&context.db).await.map_err(|error| anyhow::anyhow!("{error:?}"))?;
    // Nobody can send files to an application without it.
    let Some(storage) = context.storage else { return Ok(()) };
    erase_due(&context.events, context.mailer, &storage)
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))
}

/// A server that was off at night does it once it is on again.
async fn erase_due(
    events: &EventBus,
    mailer: Mailer,
    storage: &RuntimeStorage,
) -> PluginResult<()> {
    let clock = Clock::read(events.database()).await?;
    loop {
        let transaction = events.begin().await?;
        let db = transaction.connection();
        let due: Vec<String> = Entity::find()
            .select_only()
            .column(Column::Id)
            .filter(Column::EraseAt.lte(clock.now))
            .limit(BATCH)
            .into_tuple()
            .all(db)
            .await?;
        if due.is_empty() {
            return Ok(());
        }
        for id in &due {
            erase(db, mailer, storage, id).await?;
        }
        // One entry for the night.
        let items = u32::try_from(due.len()).unwrap_or(u32::MAX);
        kind()
            .disposed(items, DisposalReason::Expired, None)
            .record_since(db, clock.now)
            .await?;
        transaction.commit().await?;
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use yeollin_plugin::yeollin_core::{disposals, set_period};

    use super::*;
    use crate::{
        routes::tests::Site,
        state::{change_to, InquiryState},
    };

    async fn found(site: &Site, id: &str) -> Model {
        Entity::find_by_id(id).one(site.db()).await.unwrap().unwrap()
    }

    /// As an administrator saves it.
    async fn choose(site: &Site, period: Period) {
        let transaction = site.events.begin().await.unwrap();
        set_period(transaction.connection(), PLUGIN_NAME, period).await.unwrap();
        schedule(transaction.connection(), period).await.unwrap();
        transaction.commit().await.unwrap();
    }

    async fn end(site: &Site, id: &str, days_ago: i64) {
        change_to(site.db(), id, InquiryState::Done).await.unwrap();
        let past = Utc::now() - chrono::Duration::days(days_ago);
        let own = ActiveModel { done_at: Set(Some(past.into())), ..Default::default() };
        Entity::update_many().set(own).filter(Column::Id.eq(id)).exec(site.db()).await.unwrap();
    }

    async fn keep(site: &Site, id: &str, months: Option<i32>) {
        let own = ActiveModel { keeps_months: Set(months), ..Default::default() };
        Entity::update_many().set(own).filter(Column::Id.eq(id)).exec(site.db()).await.unwrap();
    }

    #[rstest]
    #[case::longer(Period::Months(60))]
    #[case::shorter(Period::Months(1))]
    #[case::endless(Period::Endless)]
    #[tokio::test]
    async fn an_inquiry_keeps_the_period_that_the_person_agreed_to(#[case] later: Period) {
        let site = Site::new().await;
        keep(&site, "group", Some(36)).await;
        choose(&site, later).await;
        change_to(site.db(), "group", InquiryState::Done).await.unwrap();
        let clock = Clock::read(site.db()).await.unwrap();
        let expected = Period::Months(36).after(clock.today()).unwrap();
        let night = found(&site, "group").await.erase_at.unwrap();
        assert_eq!(clock.day_of(night.to_utc()), expected);
    }

    #[tokio::test]
    async fn those_without_a_period_get_the_next_one_and_keep_it() {
        let site = Site::new().await;
        end(&site, "parking", 100).await;
        end(&site, "group", 5).await;
        assert_eq!(found(&site, "parking").await.erase_at, None);

        let outlook = foresee(site.db(), Period::Months(3)).await.unwrap();
        assert_eq!(outlook, Outlook { planned: 0, overdue: 1 });
        choose(&site, Period::Months(3)).await;
        let clock = Clock::read(site.db()).await.unwrap();
        let on = |own: Model| own.erase_at.map(|night| night.to_utc());
        assert_eq!(on(found(&site, "parking").await), Some(clock.next_night()));
        assert!(on(found(&site, "group").await) > Some(clock.next_night()));
        // Nobody has done this one, so it has a period, but no night.
        let open = found(&site, "refund").await;
        assert_eq!((open.keeps_months, open.erase_at), (Some(3), None));

        choose(&site, Period::Months(60)).await;
        assert_eq!(found(&site, "refund").await.keeps_months, Some(3));
    }

    #[tokio::test]
    async fn what_nobody_has_done_yet_counts_as_planned() {
        let site = Site::new().await;
        keep(&site, "group", Some(36)).await;
        keep(&site, "refund", Some(36)).await;
        end(&site, "group", 0).await;
        end(&site, "parking", 100).await;
        let outlook = foresee(site.db(), Period::Endless).await.unwrap();
        assert_eq!(outlook, Outlook { planned: 2, overdue: 0 });
    }

    #[tokio::test]
    async fn only_what_is_due_goes_at_night() {
        let site = Site::new().await;
        for (id, days) in [("parking", -1), ("group", 1)] {
            end(&site, id, 0).await;
            let night = Utc::now() + chrono::Duration::days(days);
            let own = ActiveModel { erase_at: Set(Some(night.into())), ..Default::default() };
            Entity::update_many().set(own).filter(Column::Id.eq(id)).exec(site.db()).await.unwrap();
        }
        site.reply("parking", "answer", "sent", 0).await;
        // The second time nobody is left.
        for _ in 0..2 {
            erase_due(&site.events, Mailer::default(), &site.storage).await.unwrap();
        }
        let left: Vec<_> = Entity::find().order_by_asc(Column::Number).all(site.db()).await.unwrap();
        assert_eq!(left.iter().map(|own| own.id.as_str()).collect::<Vec<_>>(), ["group", "refund"]);
        let (told, _) = disposals(site.db(), 1, 20).await.unwrap();
        assert_eq!(told.iter().map(|own| own.what.items).collect::<Vec<_>>(), [1]);
    }

    #[tokio::test]
    async fn the_list_hides_who_asked_and_what() {
        let site = Site::new().await;
        keep(&site, "group", Some(36)).await;
        end(&site, "group", 0).await;
        let lines = list(site.db(), 5).await.unwrap();
        assert_eq!((lines.lines, lines.next[0].name.ko.as_str()), (1, "김*늘 (#2)"));
        assert!(!format!("{lines:?}").contains("단체 관람"));
    }
}
