//! Members who cannot sign in for a while.

use std::collections::BTreeSet;

use axum::{Extension, Json};
use chrono::{NaiveDate, Utc};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, Set};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{Authorize, CurrentUser, EventBus, PluginError};

use super::accounts::MAX_REASON_CHARS;
use crate::{
    audit::{MemberRestricted, RestrictionLifted},
    finding::{find_member, restricted_among},
    joining::{refused, Problems},
    leaving::{restriction_of, sign_out},
    models::{accounts, restrictions},
    rules::{self, Problem},
};

/// As many as a page of the list has.
const MOST_AT_ONCE: usize = 100;

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct RestrictMembersRequest {
    /// IDs of 1 to 100 members.
    pub ids: Vec<String>,
    /// Sites may show it to the person.
    pub reason: Option<String>,
    /// Last day, today at the earliest. It ends by itself.
    pub until: Option<NaiveDate>,
    /// Without an end, instead of `until`.
    pub endless: Option<bool>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct RestrictMembersResponse {
    pub restricted: usize,
    /// Those who have left, or were restricted already.
    pub skipped: usize,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LiftRestrictionRequest {
    pub member_id: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LiftRestrictionResponse {
    pub lifted: bool,
}

/// Keep members from signing in. Whoever is signed in is no longer.
#[vespera::route(post, tags = ["members"])]
pub async fn restrict_members(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<RestrictMembersRequest>,
) -> Result<Json<RestrictMembersResponse>, PluginError> {
    current.require_staff()?;
    let ids: BTreeSet<String> = request.ids.into_iter().collect();
    if ids.is_empty() || ids.len() > MOST_AT_ONCE {
        return Err(PluginError::bad_request(format!(
            "ids must have 1 to {MOST_AT_ONCE} members"
        )));
    }
    let clock = Clock::read(events.database()).await?;
    let mut problems = Problems::new();
    let reason = rules::text(&request.reason.unwrap_or_default(), MAX_REASON_CHARS)
        .map_err(|problem| problems.insert("reason", problem))
        .unwrap_or_default();
    let until = match (request.until, request.endless.unwrap_or_default()) {
        (_, true) => None,
        (Some(day), false) if day < clock.today() => {
            problems.insert("until", Problem::Past);
            None
        }
        (Some(day), false) => Some(day),
        (None, false) => {
            problems.insert("until", Problem::Missing);
            None
        }
    };
    if !problems.is_empty() {
        return Err(refused(problems));
    }

    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let restricted = restricted_among(db, &clock, ids.iter().map(String::as_str)).await?;
    let members = accounts::Entity::find()
        .filter(accounts::Column::Id.is_in(&ids))
        .filter(accounts::Column::LeftAt.is_null())
        .all(db)
        .await?;
    let end = until.map(|day| clock.start_of(day.succ_opt().unwrap_or(day)).fixed_offset());
    let mut count = 0;
    for member in members.into_iter().filter(|member| !restricted.contains(&member.id)) {
        let db = transaction.connection();
        restrictions::Entity::insert(restrictions::ActiveModel {
            member_id: Set(member.id.clone()),
            reason: Set(reason.clone()),
            starts_at: Set(clock.now.fixed_offset()),
            ends_at: Set(end),
            created_by: Set(current.sub.clone()),
            ..Default::default()
        })
        .exec_without_returning(db)
        .await?;
        sign_out(db, &member.id).await?;
        transaction
            .emit(&MemberRestricted { actor: current.sub.clone(), member_id: member.id, until })
            .await?;
        count += 1;
    }
    transaction.commit().await?;
    Ok(Json(RestrictMembersResponse { restricted: count, skipped: ids.len() - count }))
}

/// Let a member sign in again before the restriction ends.
#[vespera::route(post, path = "/lift", tags = ["members"])]
pub async fn lift_member_restriction(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<LiftRestrictionRequest>,
) -> Result<Json<LiftRestrictionResponse>, PluginError> {
    current.require_staff()?;
    let now = Utc::now().fixed_offset();
    let mut transaction = events.begin().await?;
    let member = find_member(transaction.connection(), &request.member_id).await?;
    let mut lifted = false;
    // Two people may have restricted the member at the same time.
    while let Some(own) = restriction_of(transaction.connection(), &member.id, now).await? {
        restrictions::Entity::update_many()
            .set(restrictions::ActiveModel {
                lifted_at: Set(Some(now)),
                lifted_by: Set(Some(current.sub.clone())),
                ..Default::default()
            })
            .filter(restrictions::Column::Id.eq(own.id))
            .exec(transaction.connection())
            .await?;
        lifted = true;
    }
    if !lifted {
        return Err(PluginError::conflict("This member is not restricted")
            .with_code("NOT_RESTRICTED"));
    }
    transaction.emit(&RestrictionLifted { actor: current.sub, member_id: member.id }).await?;
    transaction.commit().await?;
    Ok(Json(LiftRestrictionResponse { lifted }))
}
