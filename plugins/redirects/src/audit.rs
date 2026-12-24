//! Changes of rules that the activity log keeps.

use serde::Serialize;
use yeollin_plugin::{serde_json, Event, SettingChange};

use crate::models::rule;

/// Everything about a rule that someone can choose.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Configured {
    source_path: String,
    destination_path: String,
    enabled: bool,
}

impl From<&rule::Model> for Configured {
    fn from(model: &rule::Model) -> Self {
        Self {
            source_path: model.source_path.clone(),
            destination_path: model.destination_path.clone(),
            enabled: model.enabled,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct RedirectCreated {
    pub(crate) actor: String,
    #[serde(flatten)]
    pub(crate) redirect: Configured,
}

#[derive(Serialize)]
pub(crate) struct RedirectDeleted {
    pub(crate) actor: String,
    #[serde(flatten)]
    pub(crate) redirect: Configured,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RedirectChanged {
    actor: String,
    /// The one it has now.
    source_path: String,
    changes: Vec<SettingChange>,
}

impl RedirectChanged {
    /// What a save changed, or `None` if everything stayed as it was.
    pub(crate) fn between(
        actor: String,
        before: &rule::Model,
        after: &rule::Model,
    ) -> serde_json::Result<Option<Self>> {
        let [old, new] = [before, after].map(|model| serde_json::to_value(Configured::from(model)));
        let changes = SettingChange::all(&old?, &new?);
        Ok((!changes.is_empty()).then(|| Self {
            actor,
            source_path: after.source_path.clone(),
            changes,
        }))
    }
}

macro_rules! audited {
    ($type_name:ident = $event:literal, |$this:ident| $source:expr) => {
        impl Event for $type_name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;

            fn actor(&self) -> Option<String> {
                Some(self.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                let $this = self;
                Some($source.clone())
            }
        }
    };
}

audited!(RedirectCreated = "redirects.created", |event| event.redirect.source_path);
audited!(RedirectChanged = "redirects.changed", |event| event.source_path);
audited!(RedirectDeleted = "redirects.deleted", |event| event.redirect.source_path);
