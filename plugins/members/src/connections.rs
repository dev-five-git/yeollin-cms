//! The connection that a service has between a person and the site.
//!
//! People who leave do not want to stay connected. Ending it is up to the service, so nobody
//! waits long for that, and whoever has left hears which ones are still there.

use std::time::Duration;

use sea_orm::{ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use tokio::{task::JoinSet, time::timeout};
use yeollin_plugin::{PluginResult, Seal};

use crate::{
    models::logins,
    services::find_app,
    social::{self, App, Service, Tokens},
    visits::Arrived,
};

/// For all services together.
const PATIENCE: Duration = Duration::from_secs(5);

/// What the seal of a token is for.
fn place(key: &str) -> String {
    format!("members/login/{key}")
}

/// Keep what ends the connection later. Services answer with a new token when someone signs in
/// again, except Google, where the old one goes on as long as it is used now and then.
pub(crate) async fn remember(
    db: &DatabaseConnection,
    seal: &Seal,
    service: Service,
    key: &str,
    tokens: &Tokens,
) -> PluginResult<()> {
    let own = logins::Column::SubjectKey.eq(key);
    if let Some(token) = &tokens.refresh {
        logins::Entity::update_many()
            .set(logins::ActiveModel {
                refresh_token: Set(Some(seal.seal(&place(key), token)?)),
                ..Default::default()
            })
            .filter(own)
            .exec(db)
            .await?;
    } else if service == Service::Google {
        let login = logins::Entity::find().filter(own).one(db).await?;
        let token = login.and_then(|own| seal.open(&place(key), &own.refresh_token?).ok());
        if let (Some(token), Some(app)) = (token, find_app(db, seal, service).await?) {
            // Nobody waits for it, and nothing is lost if it fails.
            tokio::spawn(async move { social::keep(&app, &service.live(), &token).await });
        }
    }
    Ok(())
}

/// Connections of someone who leaves, read while the database still has them.
#[derive(Default)]
pub(crate) struct Connections {
    ready: Vec<(App, Tokens)>,
    /// Without a token, or without the secret of the site.
    lost: Vec<Service>,
}

impl Connections {
    /// All of them, or only one.
    pub(crate) async fn of(
        db: &impl ConnectionTrait,
        seal: &Seal,
        member_id: &str,
        only: Option<Service>,
    ) -> PluginResult<Self> {
        let mut found = Self::default();
        let logins = logins::Entity::find().filter(logins::Column::MemberId.eq(member_id)).all(db);
        for own in logins.await? {
            let (Some(service), Some(key)) = (Service::named(&own.provider), own.subject_key) else {
                continue;
            };
            if only.is_some_and(|only| only != service) {
                continue;
            }
            let token = own.refresh_token.and_then(|own| seal.open(&place(&key), &own).ok());
            match (find_app(db, seal, service).await?, token) {
                (Some(app), Some(token)) => {
                    found.ready.push((app, Tokens { access: None, refresh: Some(token) }));
                }
                _ => found.lost.push(service),
            }
        }
        Ok(found)
    }

    /// Ask every service at the same time. Answers those that are still connected.
    pub(crate) async fn end(self) -> Vec<Service> {
        let mut left = self.lost;
        let mut waits: Vec<_> = self.ready.iter().map(|(app, _)| app.service).collect();
        let mut work = JoinSet::new();
        for (app, tokens) in self.ready {
            work.spawn(async move {
                let done = social::end(&app, &app.service.live(), &tokens).await;
                if let Err(error) = &done {
                    tracing::warn!(%error, service = app.service.name(), "Could not disconnect");
                }
                (app.service, done.is_ok())
            });
        }
        let all = async {
            while let Some(own) = work.join_next().await {
                if let Ok((service, true)) = own {
                    waits.retain(|other| *other != service);
                }
            }
        };
        let _ = timeout(PATIENCE, all).await;
        left.extend(waits);
        left.sort_unstable();
        left
    }
}

/// For someone who came from a service and did not become a member. Whoever did has the
/// connection that the service made.
pub(crate) async fn end_unless_member(
    db: &DatabaseConnection,
    seal: &Seal,
    own: &Arrived,
) -> PluginResult<()> {
    let login = logins::Column::SubjectKey.eq(own.key());
    if logins::Entity::find().filter(login).one(db).await?.is_some() {
        return Ok(());
    }
    if let Some(app) = find_app(db, seal, own.service).await? {
        Connections { ready: vec![(app, own.person.tokens.clone())], lost: vec![] }.end().await;
    }
    Ok(())
}
