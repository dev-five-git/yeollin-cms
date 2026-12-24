//! What this plugin offers for the dashboard.

use std::collections::HashMap;

use sea_orm::{
    prelude::DateTimeWithTimeZone, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr,
    EntityTrait, Order, PaginatorTrait, QueryFilter, QueryOrder, Statement, Value,
};
use yeollin_plugin::{
    yeollin_core::ContentLanguages, ChartData, DayRange, NumberData, OfferedShortcut,
    ShortcutSource, Widget, WidgetContext, WidgetPart, WidgetText,
};

use crate::{
    models::{boards, posts},
    names::{shown, Names},
    review::ReviewState,
};

fn board() -> WidgetText {
    WidgetText::new("Board", "게시판")
}

fn unit() -> WidgetText {
    WidgetText::new("posts", "건")
}

/// Every board in the order of the menu, with its name in the languages of the admin.
async fn named_boards(
    db: &DatabaseConnection,
) -> anyhow::Result<Vec<(boards::Model, WidgetText)>> {
    let languages = ContentLanguages::load(db).await?;
    let boards = boards::Entity::find()
        .order_by(boards::Column::Position, Order::Asc)
        .order_by(boards::Column::CreatedAt, Order::Asc)
        .all(db)
        .await?;
    boards
        .into_iter()
        .map(|board| {
            let names: Names = serde_json::from_value(board.names.clone())?;
            let name = |code: &str| match names.get(code) {
                Some(name) => name.clone(),
                None => shown(&names, &languages).to_string(),
            };
            let name = WidgetText::new(name("en"), name("ko"));
            Ok((board, name))
        })
        .collect()
}

/// New posts and changes alike, as in the list behind it.
pub(crate) fn review_requests() -> Widget {
    Widget::number(
        "review-requests",
        WidgetText::new("Posts to approve", "검토 요청 글"),
        "/boards/approvals",
        |WidgetContext { db, .. }| async move {
            let requested = posts::Column::Review.eq(ReviewState::Requested.stored());
            let count = posts::Entity::find().filter(requested).count(&db).await?;
            Ok(NumberData {
                value: count as f64,
                unit: unit(),
                note: None,
            })
        },
    )
    .only_if(|db| async move {
        let approving = boards::Column::ApprovalEnabled.eq(true);
        Ok(boards::Entity::find().filter(approving).count(&db).await? > 0)
    })
}

/// When each post was published that is published now, with the ID of its board. Those
/// whose last day is over are among them, but not those that were taken down or are in
/// the trash. Planned posts are once their time has come.
async fn published(
    db: &DatabaseConnection,
    days: &DayRange,
) -> anyhow::Result<Vec<(String, DateTimeWithTimeZone)>> {
    let until = days.until().min(chrono::Utc::now());
    let values = [days.since(), until].map(|moment| Value::from(DateTimeWithTimeZone::from(moment)));
    let query = Statement::from_sql_and_values(
        db.get_database_backend(),
        "SELECT post.board_id, entry.published_at FROM boards_posts post
         JOIN content_entries entry ON entry.id = post.entry_id
         WHERE entry.status = 'published'
             AND entry.published_at >= ? AND entry.published_at < ?",
        values,
    );
    let rows = db.query_all_raw(query).await?;
    let posts = rows
        .iter()
        .map(|row| Ok((row.try_get("", "board_id")?, row.try_get("", "published_at")?)));
    Ok(posts.collect::<Result<_, DbErr>>()?)
}

pub(crate) fn post_trend() -> Widget {
    Widget::chart(
        "post-trend",
        WidgetText::new("Post trend", "글 추이"),
        |WidgetContext { db, days, .. }| async move {
            let posts = published(&db, &days).await?;
            Ok(ChartData {
                subject: WidgetText::new("Posts", "글"),
                unit: unit(),
                note: Some(WidgetText::new(
                    "Posts that were taken down or deleted do not count.",
                    "내리거나 지운 글은 세지 않습니다.",
                )),
                days: days.count(posts.into_iter().map(|(_, time)| time)),
            })
        },
    )
    .parts(board(), |WidgetContext { db, days, .. }| async move {
        let mut times = HashMap::<_, Vec<_>>::new();
        for (board, time) in published(&db, &days).await? {
            times.entry(board).or_default().push(time);
        }
        let boards = named_boards(&db).await?;
        let parts = boards.into_iter().map(|(board, name)| WidgetPart {
            days: days.count(times.remove(&board.id).unwrap_or_default()),
            id: board.id,
            name,
        });
        Ok(parts.collect::<Vec<_>>())
    })
}

/// One for every board, for as long as it is there.
pub(crate) fn new_post() -> ShortcutSource {
    let help = WidgetText::new(
        "A new board brings “New post in …”, which is off at first and goes with the board.",
        "게시판을 만들면 ‘○○ 새 글 쓰기’가 꺼진 채 생기고, 게시판을 지우면 함께 사라집니다.",
    );
    ShortcutSource::new("new-post", board(), help, |db| async move {
        let boards = named_boards(&db).await?;
        let shortcuts = boards.into_iter().map(|(board, name)| OfferedShortcut {
            id: board.id,
            name: WidgetText::new(
                format!("New post in {}", name.en),
                format!("{} 새 글 쓰기", name.ko),
            ),
            address: format!("/boards?board={}&edit=new", board.slug),
            owner: name,
        });
        Ok(shortcuts.collect::<Vec<_>>())
    })
}
