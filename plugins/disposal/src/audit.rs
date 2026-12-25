//! What the activity log keeps of the work of administrators here. Never whose data it was.

use serde::Serialize;
use yeollin_plugin::{AuditKind, Event, WidgetText};

/// Someone erased personal data before its day.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DataDisposed {
    pub(crate) actor: String,
    pub(crate) kind: String,
    /// What it was called then.
    pub(crate) title: WidgetText,
    pub(crate) items: u32,
    /// `request`, `unneeded`, or `other`.
    pub(crate) reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) detail: Option<String>,
}

impl Event for DataDisposed {
    const NAME: &'static str = "disposal.erased";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }
}

/// Someone chose how long a kind of data stays. In months, or nothing if it stays until
/// someone erases it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PeriodChanged {
    pub(crate) actor: String,
    pub(crate) kind: String,
    /// What it was called then.
    pub(crate) title: WidgetText,
    pub(crate) before: Option<i32>,
    pub(crate) after: Option<i32>,
}

impl Event for PeriodChanged {
    const NAME: &'static str = "disposal.period_changed";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }
}
