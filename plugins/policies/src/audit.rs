//! What happens to kinds of policies and to the days of versions, for the activity log. The
//! rest is content.

use serde::Serialize;
use yeollin_plugin::{Event, SettingChange};

macro_rules! audited {
    ($type_name:ident = $event:literal { $($field:ident: $type:ty),* }) => {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        pub(crate) struct $type_name {
            pub(crate) actor: String,
            pub(crate) id: String,
            /// As it is called now, in the default language.
            pub(crate) name: String,
            $(pub(crate) $field: $type,)*
        }

        impl Event for $type_name {
            const NAME: &'static str = $event;
            const AUDIT: bool = true;

            fn actor(&self) -> Option<String> {
                Some(self.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                Some(self.name.clone())
            }
        }
    };
}

audited!(KindCreated = "policies.kind_created" {});
audited!(KindChanged = "policies.kind_changed" { changes: Vec<SettingChange> });
audited!(KindDeleted = "policies.kind_deleted" {});
audited!(KindRestored = "policies.kind_restored" {});
// Of a version. Nothing instead of a day while someone is writing it.
audited!(VersionDated = "policies.version_dated" { changes: Vec<SettingChange> });
