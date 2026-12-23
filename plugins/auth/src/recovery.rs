//! Server command that lets a locked-out administrator back in.
//!
//! Other people are helped from the Users page. This is for the case where no
//! administrator can reach it, so it asks for nothing but access to the server.

use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};
use yeollin_plugin::{yeollin_auth::hash_password, CommandContext};

use crate::models::user;
use crate::routes::{otp, revoke_sessions};
use crate::{audit, normalize_username, token};

/// How long a temporary password can be used for.
const TEMPORARY_PASSWORD_DAYS: i64 = 7;

/// Give an administrator a temporary password and turn off two-step verification.
pub async fn recover_admin(context: CommandContext) -> anyhow::Result<()> {
    // Hashing takes a while, and the server cannot write during the transaction.
    let password = token::generate_temporary_password();
    let password_hash = hash_password(&password).map_err(|error| anyhow::anyhow!("{error}"))?;

    let mut transaction = context.events.begin().await?;

    let administrators = user::Entity::find()
        .filter(user::Column::Role.eq("admin"))
        .order_by_asc(user::Column::Username)
        .all(transaction.connection())
        .await?;
    let account = choose(administrators, context.args.first().map(String::as_str))?;
    let user_id = account.id;
    let username = account.username.clone();

    let now = chrono::Utc::now();
    let expires_at = now + chrono::Duration::days(TEMPORARY_PASSWORD_DAYS);

    let mut changed: user::ActiveModel = account.into();
    changed.password_hash = Set(password_hash);
    changed.password_expires_at = Set(Some(expires_at.into()));
    changed.updated_at = Set(now.into());
    otp::disconnect(&mut changed);
    changed.update(transaction.connection()).await?;
    otp::delete_recovery_codes(transaction.connection(), user_id).await?;
    revoke_sessions(transaction.connection(), user_id).await?;

    transaction
        .emit(&audit::AdminRecovered {
            username: username.clone(),
        })
        .await?;
    transaction.commit().await?;

    println!(
        "Username:            {username}\n\
         Temporary password:  {password}\n\n\
         Sign in with it by {} UTC and choose a new password.\n\
         Two-step verification is off and every session of this account has ended.",
        expires_at.format("%Y-%m-%d %H:%M")
    );
    Ok(())
}

/// The named administrator, or the only one there is.
fn choose(
    mut administrators: Vec<user::Model>,
    username: Option<&str>,
) -> anyhow::Result<user::Model> {
    let names = administrators
        .iter()
        .map(|account| account.username.as_str())
        .collect::<Vec<_>>()
        .join(", ");

    match username.map(normalize_username) {
        _ if administrators.is_empty() => {
            anyhow::bail!("there is no administrator yet; start the server and open /setup")
        }
        Some(username) => administrators
            .into_iter()
            .find(|account| account.username == username)
            .ok_or_else(|| {
                anyhow::anyhow!("`{username}` is not an administrator; administrators: {names}")
            }),
        None if administrators.len() == 1 => Ok(administrators.remove(0)),
        None => anyhow::bail!("name the administrator to recover: {names}"),
    }
}
