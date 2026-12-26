//! What the events are called in the activity log.

use serde::{Deserialize, Serialize};
use vespera::Schema;

/// What someone did, or how their visit ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    // How a visit began or ended
    SignedIn,
    SignInFailed,
    SecondStepFailed,
    Locked,
    AddressRefused,
    SignedOut,
    // Personal data
    Viewed,
    Downloaded,
    // Everything else
    Created,
    Uploaded,
    Edited,
    Published,
    Unpublished,
    ReviewRequested,
    ReviewCancelled,
    Approved,
    Rejected,
    /// Changes that nobody had approved
    EditsDropped,
    Deleted,
    Restored,
    /// Deleted for good
    Purged,
    AccountCreated,
    RoleChanged,
    Renamed,
    PasswordReset,
    OtpReset,
    OtpDisabled,
    /// A mail that someone sends by hand
    Sent,
    SettingsChanged,
    /// A command on the server that lets administrators in again
    Recovered,
}

const EVENTS: &[(&str, Action)] = &[
    ("auth.signed_in", Action::SignedIn),
    ("auth.sign_in_failed", Action::SignInFailed),
    ("auth.second_step_failed", Action::SecondStepFailed),
    ("auth.sign_in_locked", Action::Locked),
    ("auth.address_refused", Action::AddressRefused),
    ("auth.signed_out", Action::SignedOut),
    ("forms.submission-viewed", Action::Viewed),
    ("forms.file-downloaded", Action::Downloaded),
    ("forms.submissions-exported", Action::Downloaded),
    ("audit-log.exported", Action::Downloaded),
    ("forms.submission-deleted", Action::Deleted),
    ("content.created", Action::Created),
    ("content.updated", Action::Edited),
    ("content.translation_saved", Action::Edited),
    ("content.old_slugs_changed", Action::Edited),
    ("content.published", Action::Published),
    ("content.unpublished", Action::Unpublished),
    ("content.deleted", Action::Deleted),
    ("content.restored", Action::Restored),
    ("media.uploaded", Action::Uploaded),
    ("media.updated", Action::Edited),
    ("media.deleted", Action::Deleted),
    ("media.restored", Action::Restored),
    ("trash.purged", Action::Purged),
    ("forms.changed", Action::Edited),
    ("forms.deleted", Action::Deleted),
    ("redirects.created", Action::Created),
    ("redirects.changed", Action::Edited),
    ("redirects.deleted", Action::Deleted),
    ("boards.created", Action::Created),
    ("boards.changed", Action::Edited),
    ("boards.deleted", Action::Deleted),
    ("boards.restored", Action::Restored),
    ("boards.post_edited", Action::Edited),
    ("boards.post_edits_dropped", Action::EditsDropped),
    ("boards.review_requested", Action::ReviewRequested),
    ("boards.review_cancelled", Action::ReviewCancelled),
    ("boards.review_approved", Action::Approved),
    ("boards.review_rejected", Action::Rejected),
    ("banners.moved", Action::Edited),
    ("banners.position_changed", Action::Edited),
    ("banners.position_created", Action::Created),
    ("banners.position_deleted", Action::Deleted),
    ("popups.moved", Action::Edited),
    ("faq.category_changed", Action::Edited),
    ("faq.category_created", Action::Created),
    ("faq.category_deleted", Action::Deleted),
    ("faq.moved", Action::Edited),
    ("policies.kind_changed", Action::Edited),
    ("policies.kind_created", Action::Created),
    ("policies.kind_deleted", Action::Deleted),
    ("policies.kind_restored", Action::Restored),
    ("policies.version_dated", Action::Edited),
    ("mail.sent_again", Action::Sent),
    ("mail.settings_changed", Action::SettingsChanged),
    ("mail.template_changed", Action::Edited),
    ("mail.tested", Action::Sent),
    ("members.viewed", Action::Viewed),
    ("members.exported", Action::Downloaded),
    ("members.restricted", Action::Edited),
    ("members.restriction_lifted", Action::Edited),
    ("members.ended", Action::Deleted),
    ("members.still_connected", Action::Deleted),
    ("members.service_saved", Action::SettingsChanged),
    ("members.registered", Action::Created),
    ("members.kind_changed", Action::Edited),
    ("members.kind_created", Action::Created),
    ("members.kind_revised", Action::Edited),
    ("members.kind_deleted", Action::Deleted),
    ("members.document_changed", Action::Edited),
    ("inquiries.viewed", Action::Viewed),
    ("inquiries.file_downloaded", Action::Downloaded),
    ("inquiries.exported", Action::Downloaded),
    ("inquiries.deleted", Action::Deleted),
    ("inquiries.state_changed", Action::Edited),
    ("inquiries.assignee_changed", Action::Edited),
    ("inquiries.answered", Action::Sent),
    ("inquiries.answered_again", Action::Sent),
    ("backup.deleted", Action::Deleted),
    ("backup.downloaded", Action::Downloaded),
    ("backup.made", Action::Created),
    ("backup.restored", Action::Restored),
    ("backup.schedule_changed", Action::SettingsChanged),
    ("disposal.erased", Action::Deleted),
    ("disposal.period_changed", Action::SettingsChanged),
    ("webhooks.created", Action::Created),
    ("webhooks.updated", Action::Edited),
    ("webhooks.deleted", Action::Deleted),
    ("auth.user.created", Action::AccountCreated),
    ("auth.user.deleted", Action::Deleted),
    ("auth.user.role_changed", Action::RoleChanged),
    ("auth.user.renamed", Action::Renamed),
    ("auth.password.reset", Action::PasswordReset),
    ("auth.otp.reset", Action::OtpReset),
    ("auth.otp.disabled", Action::OtpDisabled),
    ("auth.security.changed", Action::SettingsChanged),
    ("settings.changed", Action::SettingsChanged),
    ("auth.admin.recovered", Action::Recovered),
    ("auth.address_limit.turned_off", Action::Recovered),
];

/// How the names of events end that the list above does not know, as those of plugins from
/// elsewhere. In `docs/plugin-authoring.md` for whoever writes one.
const LAST_WORDS: &[(&str, Action)] = &[
    ("viewed", Action::Viewed),
    ("downloaded", Action::Downloaded),
    ("exported", Action::Downloaded),
    ("created", Action::Created),
    ("uploaded", Action::Uploaded),
    ("updated", Action::Edited),
    ("edited", Action::Edited),
    ("changed", Action::Edited),
    ("published", Action::Published),
    ("unpublished", Action::Unpublished),
    ("approved", Action::Approved),
    ("rejected", Action::Rejected),
    ("deleted", Action::Deleted),
    ("restored", Action::Restored),
    ("purged", Action::Purged),
    ("sent", Action::Sent),
];

fn find(actions: &[(&str, Action)], name: &str) -> Option<Action> {
    actions.iter().find(|(known, _)| *known == name).map(|(_, action)| *action)
}

impl Action {
    /// `None` for events that end in no word that is known.
    pub fn of(event: &str) -> Option<Self> {
        find(EVENTS, event).or_else(|| {
            let (_, last) = event.rsplit_once(['.', '_', '-'])?;
            find(LAST_WORDS, last)
        })
    }

    /// The names of its events. `kept` are those on record, for the ones of other plugins.
    pub fn events(self, kept: Vec<String>) -> Vec<String> {
        let known = EVENTS.iter().map(|(name, _)| (*name).to_string());
        let mut names: Vec<_> =
            known.chain(kept).filter(|name| Self::of(name) == Some(self)).collect();
        names.sort_unstable();
        names.dedup();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_of_other_plugins_are_told_by_their_last_word() {
        for (event, action) in [
            ("reports.viewed", Some(Action::Viewed)),
            ("reports.list-exported", Some(Action::Downloaded)),
            ("memo.created", Some(Action::Created)),
            ("memo.updated", Some(Action::Edited)),
            ("memo.old_ones_deleted", Some(Action::Deleted)),
            // Only a whole word counts
            ("reports.reviewed", None),
            ("reports.sender_suspended", None),
            ("viewed", None),
        ] {
            assert_eq!(Action::of(event), action, "{event}");
        }
    }

    #[test]
    fn an_action_has_the_events_on_record_as_well() {
        let kept = ["reports.viewed", "members.viewed", "memo.created"].map(String::from);
        let names = Action::Viewed.events(kept.to_vec());
        // Not all of them, as every new plugin may add one
        for (event, times) in [
            ("forms.submission-viewed", 1),
            ("members.viewed", 1),
            ("reports.viewed", 1),
            ("memo.created", 0),
        ] {
            assert_eq!(names.iter().filter(|name| *name == event).count(), times, "{event}");
        }
    }

    #[test]
    fn the_list_goes_before_the_last_word() {
        assert_eq!(Action::of("mail.settings_changed"), Some(Action::SettingsChanged));
        assert_eq!(Action::of("auth.user.created"), Some(Action::AccountCreated));
    }
}
