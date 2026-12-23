//! What this plugin offers for the dashboard.

use yeollin_plugin::{
    count_content, ContentStatus, DatabaseConnection, NumberData, Widget, WidgetText,
};

pub(crate) fn draft_pages() -> Widget {
    Widget::number(
        "draft-pages",
        WidgetText::new("Draft pages", "초안 페이지"),
        "/content/pages?status=draft",
        |db: DatabaseConnection, _today| async move {
            Ok(NumberData {
                value: count_content(&db, "pages", ContentStatus::Draft).await? as f64,
                unit: WidgetText::new("pages", "건"),
                note: None,
            })
        },
    )
}
