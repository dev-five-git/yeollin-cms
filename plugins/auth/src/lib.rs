//! Database-backed users and sessions for Yeollin CMS.
//!
//! Replaces the framework's built-in credential check. Passwords are stored as
//! Argon2 PHC hashes and refresh tokens are opaque, hashed, and revocable.

mod audit;
pub mod live;
pub mod models;
pub mod otp;
mod password_rule;
mod recovery;
pub mod routes;
pub mod security;
pub mod setup;
pub mod throttle;
pub mod token;
mod visits;

use std::time::Duration;

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, Set,
};
use yeollin_plugin::{
    yeollin_auth::hash_password, yeollin_core::Erasure, AccountPlaces, EventBus, EventError,
    JobContext,
};

pub use crate::password_rule::{weakness, Weakness};
use crate::models::{retired_username, session, user};

const ADMIN_USERNAME_VAR: &str = "YEOLLIN_ADMIN_USERNAME";
const ADMIN_PASSWORD_VAR: &str = "YEOLLIN_ADMIN_PASSWORD";

/// How often expired sessions are swept.
///
/// Rotation writes a new row on every refresh, so without a sweep the table
/// grows for the lifetime of the deployment.
pub const SESSION_PRUNE_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Enforced at every entry point, including the bootstrap administrator.
pub const MIN_PASSWORD_LEN: usize = 10;

/// Usernames are stored and compared in this form, so `Admin ` and `admin`
/// cannot become two accounts that look like one.
pub fn normalize_username(raw: &str) -> String {
    raw.trim().to_lowercase()
}

/// Whether the administrator with that username and email may have this password.
pub fn validate_password(
    password: &str,
    username: &str,
    email: Option<&str>,
) -> Result<(), String> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(format!(
            "Password must be at least {MIN_PASSWORD_LEN} characters"
        ));
    }
    match weakness(password, Some(username), email) {
        Some(Weakness::SameAsAccount) => {
            Err("Password must differ from the username and the email".to_string())
        }
        Some(Weakness::Obvious) => {
            Err("Password must not be letters that repeat or follow each other".to_string())
        }
        None => Ok(()),
    }
}

yeollin_plugin::yeollin_plugin! {
    name: "auth",
    author: "DevFive",
    title: "Admin & security",
    title_ko: "관리자·보안",
    description: "Manages administrator accounts, signing in, and two-step verification.",
    description_ko: "관리자 계정, 로그인, 2단계 인증을 관리합니다.",
    set_up: [
        yeollin_plugin::SetUpStep::required(
            "Make the first administrator with the key that the server writes to its log.",
            "서버 로그에 나오는 설치 확인 키로 첫 관리자를 만듭니다.",
        )
        .at("/setup"),
        yeollin_plugin::SetUpStep::optional(
            "Behind a proxy, set `YEOLLIN_TRUSTED_PROXIES` on the server to its address. Everyone seems to have the same IP address otherwise.",
            "앞에 프록시가 있으면 서버의 `YEOLLIN_TRUSTED_PROXIES`에 그 주소를 적습니다. 적지 않으면 모든 사람이 같은 IP로 보입니다.",
        ),
    ],
    always_in_menu: true,
    on_init: initialize,
    open_routes: ["/setup", "/setup/verify"],
    session_lookup: live::lookup,
    after_restore: end_every_session,
    needs_key: yeollin_plugin::RestoreNote::new(
        40,
        "Administrators cannot sign in with codes from an authenticator app. Have the recovery codes of that time ready, and choose [Use a recovery code] when you sign in. Without one, `auth recover-admin` on the server lets you in.",
        "관리자는 OTP 앱의 번호로 로그인할 수 없습니다. 백업할 때 쓰던 복구 코드를 먼저 준비하고, 로그인할 때 [복구 코드로 로그인]을 누르세요. 없으면 서버에서 auth recover-admin으로 풀 수 있습니다.",
    ),
    commands: [
        yeollin_plugin::PluginCommand::new(
            "recover-admin",
            "[username]  Give a locked-out administrator a temporary password",
            recovery::recover_admin,
        ),
        yeollin_plugin::PluginCommand::new(
            "allow-every-address",
            "Turn off the limit on where administrators sign in from",
            security::allow_every_address,
        ),
    ],
}

async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    seed_first_admin(&db).await?;

    // Sweep once at startup so a process that never stays up long enough to tick
    // still clears what accumulated while it was down.
    let removed = prune_expired_sessions(&db).await?;
    if removed > 0 {
        tracing::info!(removed, "Pruned expired sessions");
    }
    spawn_session_pruner(db);

    Ok(())
}

/// Delete sessions whose refresh token can no longer be exchanged.
///
/// Revoked-but-unexpired rows are kept until they expire, leaving a short window
/// in which a replayed token is still recognised and refused rather than simply
/// unknown.
pub async fn prune_expired_sessions(db: &DatabaseConnection) -> anyhow::Result<u64> {
    let outcome = session::Entity::delete_many()
        .filter(session::Column::ExpiresAt.lt(chrono::Utc::now()))
        .exec(db)
        .await?;

    Ok(outcome.rows_affected)
}

/// Forget the usernames and names of accounts that were deleted before this moment.
/// Call it once the activity log has nothing from before then. The usernames can be taken
/// again, so nothing of the site has them anymore.
pub async fn forget_deleted_accounts(
    events: &EventBus,
    accounts: &AccountPlaces,
    before: chrono::DateTime<chrono::FixedOffset>,
) -> Result<usize, EventError> {
    let over = retired_username::Column::RetiredAt.lt(before);
    let transaction = events.begin().await?;
    let db = transaction.connection();
    let own = retired_username::Entity::find().filter(over.clone()).all(db).await?;
    let usernames: Vec<String> = own.into_iter().map(|account| account.username).collect();
    accounts.forget(db, &usernames).await?;
    retired_username::Entity::delete_many().filter(over).exec(db).await?;
    transaction.commit().await?;
    Ok(usernames.len())
}

/// Someone the activity log may mention.
pub struct Person {
    pub username: String,
    /// The one they have now, or the last one of a deleted account. Accounts from
    /// before names were asked for have none.
    pub name: Option<String>,
}

/// Every account, and the deleted ones that are still remembered.
pub async fn people(db: &impl ConnectionTrait) -> Result<Vec<Person>, sea_orm::DbErr> {
    let deleted = retired_username::Entity::find().all(db).await?;
    let deleted = deleted.into_iter().map(|account| Person {
        username: account.username,
        name: account.name,
    });
    Ok(administrators(db).await?.into_iter().chain(deleted).collect())
}

/// Every account that there is now.
pub async fn administrators(db: &impl ConnectionTrait) -> Result<Vec<Person>, sea_orm::DbErr> {
    let accounts = user::Entity::find().all(db).await?;
    let person = |account: user::Model| Person { username: account.username, name: account.name };
    Ok(accounts.into_iter().map(person).collect())
}

/// Everyone signs in again after a restore. Sessions of the backup may have been ended since.
async fn end_every_session(context: JobContext, _erased: Vec<Erasure>) -> anyhow::Result<()> {
    session::Entity::delete_many().exec(&context.db).await?;
    Ok(())
}

fn spawn_session_pruner(db: DatabaseConnection) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(SESSION_PRUNE_INTERVAL);
        // The first tick completes immediately; startup already swept.
        ticker.tick().await;

        loop {
            ticker.tick().await;
            match prune_expired_sessions(&db).await {
                Ok(0) => {}
                Ok(removed) => tracing::info!(removed, "Pruned expired sessions"),
                Err(error) => tracing::warn!(%error, "Could not prune expired sessions"),
            }
        }
    });
}

/// Create the first administrator from the environment, or open setup for one.
///
/// Runs only while the table is empty, so the environment password cannot
/// silently reset an existing account or resurrect a deleted one. The password
/// is hashed immediately and never stored or compared in plaintext.
async fn seed_first_admin(db: &DatabaseConnection) -> anyhow::Result<()> {
    if user::Entity::find().count(db).await? > 0 {
        return Ok(());
    }

    let (Ok(username), Ok(password)) = (
        std::env::var(ADMIN_USERNAME_VAR),
        std::env::var(ADMIN_PASSWORD_VAR),
    ) else {
        return setup::open();
    };

    let username = normalize_username(&username);
    if username.is_empty() {
        anyhow::bail!("{ADMIN_USERNAME_VAR} must not be empty");
    }
    validate_password(&password, &username, None)
        .map_err(|reason| anyhow::anyhow!("{ADMIN_PASSWORD_VAR} rejected: {reason}"))?;

    let password_hash =
        hash_password(&password).map_err(|error| anyhow::anyhow!("{error}"))?;

    let now = chrono::Utc::now();
    user::ActiveModel {
        username: Set(username.clone()),
        password_hash: Set(password_hash),
        role: Set("admin".to_string()),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
        ..Default::default()
    }
    .insert(db)
    .await?;

    tracing::info!(%username, "Created the first administrator");
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::{Duration as Days, Utc};
    use sea_orm::Database;
    use yeollin_plugin::yeollin_core::{
        disposals, migrate_core, Disposal, DisposalReason, FORGOTTEN_ACCOUNT,
    };
    use rstest::rstest;

    use super::*;

    #[tokio::test]
    async fn the_history_of_erasures_forgets_deleted_accounts_as_well() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        let now = Utc::now().fixed_offset();
        for (username, days) in [("long-gone", 400), ("just-gone", 1)] {
            let own = retired_username::ActiveModel {
                username: Set(username.to_string()),
                name: Set(None),
                retired_at: Set(now - Days::days(days)),
            };
            own.insert(&db).await.unwrap();
            let reason = DisposalReason::Request;
            let actor = Some(username.to_string());
            let kind = "members".to_string();
            let disposal = Disposal { kind, title: None, items: 1, reason, actor };
            disposal.record(&db).await.unwrap();
        }
        let before = now - Days::days(365);
        let events = EventBus::new(db.clone(), []).unwrap();
        let accounts = AccountPlaces::default();
        for expected in [1, 0] {
            let forgotten = forget_deleted_accounts(&events, &accounts, before).await.unwrap();
            assert_eq!(forgotten, expected);
        }
        let (entries, _) = disposals(&db, 1, 20).await.unwrap();
        let actors: Vec<_> = entries.iter().map(|own| own.what.actor.as_deref()).collect();
        assert_eq!(actors, [Some("just-gone"), Some(FORGOTTEN_ACCOUNT)]);
    }

    #[test]
    fn a_username_is_trimmed_and_lowercased() {
        assert_eq!(normalize_username("  Admin "), "admin");
    }

    #[rstest]
    #[case::nine("bluedoor2", false)]
    #[case::ten("bluedoor27", true)]
    // Counted in letters: each of these takes three bytes.
    #[case::nine_syllables("파란대문을지나왔다", false)]
    #[case::ten_syllables("파란대문을지나왔습니", true)]
    #[case::digits_in_order("1234567890", false)]
    #[case::one_letter("aaaaaaaaaaaa", false)]
    #[case::a_row_of_keys("qwertyuiop", false)]
    #[case::the_username("Harin.Moon2", false)]
    #[case::the_email("blue.sea@example.com", false)]
    #[case::the_email_before_the_at("blue.sea.sky", true)]
    fn passwords(#[case] password: &str, #[case] accepted: bool) {
        let answer = validate_password(password, "harin.moon2", Some("blue.sea@example.com"));
        assert_eq!(answer.is_ok(), accepted, "{answer:?}");
    }
}
