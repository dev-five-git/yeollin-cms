//! Posts that somebody else has to approve before visitors see them.

use chrono::Utc;
use sea_orm::{sea_query::Expr, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{PluginError, PluginResult};

use crate::models::posts;

const REQUESTED: &str = "requested";
const REJECTED: &str = "rejected";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum ReviewState {
    /// Nobody can change the post until somebody decides, or cancels the request.
    #[default]
    Requested,
    /// People can change the post and ask again.
    Rejected,
}

impl ReviewState {
    pub(crate) const fn stored(self) -> &'static str {
        match self {
            Self::Requested => REQUESTED,
            Self::Rejected => REJECTED,
        }
    }

    pub(crate) fn of(own: &posts::Model) -> Option<Self> {
        match own.review.as_deref()? {
            REQUESTED => Some(Self::Requested),
            _ => Some(Self::Rejected),
        }
    }
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PostReview {
    pub state: ReviewState,
    /// Username. This person cannot decide.
    pub requested_by: String,
    pub requested_at: String,
    /// Username of who rejected it.
    pub decided_by: Option<String>,
    pub decided_at: Option<String>,
    /// Why it was rejected.
    pub reason: Option<String>,
}

impl PostReview {
    pub(crate) fn of(own: &posts::Model) -> Option<Self> {
        Some(Self {
            state: ReviewState::of(own)?,
            requested_by: own.review_requested_by.clone().unwrap_or_default(),
            requested_at: own.review_requested_at.map(|time| time.to_rfc3339()).unwrap_or_default(),
            decided_by: own.review_decided_by.clone(),
            decided_at: own.review_decided_at.map(|time| time.to_rfc3339()),
            reason: own.review_reason.clone(),
        })
    }
}

/// Who has let visitors see a post as it is.
#[derive(Clone, Debug, Serialize, Schema)]
pub struct PostApproval {
    /// Username.
    pub by: String,
    pub at: String,
}

impl PostApproval {
    pub(crate) fn of(own: &posts::Model) -> Option<Self> {
        match (&own.review, &own.review_decided_by, own.review_decided_at) {
            (None, Some(by), Some(at)) => Some(Self {
                by: by.clone(),
                at: at.to_rfc3339(),
            }),
            _ => None,
        }
    }
}

/// Nobody changes what somebody is about to approve.
pub(crate) fn check_unlocked(own: &posts::Model) -> PluginResult<()> {
    if ReviewState::of(own) == Some(ReviewState::Requested) {
        return Err(PluginError::conflict("The post waits for somebody to approve it")
            .with_code("IN_REVIEW"));
    }
    Ok(())
}

pub(crate) fn request(own: &mut posts::Model, actor: &str) {
    clear(own);
    own.review = Some(REQUESTED.to_string());
    own.review_requested_by = Some(actor.to_string());
    own.review_requested_at = Some(Utc::now().into());
}

pub(crate) fn approve(own: &mut posts::Model, actor: &str) {
    clear(own);
    own.review_decided_by = Some(actor.to_string());
    own.review_decided_at = Some(Utc::now().into());
}

pub(crate) fn reject(own: &mut posts::Model, actor: &str, reason: &str) {
    own.review = Some(REJECTED.to_string());
    own.review_decided_by = Some(actor.to_string());
    own.review_decided_at = Some(Utc::now().into());
    own.review_reason = Some(reason.to_string());
}

pub(crate) fn clear(own: &mut posts::Model) {
    own.review = None;
    own.review_requested_by = None;
    own.review_requested_at = None;
    own.review_decided_by = None;
    own.review_decided_at = None;
    own.review_reason = None;
}

/// [`clear`] for a board where nobody has to approve anything any more.
pub(crate) async fn clear_board(db: &impl ConnectionTrait, board: &str) -> PluginResult<()> {
    let nobody = || Expr::value(Option::<String>::None);
    let never = || Expr::value(Option::<sea_orm::prelude::DateTimeWithTimeZone>::None);
    posts::Entity::update_many()
        .col_expr(posts::Column::Review, nobody())
        .col_expr(posts::Column::ReviewRequestedBy, nobody())
        .col_expr(posts::Column::ReviewRequestedAt, never())
        .col_expr(posts::Column::ReviewDecidedBy, nobody())
        .col_expr(posts::Column::ReviewDecidedAt, never())
        .col_expr(posts::Column::ReviewReason, nobody())
        .filter(posts::Column::BoardId.eq(board))
        .filter(posts::Column::Review.is_not_null())
        .exec(db)
        .await?;
    Ok(())
}
