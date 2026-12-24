//! What happens to positions and to the order of banners, for the activity log. The rest
//! is content.

use serde::Serialize;
use yeollin_plugin::{Event, SettingChange};

macro_rules! audited {
    ($type_name:ident = $event:literal { $($field:ident: $type:ty),* }) => {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        pub(crate) struct $type_name {
            pub(crate) actor: String,
            pub(crate) id: String,
            /// As it is called now.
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

audited!(PositionCreated = "banners.position_created" { slug: String });
audited!(PositionChanged = "banners.position_changed" { changes: Vec<SettingChange> });
audited!(PositionDeleted = "banners.position_deleted" { slug: String });
audited!(BannerMoved = "banners.moved" { position: String, changes: Vec<SettingChange> });

/// A place in a list, which people count from one.
pub(crate) fn moved(from: usize, to: usize) -> Vec<SettingChange> {
    vec![SettingChange {
        key: "place".to_string(),
        before: (from + 1).into(),
        after: (to + 1).into(),
    }]
}
