//! What the activity log keeps of mails. Neither the password nor a whole address of
//! someone who gets mails is written down.

use serde::Serialize;
use yeollin_plugin::{Event, SettingChange, WidgetText};

use crate::{models::servers, smtp::Reason};

/// Everything about the server that may be written down.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings<'a> {
    from_name: &'a str,
    from_address: &'a str,
    reply_to: &'a str,
    admin_url: &'a str,
    host: &'a str,
    port: i32,
    security: &'a str,
    username: &'a str,
}

impl<'a> From<&'a servers::Model> for Settings<'a> {
    fn from(server: &'a servers::Model) -> Self {
        Self {
            from_name: &server.from_name,
            from_address: &server.from_address,
            reply_to: &server.reply_to,
            admin_url: &server.admin_url,
            host: &server.host,
            port: server.port,
            security: &server.security,
            username: &server.username,
        }
    }
}

/// What a save changed. Of the password only that there is another one.
pub(crate) fn changes_of(
    before: Option<&servers::Model>,
    after: &servers::Model,
) -> serde_json::Result<Vec<SettingChange>> {
    let old = match before {
        Some(before) => serde_json::to_value(Settings::from(before))?,
        None => serde_json::json!({}),
    };
    let mut changes = SettingChange::all(&old, &serde_json::to_value(Settings::from(after))?);
    if before.map_or("", |before| before.password.as_str()) != after.password {
        changes.push(SettingChange {
            key: "password".to_string(),
            before: serde_json::Value::Null,
            after: serde_json::Value::Null,
        });
    }
    Ok(changes)
}

macro_rules! audited {
    ($type_name:ident = $event:literal, |$this:ident| $subject:expr, { $($(#[$meta:meta])* $field:ident: $type:ty),* }) => {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        pub(crate) struct $type_name {
            pub(crate) actor: String,
            $($(#[$meta])* pub(crate) $field: $type,)*
        }

        impl Event for $type_name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;

            fn actor(&self) -> Option<String> {
                Some(self.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                let $this = self;
                $subject
            }
        }
    };
}

audited!(SettingsChanged = "mail.settings_changed", |_event| None, { changes: Vec<SettingChange> });
audited!(TemplateChanged = "mail.template_changed", |event| Some(event.title.ko.clone()), {
    /// As its plugin calls it.
    template: String,
    title: WidgetText,
    locale: String
});
audited!(Tested = "mail.tested", |event| Some(event.recipient.clone()), {
    /// Only in part.
    recipient: String,
    /// Nothing if someone tried the settings.
    title: Option<WidgetText>,
    /// Nothing if the server took it.
    reason: Option<Reason>
});
audited!(SentAgain = "mail.sent_again", |event| Some(event.recipient.clone()), {
    /// Only in part.
    recipient: String,
    template: String,
    title: Option<WidgetText>
});
