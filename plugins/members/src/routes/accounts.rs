//! Members, for administrators and standard administrators.

use std::collections::BTreeMap;

use axum::{extract::Path, Extension, Json};
use chrono::{DateTime, FixedOffset, NaiveDate};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::Images, Authorize, CurrentUser, EventBus, ExportReason, Mailer, PluginError,
    PluginResult, Seal,
};

use crate::{
    audit::{MemberViewed, MembersExported, MembershipEnded},
    connections::Connections,
    consent::{all_documents, Said},
    digest::Digester,
    finding::{find_member, rows, MemberConditions, MemberRow},
    joining::problem,
    leaving::{last_day, leave, Leaving, Traces},
    models::{accounts, consents, kinds, logins, notes, restrictions},
    rules,
    settings::{MemberSettings, Usernames},
    social::Service,
};

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;
/// Letters of a reason.
pub(super) const MAX_REASON_CHARS: usize = 200;

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchMembersRequest {
    pub conditions: Option<MemberConditions>,
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberKind {
    pub id: String,
    /// What sites know it by.
    pub slug: String,
    pub name: String,
}

impl From<kinds::Model> for MemberKind {
    fn from(own: kinds::Model) -> Self {
        Self { id: own.id, slug: own.slug, name: own.name }
    }
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SearchMembersResponse {
    /// The latest first.
    pub members: Vec<MemberRow>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    /// Whether parts of names, emails, and phone numbers are hidden.
    pub masked: bool,
    /// Whether there is anyone at all, whatever the request asks for.
    pub any: bool,
    /// Whether anyone has left who is not erased yet.
    pub any_left: bool,
    /// What members sign in with.
    pub usernames: Usernames,
    /// Whether people can sign in with other services, or do.
    pub services: bool,
    /// In the order of the settings.
    pub kinds: Vec<MemberKind>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportMembersRequest {
    pub conditions: Option<MemberConditions>,
    pub reason: ExportReason,
    pub reason_detail: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ExportMembersResponse {
    /// Nothing is hidden.
    pub members: Vec<MemberRow>,
    pub usernames: Usernames,
    /// Whether people can sign in with other services, or do.
    pub services: bool,
    pub kinds: Vec<MemberKind>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberLogin {
    /// Such as `kakao`.
    pub provider: String,
    pub connected_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum RestrictionStatus {
    /// The person cannot sign in now.
    Current,
    /// Someone ended it early.
    Lifted,
    Over,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberRestriction {
    pub reason: String,
    pub status: RestrictionStatus,
    pub from: NaiveDate,
    /// Last day, or the day on which someone ended it. Nothing without an end.
    pub until: Option<NaiveDate>,
    /// Username.
    pub created_by: String,
    pub lifted_by: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberConsent {
    /// Of the policy, by language.
    pub names: BTreeMap<String, String>,
    pub version: i32,
    /// `agreed`, `refused`, or `withdrawn`.
    pub decision: String,
    pub decided_at: String,
}

/// A policy that the member has to agree to when signing in the next time.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MissingConsent {
    /// By language.
    pub names: BTreeMap<String, String>,
    pub version: i32,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberNote {
    pub id: i64,
    /// Username.
    pub author: String,
    pub text: String,
    pub created_at: String,
    pub edited_at: Option<String>,
}

impl From<notes::Model> for MemberNote {
    fn from(own: notes::Model) -> Self {
        Self {
            id: own.id,
            author: own.author,
            text: own.text,
            created_at: own.created_at.to_rfc3339(),
            edited_at: own.edited_at.map(|time| time.to_rfc3339()),
        }
    }
}

/// How someone left.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberLeft {
    pub at: String,
    /// Username of the administrator. Nothing if the person did it, or if nobody knows who did.
    pub by: Option<String>,
    /// Whether it was an administrator
    pub by_admin: bool,
    pub reason: Option<String>,
}

/// What ending the membership today would mean.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LeavingPlan {
    /// Day on which everything about the person is deleted. Nothing if that is at once.
    pub erase_on: Option<NaiveDate>,
    /// Last day on which the person cannot join again. Only for those who are restricted.
    pub barred_until: Option<NaiveDate>,
}

/// Everything that is known about a member.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberDetail {
    pub member: MemberRow,
    pub kind: MemberKind,
    /// When the person said to be 14 or older. Nothing if nobody has asked yet.
    pub age_checked_at: Option<String>,
    /// Whether an administrator entered the person, who did not join alone.
    pub registered: bool,
    pub logins: Vec<MemberLogin>,
    /// The latest first.
    pub consents: Vec<MemberConsent>,
    pub missing_consents: Vec<MissingConsent>,
    /// The latest first.
    pub restrictions: Vec<MemberRestriction>,
    /// The oldest first.
    pub notes: Vec<MemberNote>,
    pub left: Option<MemberLeft>,
    /// Only for administrators, and as long as the person is a member.
    pub leaving: Option<LeavingPlan>,
    /// Every kind of the site, in the order of the settings.
    pub kinds: Vec<MemberKind>,
    /// Names of administrators by username, of those who have one.
    pub people: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct EndMembershipRequest {
    /// The activity log keeps it, so it should not say who the person is.
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct EndMembershipResponse {
    /// Day on which everything about the person is deleted. Nothing if it is already.
    pub erase_on: Option<NaiveDate>,
    /// Services that did not end the connection. The person can do that in the settings of the
    /// account there.
    pub still_connected: Vec<Service>,
}

/// Also after the last service is off, as long as someone signs in with one.
async fn has_services(db: &impl ConnectionTrait, settings: &MemberSettings) -> PluginResult<bool> {
    Ok(!settings.services.is_empty() || logins::Entity::find().one(db).await?.is_some())
}

async fn all_kinds(db: &impl ConnectionTrait) -> PluginResult<Vec<MemberKind>> {
    Ok(super::kinds::all_kinds(db).await?.into_iter().map(MemberKind::from).collect())
}

/// Look for members.
///
/// The conditions are in the body, as a name or an email in the address of a request would end
/// up in histories and logs.
#[vespera::route(post, path = "/search", tags = ["members"])]
pub async fn search_members(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SearchMembersRequest>,
) -> Result<Json<SearchMembersResponse>, PluginError> {
    current.require_staff()?;
    let page = request.page.unwrap_or(1).max(1);
    let page_size = request.page_size.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let clock = Clock::read(&db).await?;
    let settings = MemberSettings::read(&db).await?;
    let pages = request.conditions.unwrap_or_default().find(&clock)?.paginate(&db, page_size);
    let total = pages.num_items().await?;
    let mut members = rows(&db, &clock, pages.fetch_page(page - 1).await?).await?;
    if settings.mask_list {
        members = members.into_iter().map(MemberRow::masked).collect();
    }
    let left = accounts::Entity::find().filter(accounts::Column::LeftAt.is_not_null());
    let members_now = accounts::Entity::find().filter(accounts::Column::LeftAt.is_null());
    Ok(Json(SearchMembersResponse {
        members,
        total,
        page,
        page_size,
        masked: settings.mask_list,
        any: members_now.one(&db).await?.is_some(),
        any_left: left.one(&db).await?.is_some(),
        services: has_services(&db, &settings).await?,
        usernames: settings.usernames,
        kinds: all_kinds(&db).await?,
    }))
}

/// Every member that fits the conditions, once the reason is on record.
#[vespera::route(post, path = "/export", tags = ["members"])]
pub async fn export_members(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<ExportMembersRequest>,
) -> Result<Json<ExportMembersResponse>, PluginError> {
    current.require_staff()?;
    let reason_detail = request.reason.detail(request.reason_detail.as_deref())?;
    let db = events.database();
    let clock = Clock::read(db).await?;
    let conditions = request.conditions.unwrap_or_default();
    let kinds = all_kinds(db).await?;
    let kind = match &conditions.kind_id {
        Some(id) => {
            let own = kinds.iter().find(|kind| kind.id == *id);
            let unknown = || PluginError::not_found("Kind not found").with_code("UNKNOWN_KIND");
            Some(own.ok_or_else(unknown)?.name.clone())
        }
        None => None,
    };
    let members = rows(db, &clock, conditions.find(&clock)?.all(db).await?).await?;

    let mut transaction = events.begin().await?;
    transaction
        .emit(&MembersExported {
            actor: current.sub,
            reason: request.reason,
            reason_detail,
            searched: conditions.is_search(),
            status: conditions.status,
            login: conditions.login,
            kind,
            from: conditions.from,
            to: conditions.to,
            count: members.len(),
        })
        .await?;
    transaction.commit().await?;
    let settings = MemberSettings::read(db).await?;
    Ok(Json(ExportMembersResponse {
        members,
        usernames: settings.usernames,
        services: has_services(db, &settings).await?,
        kinds,
    }))
}

fn restriction(
    own: restrictions::Model,
    clock: &Clock,
    now: DateTime<FixedOffset>,
) -> MemberRestriction {
    let (status, until) = match (own.lifted_at, own.ends_at) {
        (Some(lifted), _) => (RestrictionStatus::Lifted, Some(clock.day_of(lifted.to_utc()))),
        (None, Some(end)) if end <= now => (RestrictionStatus::Over, Some(last_day(clock, end))),
        (None, end) => (RestrictionStatus::Current, end.map(|end| last_day(clock, end))),
    };
    MemberRestriction {
        status,
        until,
        from: clock.day_of(own.starts_at.to_utc()),
        reason: own.reason,
        created_by: own.created_by,
        lifted_by: own.lifted_by,
    }
}

/// Names of those administrators who have one.
pub(super) async fn names_of(
    db: &DatabaseConnection,
    usernames: &[&str],
) -> PluginResult<BTreeMap<String, String>> {
    let people = auth::people(db).await?;
    Ok(people
        .into_iter()
        .filter(|person| usernames.contains(&person.username.as_str()))
        .filter_map(|person| Some((person.username, person.name?)))
        .collect())
}

/// Open everything about a member. The activity log keeps who did.
#[vespera::route(get, path = "/{id}", tags = ["members"])]
pub async fn get_member(
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<MemberDetail>, PluginError> {
    current.require_staff()?;
    let db = events.database();
    let member = find_member(db, &id).await?;
    let mut transaction = events.begin().await?;
    transaction.emit(&MemberViewed { actor: current.sub.clone(), member_id: id.clone() }).await?;
    transaction.commit().await?;

    let clock = Clock::read(db).await?;
    let now = clock.now.fixed_offset();
    let documents = all_documents(db, &events, images).await?;
    let said = Said::by(db, &id).await?;
    let is_member = member.left_at.is_none();
    let missing_consents = documents.iter().filter(|own| is_member && said.lacks(own));
    let missing_consents = missing_consents
        .filter_map(|own| {
            let version = own.current()?.number;
            Some(MissingConsent { names: own.names.clone(), version })
        })
        .collect();
    let consents = consents::Entity::find()
        .filter(consents::Column::MemberId.eq(&id))
        .order_by_desc(consents::Column::DecidedAt)
        // What someone answered at once is in the order of the documents.
        .order_by_asc(consents::Column::Id)
        .all(db)
        .await?;
    let consents = consents.into_iter().map(|own| {
        let document = documents.iter().find(|document| document.kind_id == own.kind_id);
        MemberConsent {
            names: document.map(|own| own.names.clone()).unwrap_or_default(),
            version: own.number,
            decision: own.decision,
            decided_at: own.decided_at.to_rfc3339(),
        }
    });
    let restrictions = restrictions::Entity::find()
        .filter(restrictions::Column::MemberId.eq(&id))
        .order_by_desc(restrictions::Column::Id)
        .all(db)
        .await?;
    let restrictions: Vec<_> =
        restrictions.into_iter().map(|own| restriction(own, &clock, now)).collect();
    let notes = notes::Entity::find()
        .filter(notes::Column::MemberId.eq(&id))
        .order_by_asc(notes::Column::Id)
        .all(db)
        .await?;
    let logins = logins::Entity::find()
        .filter(logins::Column::MemberId.eq(&id))
        .order_by_asc(logins::Column::Id)
        .all(db)
        .await?;
    let kinds = all_kinds(db).await?;
    let kind = kinds.iter().find(|kind| kind.id == member.kind_id).cloned();

    let mut usernames: Vec<&str> = notes.iter().map(|note| note.author.as_str()).collect();
    usernames.extend(member.left_by.as_deref());
    for own in &restrictions {
        usernames.push(&own.created_by);
        usernames.extend(own.lifted_by.as_deref());
    }
    let people = names_of(db, &usernames).await?;
    let leaving = if is_member && current.has_role("admin") {
        let plan = Leaving::now(db, &member).await?;
        Some(LeavingPlan {
            erase_on: plan.erase_at.map(|time| clock.day_of(time.to_utc())),
            barred_until: plan.barred_until.map(|end| last_day(&clock, end)),
        })
    } else {
        None
    };
    let left = member.left_at.map(|at| MemberLeft {
        at: at.to_rfc3339(),
        by: member.left_by.clone(),
        by_admin: member.left_by_admin,
        reason: member.left_reason.clone(),
    });
    let age_checked_at = member.age_checked_at.map(|time| time.to_rfc3339());
    let registered = member.registered_by.is_some();
    let member = rows(db, &clock, vec![member]).await?.pop().ok_or_else(PluginError::internal)?;
    Ok(Json(MemberDetail {
        member,
        kind: kind.ok_or_else(PluginError::internal)?,
        age_checked_at,
        registered,
        logins: logins
            .into_iter()
            .map(|own| MemberLogin {
                provider: own.provider,
                connected_at: own.connected_at.to_rfc3339(),
            })
            .collect(),
        consents: consents.collect(),
        missing_consents,
        restrictions,
        notes: notes.into_iter().map(MemberNote::from).collect(),
        left,
        leaving,
        kinds,
        people,
    }))
}

/// End a membership for someone. Nobody can take it back, so standard administrators cannot.
#[vespera::route(post, path = "/{id}/leave", tags = ["members"])]
pub async fn end_membership(
    Extension(events): Extension<EventBus>,
    Extension(mailer): Extension<Mailer>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<EndMembershipRequest>,
) -> Result<Json<EndMembershipResponse>, PluginError> {
    current.require_role("admin")?;
    let reason = rules::text(&request.reason.unwrap_or_default(), MAX_REASON_CHARS)
        .map_err(|reason| problem("reason", reason))?;
    let db = events.database();
    let member = find_member(db, &id).await?;
    if member.left_at.is_some() {
        return Err(PluginError::conflict("This person has left already").with_code("HAS_LEFT"));
    }
    let clock = Clock::read(db).await?;
    // First, so that the record of the end has the outcome. What follows is as of after it.
    let still_connected = Connections::of(db, &seal, &id, None).await?.end().await;
    let leaving = Leaving::now(db, &member).await?;
    let traces = Traces::of(db, &Digester::of_site(db).await?, &member, &leaving).await?;
    let erase_on = leaving.erase_at.map(|time| clock.day_of(time.to_utc()));

    let mut transaction = events.begin().await?;
    let by = Some((current.sub.as_str(), reason.as_str()));
    leave(&mut transaction, mailer, &member, leaving, traces, by).await?;
    transaction
        .emit(&MembershipEnded {
            actor: current.sub.clone(),
            member_id: id,
            reason,
            erase_on,
            still_connected: still_connected.clone(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(EndMembershipResponse { erase_on, still_connected }))
}
