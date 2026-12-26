//! Another password: with the one before, or with a link in a mail.

use chrono::{Duration, Utc};
use sea_orm::{ColumnTrait, ConnectionTrait, DatabaseTransaction, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set};
use yeollin_auth::hash_password;
use yeollin_plugin::{Mail, MailText, Mailer, PluginError, PluginResult};

use crate::{
    leaving::sign_out,
    mails,
    models::{accounts, logins, resets},
    rules::email_key,
    session::{hash_of, new_token},
    settings::MemberSettings,
    social::Service,
};

const USEFUL: Duration = Duration::minutes(30);
/// For one member. Asking more often looks the same from outside.
const MOST_PER_HOUR: u64 = 3;

pub(crate) async fn hashed(password: String) -> PluginResult<String> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|_| PluginError::internal())?
        .map_err(|_| PluginError::internal())
}

/// Send a link if a member has this address. Whoever asks never learns whether one does.
pub(crate) async fn send_link(
    db: &DatabaseTransaction,
    mailer: Mailer,
    settings: &MemberSettings,
    email: &str,
    language: Option<String>,
) -> PluginResult<()> {
    let own = accounts::Column::EmailKey.eq(email_key(email));
    let Some(member) = accounts::Entity::find().filter(own).one(db).await? else {
        return Ok(());
    };
    let logins = logins::Entity::find()
        .filter(logins::Column::MemberId.eq(&member.id))
        .order_by_asc(logins::Column::Id)
        .all(db)
        .await?;
    // Whoever only signs in with a service would get a password that nobody asks for.
    let services: Vec<_> = logins
        .iter()
        .filter(|_| member.password_hash.is_none())
        .filter_map(|login| Service::named(&login.provider))
        .collect();
    let has_page = !services.is_empty() || !settings.reset_url.is_empty();
    let Some(address) = member.email.filter(|_| has_page) else {
        return Ok(());
    };
    let now = Utc::now();
    let recent = resets::Entity::find()
        .filter(resets::Column::MemberId.eq(&member.id))
        .filter(resets::Column::CreatedAt.gt(now - Duration::hours(1)))
        .count(db)
        .await?;
    if recent >= MOST_PER_HOUR {
        return Ok(());
    }
    let token = new_token();
    let until = now + USEFUL;
    resets::Entity::insert(resets::ActiveModel {
        member_id: Set(member.id.clone()),
        token_hash: Set(hash_of(&token)),
        created_at: Set(now.into()),
        expires_at: Set(until.into()),
        // Only counts, as nobody gets this link.
        used_at: Set((!services.is_empty()).then(|| now.into())),
        ..Default::default()
    })
    .exec_without_returning(db)
    .await?;
    let locale = language.or(member.language);
    let korean = locale.as_deref().is_none_or(|code| code.starts_with("ko"));
    let nameless = if korean { "회원" } else { "member" };
    let name = MailText::Plain(member.name.unwrap_or_else(|| nameless.to_string()));
    let mail = if services.is_empty() {
        let joint = if settings.reset_url.contains('?') { '&' } else { '?' };
        let link = format!("{}{joint}token={token}", settings.reset_url);
        Mail {
            template: mails::RESET,
            to: address,
            locale,
            values: vec![(mails::NAME, name), (mails::LINK, MailText::Link(link))],
            until: Some(until),
            person: Some(member.id),
            about: None,
        }
    } else {
        let titles = services.into_iter().map(Service::title);
        let titles: Vec<_> = titles.map(|own| if korean { own.ko } else { own.en }).collect();
        Mail {
            template: mails::SOCIAL,
            to: address,
            locale,
            values: vec![(mails::NAME, name), (mails::SERVICES, MailText::Plain(titles.join(", ")))],
            until: None,
            person: Some(member.id),
            about: None,
        }
    };
    mailer.send(db, mail).await
}

/// The member that a link was sent to, while it works.
pub(crate) async fn member_of_link(
    db: &impl ConnectionTrait,
    token: &str,
) -> PluginResult<accounts::Model> {
    let over = || {
        PluginError::bad_request("This link has been used or is too old").with_code("RESET_OVER")
    };
    let link = resets::Entity::find()
        .filter(resets::Column::TokenHash.eq(hash_of(token)))
        .filter(resets::Column::UsedAt.is_null())
        .filter(resets::Column::ExpiresAt.gt(Utc::now()))
        .one(db)
        .await?
        .ok_or_else(over)?;
    accounts::Entity::find_by_id(link.member_id)
        .filter(accounts::Column::LeftAt.is_null())
        .one(db)
        .await?
        .ok_or_else(over)
}

/// Store another password. Every link stops working, and so does a lock.
pub(crate) async fn change(
    db: &impl ConnectionTrait,
    member_id: &str,
    password_hash: String,
) -> PluginResult<()> {
    accounts::Entity::update_many()
        .set(accounts::ActiveModel {
            password_hash: Set(Some(password_hash)),
            failures: Set(0),
            locked_until: Set(None),
            ..Default::default()
        })
        .filter(accounts::Column::Id.eq(member_id))
        .exec(db)
        .await?;
    end_links(db, member_id).await?;
    sign_out(db, member_id).await
}

/// No link that was sent before works anymore. The one of an address that the person has
/// given up may be read by someone else.
pub(crate) async fn end_links(db: &impl ConnectionTrait, member_id: &str) -> PluginResult<()> {
    resets::Entity::update_many()
        .set(resets::ActiveModel { used_at: Set(Some(Utc::now().into())), ..Default::default() })
        .filter(resets::Column::MemberId.eq(member_id))
        .filter(resets::Column::UsedAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}
