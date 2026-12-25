//! The site at other services, for the settings. Turning one on or off is a setting of the
//! plugin. Secrets go in here and never come out.

use std::collections::BTreeMap;

use axum::{extract::Path, Extension, Json};
use chrono::Utc;
use sea_orm::{
    sea_query::OnConflict, DatabaseConnection, EntityTrait, PaginatorTrait,
    QueryFilter, Set,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use vespera::Schema;
use yeollin_plugin::{
    Authorize, CurrentUser, EventBus, PluginError, PluginResult, Seal, SettingChange,
};

use super::accounts::names_of;
use crate::{
    audit::ServiceSaved,
    finding::with_password,
    joining::{refused, Problems},
    models::{accounts, services},
    rules::Problem,
    services::{app, members_of, place, CALLBACK},
    settings::is_server,
    social::{can_sign, App, Service},
};

const MAX_ID_LEN: usize = 200;
const MAX_SECRET_LEN: usize = 5_000;
/// Of a team and a key of Apple.
const APPLE_ID_LEN: usize = 10;

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberService {
    pub service: Service,
    /// Nothing until someone has entered it. Such a service cannot be turned on.
    pub client_id: Option<String>,
    /// Only for Apple.
    pub team_id: Option<String>,
    pub key_id: Option<String>,
    pub saved_at: Option<String>,
    /// Username.
    pub saved_by: Option<String>,
    /// Whether the secret has to be entered again, as nobody can read it anymore.
    pub needs_secret: bool,
    /// Where the service sends people back to. Nothing before it is saved.
    pub callback: Option<String>,
    /// People who sign in with it. They still can when it is off.
    pub members: u64,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberServicesResponse {
    pub services: Vec<MemberService>,
    /// Behind the address of the admin and before the name of the service, to show the address
    /// for the service before anyone has saved it.
    pub callback_path: String,
    /// People who sign in with a password, or will once they have chosen one.
    pub password_members: u64,
    /// Names of those who have saved the services, by username.
    pub people: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SaveMemberServiceRequest {
    pub client_id: Option<String>,
    /// Only for Apple.
    pub team_id: Option<String>,
    pub key_id: Option<String>,
    /// The text of the `.p8` file for Apple. The saved one stays when it is left out.
    pub secret: Option<String>,
    /// Address of the admin as people open it, such as `https://admin.example.com`. The service
    /// sends people back there.
    pub origin: Option<String>,
}

async fn shown(db: &DatabaseConnection, seal: &Seal) -> PluginResult<MemberServicesResponse> {
    let members = members_of(db).await?;
    let saved = services::Entity::find().all(db).await?;
    let savers: Vec<&str> = saved.iter().map(|own| own.saved_by.as_str()).collect();
    let people = names_of(db, &savers).await?;
    let own = Service::ALL.into_iter().map(|service| {
        let own = saved.iter().find(|own| own.service == service.name()).cloned();
        MemberService {
            service,
            needs_secret: own.clone().is_some_and(|own| app(own, seal).is_none()),
            callback: own.as_ref().map(|own| format!("{}{CALLBACK}{}", own.origin, service.name())),
            client_id: own.as_ref().map(|own| own.client_id.clone()),
            team_id: own.as_ref().and_then(|own| own.team_id.clone()),
            key_id: own.as_ref().and_then(|own| own.key_id.clone()),
            saved_at: own.as_ref().map(|own| own.saved_at.to_rfc3339()),
            saved_by: own.map(|own| own.saved_by),
            members: members.get(&service).copied().unwrap_or_default(),
        }
    });
    let with_password = accounts::Entity::find().filter(with_password());
    Ok(MemberServicesResponse {
        services: own.collect(),
        callback_path: CALLBACK.to_string(),
        password_members: with_password.count(db).await?,
        people,
    })
}

/// List the services with what the site has for each.
#[vespera::route(get, tags = ["members"])]
pub async fn list_member_services(
    Extension(db): Extension<DatabaseConnection>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<MemberServicesResponse>, PluginError> {
    current.require_role("admin")?;
    Ok(Json(shown(&db, &seal).await?))
}

/// An ID without anything that people copy with it.
fn id(text: Option<String>, length: Option<usize>) -> Result<String, Problem> {
    let text = text.unwrap_or_default().trim().to_string();
    match text.len() {
        0 => Err(Problem::Missing),
        _ if text.contains(char::is_whitespace) => Err(Problem::Format),
        own if length.is_some_and(|length| own != length) => Err(Problem::Format),
        own if own > MAX_ID_LEN => Err(Problem::TooLong),
        _ => Ok(text),
    }
}

/// Save what the service has given for the site.
#[vespera::route(put, path = "/{service}", tags = ["members"])]
pub async fn save_member_service(
    Extension(events): Extension<EventBus>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Path(service): Path<String>,
    Json(request): Json<SaveMemberServiceRequest>,
) -> Result<Json<MemberServicesResponse>, PluginError> {
    current.require_role("admin")?;
    let service = Service::named(&service)
        .ok_or_else(|| PluginError::not_found("Service not found").with_code("UNKNOWN_SERVICE"))?;
    let db = events.database();
    let before = services::Entity::find_by_id(service.name()).one(db).await?;
    let old_secret = before.clone().and_then(|own| app(own, &seal)).map(|own| own.secret);

    let mut problems = Problems::new();
    let mut take = |field, own: Result<String, Problem>| {
        own.map_err(|problem| problems.insert(field, problem)).unwrap_or_default()
    };
    let client_id = take("clientId", id(request.client_id, None));
    let is_apple = service == Service::Apple;
    let team_id = is_apple.then(|| take("teamId", id(request.team_id, Some(APPLE_ID_LEN))));
    let key_id = is_apple.then(|| take("keyId", id(request.key_id, Some(APPLE_ID_LEN))));
    let entered = request.secret.map(|own| own.trim().to_string()).filter(|own| !own.is_empty());
    let has_new_secret = entered.is_some();
    let secret = take("secret", match entered.or(old_secret) {
        None => Err(Problem::Missing),
        Some(own) if own.len() > MAX_SECRET_LEN => Err(Problem::TooLong),
        Some(own) => Ok(own),
    });
    let origin = request.origin.unwrap_or_default().trim().trim_end_matches('/').to_string();
    let origin = take("origin", if is_server(&origin) { Ok(origin) } else { Err(Problem::Format) });
    if !secret.is_empty() {
        let ours = App {
            service,
            client_id: client_id.clone(),
            secret: secret.clone(),
            team_id: team_id.clone().unwrap_or_default(),
            key_id: key_id.clone().unwrap_or_default(),
            callback: String::new(),
        };
        if !can_sign(&ours) {
            problems.insert("secret", Problem::Format);
        }
    }
    if !problems.is_empty() {
        return Err(refused(problems));
    }

    let mut changes = vec![];
    let mut compare = |key: &str, before: Value, after: Value| {
        if before != after {
            changes.push(SettingChange { key: key.to_string(), before, after });
        }
    };
    let old = |of: fn(&services::Model) -> Option<&String>| json!(before.as_ref().and_then(of));
    compare("clientId", old(|own| Some(&own.client_id)), json!(client_id));
    compare("teamId", old(|own| own.team_id.as_ref()), json!(team_id));
    compare("keyId", old(|own| own.key_id.as_ref()), json!(key_id));
    compare("origin", old(|own| Some(&own.origin)), json!(origin));
    if has_new_secret {
        // Only that there is another one.
        changes.push(SettingChange {
            key: "secret".to_string(),
            before: Value::Null,
            after: Value::Null,
        });
    }

    let mut transaction = events.begin().await?;
    let mut again = OnConflict::column(services::Column::Service);
    again.update_columns([
        services::Column::ClientId,
        services::Column::TeamId,
        services::Column::KeyId,
        services::Column::Secret,
        services::Column::Origin,
        services::Column::SavedAt,
        services::Column::SavedBy,
    ]);
    services::Entity::insert(services::ActiveModel {
        service: Set(service.name().to_string()),
        client_id: Set(client_id),
        team_id: Set(team_id),
        key_id: Set(key_id),
        secret: Set(seal.seal(&place(service), &secret)?),
        origin: Set(origin),
        saved_at: Set(Utc::now().fixed_offset()),
        saved_by: Set(current.sub.clone()),
    })
    .on_conflict(again)
    .exec_without_returning(transaction.connection())
    .await?;
    transaction.emit(&ServiceSaved { actor: current.sub, service, changes }).await?;
    transaction.commit().await?;
    Ok(Json(shown(events.database(), &seal).await?))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::copied_with_a_space(" abc ", None, Ok("abc"))]
    #[case::nothing(" ", None, Err(Problem::Missing))]
    #[case::two_words("a b", None, Err(Problem::Format))]
    #[case::of_apple("8JQ4T6XK2M", Some(10), Ok("8JQ4T6XK2M"))]
    #[case::too_short_for_apple("8JQ4T6XK2", Some(10), Err(Problem::Format))]
    fn ids(
        #[case] text: &str,
        #[case] length: Option<usize>,
        #[case] expected: Result<&str, Problem>,
    ) {
        assert_eq!(id(Some(text.to_string()), length), expected.map(str::to_string));
    }
}
