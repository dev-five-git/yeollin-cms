//! Rules for signing in, mounted at `/api/auth/security`.

use std::net::IpAddr;

use axum::{Extension, Json};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    change_settings, serde_json::Value, Authorize, ClientIp, CurrentUser, EventBus, PluginError,
};

use crate::{audit, models::user, security::SecuritySettings};

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SecurityResponse {
    pub settings: SecuritySettings,
    /// Address that the server sees the caller at.
    pub your_address: String,
    /// How many accounts have not set up two-step verification.
    pub accounts_without_otp: u64,
}

async fn answer(
    db: &DatabaseConnection,
    settings: SecuritySettings,
    address: IpAddr,
) -> Result<Json<SecurityResponse>, PluginError> {
    let accounts_without_otp = user::Entity::find()
        .filter(user::Column::OtpNonce.is_null())
        .count(db)
        .await?;
    Ok(Json(SecurityResponse {
        settings,
        your_address: address.to_string(),
        accounts_without_otp,
    }))
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSecurityRequest {
    /// Only the settings that are different. `allowedAddresses` takes
    /// `{ "set": [{ "range", "note" }], "remove": [ranges] }`.
    pub settings: Value,
    /// Save although the caller's own address is not allowed anymore.
    #[serde(default)]
    pub lock_me_out: bool,
}

/// Read who may sign in from where. Administrators only.
#[vespera::route(get, path = "/", tags = ["auth"])]
pub async fn read_security(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Extension(ClientIp(address)): Extension<ClientIp>,
) -> Result<Json<SecurityResponse>, PluginError> {
    current.require_role("admin")?;
    let settings = SecuritySettings::load(&db).await?;
    answer(&db, settings, address).await
}

/// Change some of the rules. They apply from the next request on, also to people who
/// are signed in. What the request does not name stays as it is.
///
/// Answers `OWN_ADDRESS_NOT_ALLOWED` if the caller would be locked out, unless
/// `lockMeOut` says that this is meant.
#[vespera::route(patch, path = "/", tags = ["auth"])]
pub async fn update_security(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Extension(ClientIp(address)): Extension<ClientIp>,
    Json(body): Json<UpdateSecurityRequest>,
) -> Result<Json<SecurityResponse>, PluginError> {
    current.require_role("admin")?;
    let mut transaction = events.begin().await?;
    let before = SecuritySettings::load(transaction.connection()).await?;
    let lists = [("allowedAddresses", "range")];
    let settings = change_settings(&before, body.settings, &lists)?.checked()?;
    if !settings.allows(address) && !body.lock_me_out {
        return Err(PluginError::conflict(format!(
            "Your own address {address} is not in the list"
        ))
        .with_code("OWN_ADDRESS_NOT_ALLOWED"));
    }

    if before != settings {
        settings.save(transaction.connection()).await?;
        transaction
            .emit(&audit::SecurityChanged {
                by: current.sub,
                before,
                after: settings.clone(),
            })
            .await?;
    }
    transaction.commit().await?;
    answer(&db, settings, address).await
}
