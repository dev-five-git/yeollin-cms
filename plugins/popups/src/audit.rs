//! What happens to the order of popups, for the activity log. The rest is content.

use serde::Serialize;
use yeollin_plugin::{Event, SettingChange};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PopupMoved {
    pub actor: String,
    pub id: String,
    /// As it is called now.
    pub name: String,
    pub changes: Vec<SettingChange>,
}

impl Event for PopupMoved {
    const NAME: &'static str = "popups.moved";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.name.clone())
    }
}
