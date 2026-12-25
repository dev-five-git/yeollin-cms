//! What administrators do with inquiries, for the activity log.
//!
//! The log is kept for years, also of inquiries that are erased. So it only knows their
//! numbers, and neither who asked nor what.

use serde::Serialize;
use yeollin_plugin::Event;

use crate::state::InquiryState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StateChanged {
    pub(crate) actor: String,
    pub(crate) number: i32,
    pub(crate) from: InquiryState,
    pub(crate) to: InquiryState,
}

impl Event for StateChanged {
    const NAME: &'static str = "inquiries.state_changed";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.number.to_string())
    }
}
