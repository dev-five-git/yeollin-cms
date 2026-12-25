//! What administrators do with inquiries.

pub mod public;

use axum::{extract::Path, Extension, Json};
use chrono::NaiveDate;
use sea_orm::{ConnectionTrait, EntityTrait};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{Authorize, CurrentUser, EventBus, PluginError, PluginResult};

use crate::{
    audit::StateChanged,
    models::entries,
    state::{change_to, InquiryState},
};

async fn find(db: &impl ConnectionTrait, id: &str) -> PluginResult<entries::Model> {
    entries::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Inquiry not found").with_code("UNKNOWN_INQUIRY"))
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeInquiryStateRequest {
    pub state: InquiryState,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryStateResponse {
    pub state: InquiryState,
    /// Day on which it is erased. Only of one that is done, and nothing if they all stay.
    pub erase_on: Option<NaiveDate>,
}

/// Say how far an inquiry is. The period after which it is erased begins when it is done, and
/// ends if someone opens it again.
#[vespera::route(put, path = "/{id}/state", tags = ["inquiries"])]
pub async fn change_inquiry_state(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<ChangeInquiryStateRequest>,
) -> Result<Json<InquiryStateResponse>, PluginError> {
    current.require_staff()?;
    let mut transaction = events.begin().await?;
    let before = find(transaction.connection(), &id).await?;
    let from = InquiryState::of(&before);
    if from != request.state {
        change_to(transaction.connection(), &id, request.state).await?;
        let change = StateChanged {
            actor: current.sub,
            number: before.number,
            from,
            to: request.state,
        };
        transaction.emit(&change).await?;
    }
    let db = transaction.connection();
    let (after, clock) = (find(db, &id).await?, Clock::read(db).await?);
    transaction.commit().await?;
    Ok(Json(InquiryStateResponse {
        state: request.state,
        erase_on: after.erase_at.map(|night| clock.day_of(night.to_utc())),
    }))
}
