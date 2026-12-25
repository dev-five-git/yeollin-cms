//! Which other services the site knows, and with what.

use std::collections::HashMap;

use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QuerySelect};
use yeollin_plugin::{PluginResult, Seal};

use crate::{
    models::{logins, services},
    social::{App, Service},
};

/// Behind the address of the server. Administrators enter it at the service.
pub(crate) const CALLBACK: &str = "/api/members/oauth/";

/// What the seal of a secret is for.
pub(crate) fn place(service: Service) -> String {
    format!("members/service/{}", service.name())
}

/// Nothing if the secret has to be entered again.
pub(crate) fn app(own: services::Model, seal: &Seal) -> Option<App> {
    let service = Service::named(&own.service)?;
    let secret = seal.open(&place(service), &own.secret).ok().filter(|own| !own.is_empty())?;
    Some(App {
        service,
        client_id: own.client_id,
        secret,
        team_id: own.team_id.unwrap_or_default(),
        key_id: own.key_id.unwrap_or_default(),
        callback: format!("{}{CALLBACK}{}", own.origin, service.name()),
    })
}

pub(crate) async fn find_app(
    db: &impl ConnectionTrait,
    seal: &Seal,
    service: Service,
) -> PluginResult<Option<App>> {
    let own = services::Entity::find_by_id(service.name()).one(db).await?;
    Ok(own.and_then(|own| app(own, seal)))
}

/// How many members sign in with each service.
pub(crate) async fn members_of(
    db: &impl ConnectionTrait,
) -> PluginResult<HashMap<Service, u64>> {
    let counts = logins::Entity::find()
        .select_only()
        .column(logins::Column::Provider)
        .column_as(logins::Column::Id.count(), "people")
        .filter(logins::Column::SubjectKey.is_not_null())
        .group_by(logins::Column::Provider)
        .into_tuple::<(String, i64)>()
        .all(db)
        .await?;
    Ok(counts
        .into_iter()
        .filter_map(|(name, count)| Some((Service::named(&name)?, count.unsigned_abs())))
        .collect())
}
