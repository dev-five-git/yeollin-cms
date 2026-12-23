//! Account changes that the audit log keeps.

use serde::Serialize;
use yeollin_plugin::Event;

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
