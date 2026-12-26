//! What this plugin offers for the dashboard.

use sea_orm::{ColumnTrait, Condition, EntityTrait, PaginatorTrait, QueryFilter, QuerySelect};
use yeollin_plugin::{ChartData, DayRange, NumberData, Widget, WidgetContext, WidgetText};

use crate::{models::entries, state::InquiryState};

fn unit() -> WidgetText {
    WidgetText::new("inquiries", "건")
}

fn within(days: &DayRange) -> Condition {
    Condition::all()
        .add(entries::Column::CreatedAt.gte(days.since()))
        .add(entries::Column::CreatedAt.lt(days.until()))
}

/// Those that nobody has begun with, as many as there are in the list behind it.
pub(crate) fn waiting() -> Widget {
    Widget::number(
        "waiting",
        WidgetText::new("Inquiries waiting", "처리 대기 문의"),
        "/inquiries?state=received",
        |WidgetContext { db, days, .. }| async move {
            let received = entries::Column::State.eq(InquiryState::Received.name());
            let waiting = entries::Entity::find().filter(received);
            let today = waiting.clone().filter(within(&days)).count(&db).await?;
            Ok(NumberData {
                value: waiting.count(&db).await? as f64,
                unit: unit(),
                note: Some(WidgetText::new(
                    format!("{today} received today"),
                    format!("오늘 접수 {today}건"),
                )),
            })
        },
    )
}

pub(crate) fn inquiry_trend() -> Widget {
    Widget::chart(
        "inquiry-trend",
        WidgetText::new("Inquiry trend", "문의 추이"),
        |WidgetContext { db, days, .. }| async move {
            let moments: Vec<chrono::DateTime<chrono::FixedOffset>> = entries::Entity::find()
                .select_only()
                .column(entries::Column::CreatedAt)
                .filter(within(&days))
                .into_tuple()
                .all(&db)
                .await?;
            Ok(ChartData {
                subject: WidgetText::new("Inquiries", "문의"),
                unit: unit(),
                note: Some(WidgetText::new(
                    "Inquiries that were deleted or erased do not count.",
                    "지우거나 파기한 문의는 세지 않습니다.",
                )),
                days: days.count(moments),
            })
        },
    )
}
