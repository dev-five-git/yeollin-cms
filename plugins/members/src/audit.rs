//! What administrators do with members, for the activity log.

use serde::Serialize;
use yeollin_plugin::{Event, SettingChange};

/// Someone changed what members are asked about a policy.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DocumentChanged {
    pub(crate) actor: String,
    pub(crate) id: String,
    /// Of the policy, in the default language.
    pub(crate) name: String,
    pub(crate) changes: Vec<SettingChange>,
}

impl Event for DocumentChanged {
    const NAME: &'static str = "members.document_changed";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.name.clone())
    }
}
