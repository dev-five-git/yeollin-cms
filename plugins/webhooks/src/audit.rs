//! Changes of webhooks that the activity log keeps.
//!
//! They send what happens on the site to somewhere else, so it must be known who
//! chose where to. Neither the secret nor the whole address is written down: with
//! the address of a messenger, anyone can post to the channel behind it.

use reqwest::Url;
use serde::Serialize;
use yeollin_plugin::{serde_json, Event, SettingChange};

use crate::models::endpoints;

/// Letters at the end of an address that tell it from others of the same host.
const TAIL_CHARS: usize = 4;

/// Everything about a webhook that may be written down.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Configured {
    name: String,
    /// Shortened by [`short_address`].
    url: String,
    event_names: serde_json::Value,
    allow_private_networks: bool,
    timeout_seconds: i32,
    enabled: bool,
}

impl From<&endpoints::Model> for Configured {
    fn from(model: &endpoints::Model) -> Self {
        Self {
            name: model.name.clone(),
            url: short_address(&model.url),
            event_names: model.event_names.clone(),
            allow_private_networks: model.allow_private_networks,
            timeout_seconds: model.timeout_seconds,
            enabled: model.enabled,
        }
    }
}

/// The host and the last letters, such as `hooks.example.com/…a1b2`.
///
/// Only the host if so little follows that the end would give away most of it.
pub(crate) fn short_address(address: &str) -> String {
    let Ok(url) = Url::parse(address) else {
        return "…".to_string();
    };
    let host = url.host_str().unwrap_or_default();
    let host = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };
    let query = url.query().map(|query| format!("?{query}")).unwrap_or_default();
    let rest = format!("{}{query}", url.path().trim_start_matches('/'));
    if rest.is_empty() {
        host
    } else if rest.len() < 2 * TAIL_CHARS {
        format!("{host}/…")
    } else {
        // A parsed address has only ASCII letters.
        format!("{host}/…{}", &rest[rest.len() - TAIL_CHARS..])
    }
}

#[derive(Serialize)]
pub(crate) struct WebhookCreated {
    pub(crate) actor: String,
    pub(crate) webhook: Configured,
}

#[derive(Serialize)]
pub(crate) struct WebhookDeleted {
    pub(crate) actor: String,
    pub(crate) webhook: Configured,
}

#[derive(Serialize)]
pub(crate) struct WebhookUpdated {
    pub(crate) actor: String,
    /// The one it has now.
    pub(crate) name: String,
    pub(crate) changes: Vec<SettingChange>,
}

impl WebhookUpdated {
    /// What a save changed, or `None` if everything stayed as it was.
    pub(crate) fn between(
        actor: String,
        before: &endpoints::Model,
        after: &endpoints::Model,
    ) -> serde_json::Result<Option<Self>> {
        let [old, new] = [before, after].map(|model| serde_json::to_value(Configured::from(model)));
        let mut changes = SettingChange::all(&old?, &new?);
        // Only that there is another one, without what it was or is.
        let mut hidden = |key: &str| {
            changes.push(SettingChange {
                key: key.to_string(),
                before: serde_json::Value::Null,
                after: serde_json::Value::Null,
            });
        };
        if before.url != after.url && short_address(&before.url) == short_address(&after.url) {
            hidden("url");
        }
        if before.secret != after.secret {
            hidden("secret");
        }
        Ok((!changes.is_empty()).then(|| Self {
            actor,
            name: after.name.clone(),
            changes,
        }))
    }
}

macro_rules! audited {
    ($type_name:ident = $event:literal, |$this:ident| $name:expr) => {
        impl Event for $type_name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;

            fn actor(&self) -> Option<String> {
                Some(self.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                let $this = self;
                Some($name.clone())
            }
        }
    };
}

audited!(WebhookCreated = "webhooks.created", |event| event.webhook.name);
audited!(WebhookUpdated = "webhooks.updated", |event| event.name);
audited!(WebhookDeleted = "webhooks.deleted", |event| event.webhook.name);

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::messenger(
        "https://hooks.slack.com/services/T000/B000/XXXXa1b2",
        "hooks.slack.com/…a1b2"
    )]
    #[case::token_in_the_query("https://example.com/hook?token=secret-9f3c", "example.com/…9f3c")]
    #[case::port("http://127.0.0.1:8080/hook/receiver", "127.0.0.1:8080/…iver")]
    #[case::so_short_that_the_end_is_most_of_it("https://example.com/a1b2c3", "example.com/…")]
    #[case::only_a_host("https://example.com", "example.com")]
    #[case::other_letters("https://example.com/알림/메신저/받기", "example.com/…8%B0")]
    #[case::not_an_address("nonsense", "…")]
    fn an_address_is_shortened(#[case] address: &str, #[case] expected: &str) {
        assert_eq!(short_address(address), expected);
    }

    #[test]
    fn what_may_not_be_read_only_tells_that_it_changed() {
        let webhook = |url: &str, secret: &str| {
            let now = chrono::Utc::now().into();
            endpoints::Model {
                id: "1".to_string(),
                name: "알림 메신저".to_string(),
                url: url.to_string(),
                secret: secret.to_string(),
                event_names: serde_json::json!(["forms.submitted"]),
                allow_private_networks: false,
                timeout_seconds: 5,
                enabled: true,
                created_at: now,
                updated_at: now,
            }
        };
        let old = webhook("https://example.com/services/one/a1b2", "old");
        let new = webhook("https://example.com/services/two/a1b2", "new");
        let changed = |after| WebhookUpdated::between("haneul".to_string(), &old, after).unwrap();
        assert!(changed(&old).is_none());
        let updated = changed(&new).unwrap();
        let told: Vec<_> = updated
            .changes
            .iter()
            .map(|change| (change.key.as_str(), &change.before, &change.after))
            .collect();
        let nothing = &serde_json::Value::Null;
        assert_eq!(told, [("url", nothing, nothing), ("secret", nothing, nothing)]);
    }
}
