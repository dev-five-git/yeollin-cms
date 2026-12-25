//! What administrators do with members, for the activity log.
//!
//! The log is kept for years, also of people who have left and are erased. So it knows members
//! by their ID only, which is random and tells nothing once the person is gone.

use chrono::NaiveDate;
use serde::Serialize;
use yeollin_plugin::{AuditKind, Event, ExportReason, SettingChange};

use crate::{
    finding::{LoginKind, MemberStatus},
    social::Service,
};

macro_rules! about_a_member {
    ($event:ident, $name:literal, $kind:ident) => {
        impl Event for $event {
            const NAME: &'static str = $name;
            const AUDIT: bool = true;
            const AUDIT_KIND: AuditKind = AuditKind::$kind;

            fn actor(&self) -> Option<String> {
                Some(self.actor.clone())
            }

            fn subject(&self) -> Option<String> {
                Some(self.member_id.clone())
            }
        }
    };
}

/// Someone opened everything that is known about a member.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemberViewed {
    pub(crate) actor: String,
    pub(crate) member_id: String,
}

about_a_member!(MemberViewed, "members.viewed", Personal);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemberRestricted {
    pub(crate) actor: String,
    pub(crate) member_id: String,
    /// Last day. Nothing without an end.
    pub(crate) until: Option<NaiveDate>,
}

about_a_member!(MemberRestricted, "members.restricted", Change);

/// A member is of another kind now.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemberKindChanged {
    pub(crate) actor: String,
    pub(crate) member_id: String,
    pub(crate) changes: Vec<SettingChange>,
}

about_a_member!(MemberKindChanged, "members.kind_changed", Change);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RestrictionLifted {
    pub(crate) actor: String,
    pub(crate) member_id: String,
}

about_a_member!(RestrictionLifted, "members.restriction_lifted", Change);

/// An administrator ended a membership. People who leave by themselves are no event.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MembershipEnded {
    pub(crate) actor: String,
    pub(crate) member_id: String,
    pub(crate) reason: String,
    /// Day on which the rest is deleted. Nothing if that was at once.
    pub(crate) erase_on: Option<NaiveDate>,
    /// Services that did not end the connection.
    pub(crate) still_connected: Vec<Service>,
}

about_a_member!(MembershipEnded, "members.ended", Personal);

/// Someone left who is still connected at a service, which did not answer or refused. Nobody
/// else is told when people leave by themselves.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StillConnected {
    pub(crate) member_id: String,
    pub(crate) still_connected: Vec<Service>,
}

impl Event for StillConnected {
    const NAME: &'static str = "members.still_connected";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;

    fn subject(&self) -> Option<String> {
        Some(self.member_id.clone())
    }
}

/// Someone entered other keys for a service.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ServiceSaved {
    pub(crate) actor: String,
    pub(crate) service: Service,
    pub(crate) changes: Vec<SettingChange>,
}

impl Event for ServiceSaved {
    const NAME: &'static str = "members.service_saved";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.service.name().to_string())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MembersExported {
    pub(crate) actor: String,
    pub(crate) reason: ExportReason,
    pub(crate) reason_detail: Option<String>,
    pub(crate) status: Option<MemberStatus>,
    pub(crate) login: Option<LoginKind>,
    /// Name of the kind of members.
    pub(crate) kind: Option<String>,
    /// First and last day on which they joined.
    pub(crate) from: Option<NaiveDate>,
    pub(crate) to: Option<NaiveDate>,
    /// Whether a search narrowed the members. The text itself is not kept, as people search
    /// for names and phone numbers.
    pub(crate) searched: bool,
    pub(crate) count: usize,
}

impl Event for MembersExported {
    const NAME: &'static str = "members.exported";
    const AUDIT: bool = true;
    const AUDIT_KIND: AuditKind = AuditKind::Personal;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }
}

macro_rules! about_a_name {
    ($event:ident, $name:literal) => {
        impl Event for $event {
            const NAME: &'static str = $name;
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

/// A kind of members, not a member.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KindCreated {
    pub(crate) actor: String,
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) slug: String,
}

about_a_name!(KindCreated, "members.kind_created");

/// The name, the place, or whether new members are of it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KindRevised {
    pub(crate) actor: String,
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) changes: Vec<SettingChange>,
}

about_a_name!(KindRevised, "members.kind_revised");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KindDeleted {
    pub(crate) actor: String,
    pub(crate) id: String,
    pub(crate) name: String,
}

about_a_name!(KindDeleted, "members.kind_deleted");

/// An administrator registered people from a file. The members know who did.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MembersRegistered {
    pub(crate) actor: String,
    pub(crate) count: usize,
    /// How many of them had left while they were restricted, and could not join yet.
    pub(crate) returning: usize,
}

impl Event for MembersRegistered {
    const NAME: &'static str = "members.registered";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }
}

/// Someone changed what members are asked about a policy.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DocumentChanged {
    pub(crate) actor: String,
    pub(crate) id: String,
    /// Of the policy, in the default language.
    pub(crate) name: String,
    pub(crate) changes: Vec<SettingChange>,
}

about_a_name!(DocumentChanged, "members.document_changed");
