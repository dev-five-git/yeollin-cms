//! What administrators do with inquiries, for the activity log.
//!
//! The log is kept for years, also of inquiries that are erased. So it only knows their
//! numbers, and neither who asked nor what.

use chrono::NaiveDate;
use serde::Serialize;
use yeollin_plugin::{AuditKind, Event, ExportReason};

use crate::state::InquiryState;

macro_rules! about_an_inquiry {
    ($event:ident, $name:literal, $kind:ident) => {
        impl Event for $event {
            const NAME: &'static str = $name;
            const AUDIT: bool = true;
            const AUDIT_KIND: AuditKind = AuditKind::$kind;

            fn actor(&self) -> Option<String> {
                Some(self.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                Some(self.number.to_string())
            }
        }
    };
}

/// Someone opened everything that is known about an inquiry.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InquiryViewed {
    pub(crate) actor: String,
    pub(crate) number: i32,
}

about_an_inquiry!(InquiryViewed, "inquiries.viewed", Personal);

/// Without the name of the file, as people name files after themselves.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileDownloaded {
    pub(crate) actor: String,
    pub(crate) number: i32,
}

about_an_inquiry!(FileDownloaded, "inquiries.file_downloaded", Personal);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InquiryDeleted {
    pub(crate) actor: String,
    pub(crate) number: i32,
}

about_an_inquiry!(InquiryDeleted, "inquiries.deleted", Personal);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StateChanged {
    pub(crate) actor: String,
    pub(crate) number: i32,
    pub(crate) from: InquiryState,
    pub(crate) to: InquiryState,
}

about_an_inquiry!(StateChanged, "inquiries.state_changed", Change);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InquiriesExported {
    pub(crate) actor: String,
    pub(crate) reason: ExportReason,
    pub(crate) reason_detail: Option<String>,
    pub(crate) state: Option<InquiryState>,
    pub(crate) assignee: Option<String>,
    pub(crate) unassigned: bool,
    /// If they are all of one member.
    pub(crate) member_id: Option<String>,
    /// First and last day on which they came in.
    pub(crate) from: Option<NaiveDate>,
    pub(crate) to: Option<NaiveDate>,
    /// Whether a search narrowed them. The text itself is not kept, as people search for names.
    pub(crate) searched: bool,
    pub(crate) count: usize,
}

impl Event for InquiriesExported {
    const NAME: &'static str = "inquiries.exported";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }
}

/// Someone sent an answer. What it says is not here.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReplySent {
    pub(crate) actor: String,
    pub(crate) number: i32,
}

about_an_inquiry!(ReplySent, "inquiries.answered", Change);

/// The mail with it had failed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReplySentAgain {
    pub(crate) actor: String,
    pub(crate) number: i32,
}

about_an_inquiry!(ReplySentAgain, "inquiries.answered_again", Change);

/// Someone else looks after it now, or nobody.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssigneeChanged {
    pub(crate) actor: String,
    pub(crate) number: i32,
    pub(crate) from: Option<String>,
    pub(crate) to: Option<String>,
}

about_an_inquiry!(AssigneeChanged, "inquiries.assignee_changed", Change);
