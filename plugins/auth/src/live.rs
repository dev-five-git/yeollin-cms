//! Whether the session behind an access token is still live.
//!
//! An access token is valid for an hour by its signature alone. Looking its
//! session up on every request is what makes signing out, changing a password,
//! or removing an account take effect at once. It also applies a role change
//! right away, because the role comes from the account and not from the token.

use std::time::Duration;

use sea_orm::{sea_query::Expr, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use yeollin_plugin::{yeollin_auth::SessionState, ClientIp, CurrentUser};

use crate::{
    models::{session, user},
    security::SecuritySettings,
};

/// Extra time the server allows on top of the time that people may be away.
///
/// The page counts idle time exactly but reports activity only every few
/// minutes, so the server must not be the stricter one. It is the backstop for
/// a session that no page looks after any more.
const IDLE_GRACE: Duration = Duration::from_secs(10 * 60);

/// How stale `last_used_at` may get before a request updates it.
const TOUCH_INTERVAL: Duration = Duration::from_secs(60);

pub(crate) const SESSION_CLAIM: &str = "session";

/// Whether the session still counts as signed in at this moment.
pub(crate) fn is_live(
    session: &session::Model,
    now: chrono::DateTime<chrono::Utc>,
    settings: &SecuritySettings,
) -> bool {
    let last_used = session.last_used_at.unwrap_or(session.created_at);
    session.revoked_at.is_none()
        && session.expires_at > now
        && now.signed_duration_since(last_used).to_std().unwrap_or_default()
            <= settings.idle_timeout() + IDLE_GRACE
}

pub(crate) async fn lookup(
    db: DatabaseConnection,
    ClientIp(address): ClientIp,
    current: CurrentUser,
) -> anyhow::Result<SessionState> {
    let settings = SecuritySettings::load(&db).await?;
    if !settings.allows(address) {
        return Ok(SessionState::AddressNotAllowed(address));
    }
    let Some(family) = current
        .data
        .as_ref()
        .and_then(|data| data.get(SESSION_CLAIM)?.as_str())
    else {
        return Ok(SessionState::Ended);
    };
    let Some(session) = session::Entity::find()
        .filter(session::Column::Family.eq(family))
        .filter(session::Column::RevokedAt.is_null())
        .one(&db)
        .await?
    else {
        return Ok(SessionState::Ended);
    };
    let now = chrono::Utc::now();
    if !is_live(&session, now, &settings) {
        return Ok(SessionState::Ended);
    }
    let Some(account) = user::Entity::find_by_id(session.user_id).one(&db).await? else {
        return Ok(SessionState::Ended);
    };

    let last_used = session.last_used_at.unwrap_or(session.created_at);
    if now.signed_duration_since(last_used).to_std().unwrap_or_default() >= TOUCH_INTERVAL {
        let touched = session::Entity::update_many()
            .col_expr(session::Column::LastUsedAt, Expr::value(now.fixed_offset()))
            .filter(session::Column::Id.eq(session.id))
            .exec(&db)
            .await;
        // Not worth failing the request; the next one tries again.
        if let Err(error) = touched {
            tracing::warn!(%error, "could not record session use");
        }
    }

    Ok(SessionState::Live(CurrentUser {
        sub: account.username,
        role: Some(account.role),
        data: current.data,
    }))
}
