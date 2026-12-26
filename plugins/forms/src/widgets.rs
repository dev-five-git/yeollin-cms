//! What this plugin offers for the dashboard.

use sea_orm::{
    ColumnTrait, Condition, EntityTrait, PaginatorTrait, QueryFilter, QuerySelect,
};
use yeollin_plugin::{ChartData, DayRange, NumberData, Widget, WidgetContext, WidgetText};

use crate::submission;

fn responses() -> WidgetText {
    WidgetText::new("responses", "건")
}

fn within(days: &DayRange) -> Condition {
    Condition::all()
        .add(submission::Column::CreatedAt.gte(days.since()))
        .add(submission::Column::CreatedAt.lt(days.until()))
}

pub(crate) fn new_responses() -> Widget {
    Widget::number(
        "new-responses",
        WidgetText::new("New form responses", "새 폼 응답"),
        // Every form, today.
        "/forms/submissions?days=1",
        |WidgetContext { db, days, .. }| async move {
            let count = submission::Entity::find()
                .filter(within(&days))
                .count(&db)
                .await?;
            Ok(NumberData {
                value: count as f64,
                unit: responses(),
                note: Some(WidgetText::new("Received today", "오늘 접수")),
            })
        },
    )
}

pub(crate) fn response_trend() -> Widget {
    Widget::chart(
        "response-trend",
        WidgetText::new("Form response trend", "폼 응답 추이"),
        |WidgetContext { db, days, .. }| async move {
            let moments: Vec<chrono::DateTime<chrono::FixedOffset>> = submission::Entity::find()
                .select_only()
                .column(submission::Column::CreatedAt)
                .filter(within(&days))
                .into_tuple()
                .all(&db)
                .await?;
            Ok(ChartData {
                subject: WidgetText::new("Form responses", "폼 응답"),
                unit: responses(),
                note: Some(WidgetText::new(
                    "Responses that were deleted or erased do not count.",
                    "지우거나 파기한 응답은 세지 않습니다.",
                )),
                days: days.count(moments),
            })
        },
    )
}
