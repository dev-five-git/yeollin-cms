//! A mail to see whether everything works, mounted at `/api/mail/test`.

use axum::{Extension, Json};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use site::SiteSettings;
use vespera::Schema;
use yeollin_plugin::{
    masked_email,
    yeollin_core::{is_email, RichText},
    Authorize, CurrentUser, EventBus, MailTemplates, PluginError, Seal, SettingsStore,
};

use super::checked;
use crate::{
    audit::Tested,
    deliver::{examples, outgoing},
    server::{changed, saved, SaveMailSettingsRequest},
    smtp::{send, Reason},
    template::{find, MailFields, Words},
};

/// Words of a template that may not be saved yet.
#[derive(Deserialize, Schema)]
pub struct MailWordsToTry {
    /// ID of the template.
    pub id: String,
    pub locale: String,
    /// The subject.
    pub title: String,
    pub fields: MailFields,
}

#[derive(Deserialize, Schema)]
pub struct TestMailRequest {
    /// Address.
    pub to: String,
    /// Changes that are not saved yet.
    pub settings: Option<SaveMailSettingsRequest>,
    /// A short note when left out.
    pub template: Option<MailWordsToTry>,
}

#[derive(Debug, Serialize, Schema)]
pub struct TestMailResponse {
    /// Whether the server has taken the mail.
    pub sent: bool,
    pub reason: Option<Reason>,
    /// What the server said about it.
    pub reply: Option<String>,
}

/// Send one mail at once, with what is on screen. The history does not have it, but the
/// activity log does.
#[vespera::route(post, tags = ["mail"])]
pub async fn send_test_mail(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(all): Extension<MailTemplates>,
    Extension(seal): Extension<Seal>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<TestMailRequest>,
) -> Result<Json<TestMailResponse>, PluginError> {
    current.require_role("admin")?;
    let to = request.to.trim().to_string();
    if !is_email(&to) {
        return Err(PluginError::bad_request("`to` must be an email address")
            .with_code("INVALID_ADDRESS"));
    }
    let before = saved(&db, &seal).await?;
    if before.is_none() && request.settings.is_none() {
        return Err(PluginError::conflict("Nobody has set up a server for mails yet")
            .with_code("NO_SETTINGS"));
    }
    let server = changed(before.as_ref(), request.settings.unwrap_or_default(), &current.sub)?;
    let site = SettingsStore::read_persisted::<SiteSettings>(&db, "site").await?;
    let (words, filling, title) = match request.template {
        Some(own) => {
            let template = find(&all, &own.id)?;
            let (subject, fields) = checked(template, &own.title, &own.fields, true)?;
            let filling = examples(template, &own.locale);
            let words = Words { locale: own.locale, subject, body: fields.body };
            (words, filling, Some(template.title().clone()))
        }
        None => (note(&site.default_locale), vec![], None),
    };
    let mail = outgoing(&server, &site, &to, words, filling);
    let failure = send(&server, &mail).await.err();
    let reason = failure.as_ref().map(|failure| failure.reason);
    let mut transaction = events.begin().await?;
    let recipient = masked_email(&to);
    transaction.emit(&Tested { actor: current.sub, recipient, title, reason }).await?;
    transaction.commit().await?;
    Ok(Json(TestMailResponse {
        sent: failure.is_none(),
        reason,
        reply: failure.and_then(|failure| failure.reply),
    }))
}

fn note(locale: &str) -> Words {
    let (locale, subject, body) = if locale == "ko" {
        (
            "ko",
            "[{{site-name}}] 테스트 메일",
            "<p>이 메일이 보이면 메일 설정이 잘 된 것입니다.</p><p>관리자 화면에서 테스트로 보냈습니다.</p>",
        )
    } else {
        (
            "en",
            "[{{site-name}}] Test mail",
            "<p>If you can read this, the mail settings work.</p><p>Someone sent it from the admin to try them.</p>",
        )
    };
    Words {
        locale: locale.to_string(),
        subject: subject.to_string(),
        body: RichText::from_html(body),
    }
}
