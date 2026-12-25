//! Where other services send people back to. Their browser goes on to the site at once.

use axum::{
    body::Body,
    extract::{Path, Query},
    http::{
        header::{CACHE_CONTROL, LOCATION, REFERRER_POLICY},
        StatusCode,
    },
    response::Response,
    Extension, Form,
};
use sea_orm::DatabaseConnection;
use serde::Deserialize;
use vespera::Schema;
use yeollin_plugin::{PluginError, PluginResult, Seal};

use crate::{
    services::find_app,
    social::{self, Service},
    visits,
};

/// What a service says. It is not from us, so everything may be missing.
#[derive(Debug, Default, Deserialize, Schema)]
pub struct SocialCallback {
    pub state: Option<String>,
    pub code: Option<String>,
    /// Such as when the person does not want to.
    pub error: Option<String>,
    /// Only from Apple, the first time.
    pub user: Option<String>,
}

fn go(return_to: &str, name: &str, value: &str) -> PluginResult<Response<Body>> {
    let joint = if return_to.contains('?') { '&' } else { '?' };
    Response::builder()
        // The browser asks for the site with GET, also after Apple has sent a form.
        .status(StatusCode::SEE_OTHER)
        .header(LOCATION, format!("{return_to}{joint}{name}={value}"))
        .header(CACHE_CONTROL, "no-store")
        .header(REFERRER_POLICY, "no-referrer")
        .body(Body::empty())
        .map_err(|_| PluginError::internal())
}

/// Look up who has come back, and send the browser to the site with a ticket.
pub(crate) async fn receive(
    db: &DatabaseConnection,
    seal: &Seal,
    service: &str,
    said: SocialCallback,
) -> PluginResult<Response<Body>> {
    // Without a visit there is no site to go back to.
    let over = || PluginError::bad_request("Please begin again on the site").with_code("VISIT_OVER");
    let state = said.state.unwrap_or_default();
    let started = visits::come_back(&state)
        .filter(|own| Service::named(service) == Some(own.service))
        .ok_or_else(over)?;
    let return_to = started.return_to.clone();
    let Some(code) = said.code.filter(|_| said.error.is_none()) else {
        return go(&return_to, "error", "cancelled");
    };
    let Some(app) = find_app(db, seal, started.service).await? else {
        return go(&return_to, "error", "failed");
    };
    let endpoints = started.service.live();
    match social::person(&app, &endpoints, &code, &state, &started.nonce).await {
        Ok(mut person) => {
            if person.name.is_none() {
                person.name = said.user.as_deref().and_then(social::name_from_apple);
            }
            go(&return_to, "ticket", &visits::arrive(started, person))
        }
        Err(error) => {
            tracing::warn!(%error, service = app.service.name(), "Could not look up a person");
            go(&return_to, "error", "failed")
        }
    }
}

/// People come back from Kakao, Naver, and Google.
#[vespera::route(get, path = "/{service}", tags = ["members"])]
pub async fn social_callback(
    Extension(db): Extension<DatabaseConnection>,
    Extension(seal): Extension<Seal>,
    Path(service): Path<String>,
    Query(said): Query<SocialCallback>,
) -> Result<Response<Body>, PluginError> {
    receive(&db, &seal, &service, said).await
}

/// People come back from Apple, which sends a form.
#[vespera::route(post, path = "/{service}", tags = ["members"])]
pub async fn social_callback_form(
    Extension(db): Extension<DatabaseConnection>,
    Extension(seal): Extension<Seal>,
    Path(service): Path<String>,
    Form(said): Form<SocialCallback>,
) -> Result<Response<Body>, PluginError> {
    receive(&db, &seal, &service, said).await
}
