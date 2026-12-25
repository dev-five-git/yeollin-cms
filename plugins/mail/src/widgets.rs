//! What this plugin offers for the dashboard.

use sea_orm::{EntityTrait, PaginatorTrait, QueryFilter};
use site::Clock;
use yeollin_plugin::{NumberData, Widget, WidgetContext, WidgetText};

use crate::{
    message::MailStatus,
    models::messages,
    routes::messages::{within, Found},
};

/// As many days as someone has to send a mail again.
const DAYS: u64 = 7;

pub(crate) fn failed_mails() -> Widget {
    Widget::number(
        "failed-mails",
        WidgetText::new("Mails not sent", "보내지 못한 메일"),
        "/mail/history?status=failed&days=7",
        |WidgetContext { db, .. }| async move {
            let clock = Clock::read(&db).await.map_err(|error| anyhow::anyhow!("{error:?}"))?;
            // The same as in the list that it leads to.
            let found = Found { status: Some(MailStatus::Failed), recipient: None };
            let count = messages::Entity::find()
                .filter(within(&clock, DAYS))
                .filter(found.condition())
                .count(&db)
                .await?;
            Ok(NumberData {
                value: count as f64,
                unit: WidgetText::new(if count == 1 { "mail" } else { "mails" }, "건"),
                note: Some(WidgetText::new("Last 7 days", "최근 7일")),
            })
        },
    )
    .admin_only()
}
