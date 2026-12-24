//! Account changes that the audit log keeps.

use serde::Serialize;
use yeollin_plugin::Event;

use crate::security::SecuritySettings;

macro_rules! audited {
    ($name:ident = $event:literal { $($field:ident),+ }) => {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        pub(crate) struct $name {
            $(pub(crate) $field: String),+
        }

        impl Event for $name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;
        }
    };
}

audited!(UserCreated = "auth.user.created" { username, role, by });
audited!(UserDeleted = "auth.user.deleted" { username, by });
audited!(RoleChanged = "auth.user.role_changed" { username, from, to, by });
audited!(PasswordReset = "auth.password.reset" { username, by });
audited!(OtpDisabled = "auth.otp.disabled" { username });
audited!(OtpReset = "auth.otp.reset" { username, by });
audited!(AdminRecovered = "auth.admin.recovered" { username });

/// Someone gave themselves another name.
#[derive(Serialize)]
pub(crate) struct UserRenamed {
    pub(crate) username: String,
    /// Null for accounts from before names were asked for.
    pub(crate) from: Option<String>,
    pub(crate) to: String,
}

impl Event for UserRenamed {
    const NAME: &'static str = "auth.user.renamed";
    const AUDIT: bool = true;
}

/// Someone changed where, how often, and for how long people may sign in.
#[derive(Serialize)]
pub(crate) struct SecurityChanged {
    pub(crate) by: String,
    pub(crate) before: SecuritySettings,
    pub(crate) after: SecuritySettings,
}

impl Event for SecurityChanged {
    const NAME: &'static str = "auth.security.changed";
    const AUDIT: bool = true;
}

/// The server command opened the admin to every address.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddressLimitTurnedOff {
    /// How many are in the list, which is kept.
    pub(crate) allowed_addresses: usize,
}

impl Event for AddressLimitTurnedOff {
    const NAME: &'static str = "auth.address_limit.turned_off";
    const AUDIT: bool = true;
}
