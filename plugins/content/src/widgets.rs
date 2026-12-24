//! What this plugin offers for the dashboard.

use yeollin_plugin::{
    count_content, ContentStatus, NumberData, Widget, WidgetContext, WidgetText,
};

pub(crate) fn draft_pages() -> Widget {
    Widget::number(
        "draft-pages",
        WidgetText::new("Draft pages", "초안 페이지"),
        "/content/pages?status=draft",
        |context: WidgetContext| async move {
            Ok(NumberData {
                value: count_content(&context.db, "pages", ContentStatus::Draft).await? as f64,
                unit: WidgetText::new("pages", "건"),
                note: None,
            })
        },
    )
}
