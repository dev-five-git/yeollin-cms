//! What this plugin offers for the dashboard.

use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QuerySelect};
use yeollin_plugin::{ChartData, Widget, WidgetContext, WidgetText};

use crate::models::accounts;

/// Members by the day on which they joined, also those that an administrator has registered.
///
/// Whoever has left does not count, even while the site still keeps them. The numbers would
/// mean something else on sites that erase them at once otherwise.
pub(crate) fn sign_up_trend() -> Widget {
    Widget::chart(
        "sign-up-trend",
        WidgetText::new("Sign-up trend", "가입 추이"),
        |WidgetContext { db, days, .. }| async move {
            let moments: Vec<chrono::DateTime<chrono::FixedOffset>> = accounts::Entity::find()
                .select_only()
                .column(accounts::Column::JoinedAt)
                .filter(accounts::Column::LeftAt.is_null())
                .filter(accounts::Column::JoinedAt.gte(days.since()))
                .filter(accounts::Column::JoinedAt.lt(days.until()))
                .into_tuple()
                .all(&db)
                .await?;
            Ok(ChartData {
                subject: WidgetText::new("Sign-ups", "가입"),
                unit: WidgetText::new("members", "명"),
                note: Some(WidgetText::new(
                    "Members who left do not count.",
                    "탈퇴한 회원은 세지 않습니다.",
                )),
                days: days.count(moments),
            })
        },
    )
}
