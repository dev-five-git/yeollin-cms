//! What happens to categories and to the order of questions, for the activity log. The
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

audited!(CategoryCreated = "faq.category_created" {});
audited!(CategoryChanged = "faq.category_changed" { changes: Vec<SettingChange> });
// How many questions have no category since then.
audited!(CategoryDeleted = "faq.category_deleted" { questions: usize });
// Nothing for questions without a category.
audited!(QuestionMoved = "faq.moved" { category: Option<String>, changes: Vec<SettingChange> });
