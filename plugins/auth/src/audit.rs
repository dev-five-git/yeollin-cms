//! Sign-ins and account changes that the audit log keeps.

use serde::Serialize;
use yeollin_plugin::{AuditKind, Event};

use crate::security::SecuritySettings;

macro_rules! audited {
    ($name:ident = $event:literal { $($field:ident),+ } by $by:ident) => {
        audited!(@type $name { $($field),+ });
        audited!(@event $name = $event, |event| Some(event.$by.clone()));
    };
    ($name:ident = $event:literal { $($field:ident),+ } by the server) => {
        audited!(@type $name { $($field),+ });
        audited!(@event $name = $event, |_event| None);
    };
    (@type $name:ident { $($field:ident),+ }) => {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        pub(crate) struct $name {
            $(pub(crate) $field: String),+
        }
    };
    (@event $name:ident = $event:literal, |$this:ident| $actor:expr) => {
        impl Event for $name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;

            fn actor(&self) -> Option<String> {
                let $this = self;
                $actor
            }

            fn subject(&self) -> Option<String> {
                Some(self.username.clone())
            }
        }
    };
}

audited!(UserCreated = "auth.user.created" { username, role, by } by by);
audited!(UserDeleted = "auth.user.deleted" { username, by } by by);
audited!(RoleChanged = "auth.user.role_changed" { username, from, to, by } by by);
audited!(PasswordReset = "auth.password.reset" { username, by } by by);
audited!(OtpDisabled = "auth.otp.disabled" { username } by username);
audited!(OtpReset = "auth.otp.reset" { username, by } by by);
audited!(AdminRecovered = "auth.admin.recovered" { username } by the server);

macro_rules! access {
    ($name:ident = $event:literal) => {
        #[derive(Serialize)]
        pub(crate) struct $name(pub(crate) Visit);

        impl Event for $name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;
            const AUDIT_KIND: AuditKind = AuditKind::Access;

            fn actor(&self) -> Option<String> {
                self.0.username.clone()
            }
        }
    };
}

/// Who came and with what. The address is kept with every record.
#[derive(Serialize)]
pub(crate) struct Visit {
    /// Null if there is no such account. What was typed instead is not kept, as
    /// people type their password there by mistake.
    pub(crate) username: Option<String>,
    /// Such as `Chrome · Windows`.
    pub(crate) browser: Option<String>,
}

access!(SignedIn = "auth.signed_in");
access!(SignInFailed = "auth.sign_in_failed");
access!(SecondStepFailed = "auth.second_step_failed");
access!(SignInLocked = "auth.sign_in_locked");
access!(AddressRefused = "auth.address_refused");
access!(SignedOut = "auth.signed_out");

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

    fn actor(&self) -> Option<String> {
        Some(self.username.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.username.clone())
    }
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

    fn actor(&self) -> Option<String> {
        Some(self.by.clone())
    }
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
