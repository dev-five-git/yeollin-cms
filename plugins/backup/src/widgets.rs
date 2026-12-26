//! What this plugin offers for the dashboard.

use site::Clock;
use yeollin_plugin::{NumberData, Widget, WidgetContext, WidgetText};

use crate::settings::BackupSettings;

pub(crate) fn failed_backups() -> Widget {
    Widget::number(
        "failed-backups",
        WidgetText::new("Failed automatic backups", "실패한 자동 백업"),
        "/backup",
        |WidgetContext { db, backups, .. }| async move {
            let failed = |error| anyhow::anyhow!("{error:?}");
            let record = match backups {
                Some(site) => site.backups.record().await?,
                None => Default::default(),
            };
            let settings = BackupSettings::read(&db).await.map_err(failed)?;
            let count = if settings.automatic { record.failures } else { 0 };
            let last = match record.succeeded {
                Some(last) => {
                    let day = Clock::read(&db).await.map_err(failed)?.day_of(last.at);
                    let day = day.format("%m-%d");
                    WidgetText::new(format!("Last success {day}"), format!("마지막 성공 {day}"))
                }
                None => WidgetText::new("No success yet", "마지막 성공 없음"),
            };
            Ok(NumberData {
                value: f64::from(count),
                unit: WidgetText::new(if count == 1 { "time" } else { "times" }, "번"),
                note: Some(last),
            })
        },
    )
    .admin_only()
}
