//! Sending the mails that wait.

use std::time::Duration;

use chrono::Utc;
use site::SiteSettings;
use yeollin_plugin::{
    names::unreadable, JobContext, MailTemplate, MailText, MailValue, PluginResult, SettingsStore,
};

use crate::{
    message::{clean, due, is_over, note},
    models::{messages, servers},
    server::saved,
    smtp::{send, Failure, Outgoing, Reason},
    template::{repository, words_for, Words},
    words::{body, page, plain, subject, Filling},
};

/// Between two looks at the mails that wait.
pub(crate) const PAUSE: Duration = Duration::from_secs(5);
/// How many go out in one go.
const MOST: u64 = 50;

pub(crate) async fn run(context: JobContext) -> anyhow::Result<()> {
    work(context).await.map_err(|error| anyhow::anyhow!("{error:?}"))
}

async fn work(context: JobContext) -> PluginResult<()> {
    let JobContext { db, images, mail_templates, .. } = context;
    clean(&db, Utc::now()).await?;
    let waiting = due(&db, Utc::now(), MOST).await?;
    if waiting.is_empty() {
        return Ok(());
    }
    let repository = repository(db.clone(), images);
    // Something that every mail has in common, such as a server that is off.
    let mut common = None;
    let server = saved(&db).await?;
    if server.is_none() {
        common = Some(lasting(Reason::NoSettings));
    }
    for message in waiting {
        let now = Utc::now();
        if let Some(failure) = &common {
            note(&db, &message, Err(failure), now).await?;
            continue;
        }
        let Some(server) = &server else { continue };
        let result = match mail_templates.get(&message.template) {
            _ if is_over(&message, now) => Err(lasting(Reason::NoAnswer)),
            // The plugin is not in the application anymore.
            None => Err(lasting(Reason::Failed)),
            Some(template) => {
                let site = SettingsStore::read_persisted::<SiteSettings>(&db, "site").await?;
                let words =
                    words_for(&repository, &db, template, message.locale.as_deref()).await?;
                let mail = filled(server, &site, &message, words)?;
                send(server, &mail).await
            }
        };
        if let Err(failure) = &result {
            // Without the address and what the server says of it.
            tracing::warn!(
                id = %message.id,
                template = %message.template,
                attempt = message.attempts + 1,
                reason = failure.reason.name(),
                lasting = failure.lasting,
                "A mail was not sent"
            );
        }
        note(&db, &message, result.as_ref().copied(), Utc::now()).await?;
        common = result.err().filter(|failure| failure.reason.is_about_the_server());
    }
    Ok(())
}

fn lasting(reason: Reason) -> Failure {
    Failure { reason, lasting: true, reply: None }
}

fn filled(
    server: &servers::Model,
    site: &SiteSettings,
    message: &messages::Model,
    words: Words,
) -> PluginResult<Outgoing> {
    let values = message.values.clone().unwrap_or_default();
    let filling: Filling = serde_json::from_value(values).map_err(unreadable)?;
    Ok(outgoing(server, site, &message.recipient, words, filling))
}

/// A mail with everything in its place.
pub(crate) fn outgoing(
    server: &servers::Model,
    site: &SiteSettings,
    to: &str,
    words: Words,
    mut filling: Filling,
) -> Outgoing {
    let Words { locale, subject: title, body: text } = words;
    let site_name = site.texts_in(&locale).name;
    filling.push((MailValue::SITE_NAME.to_string(), MailText::Plain(site_name.clone())));
    let html = body(&text, &filling, &server.admin_url);
    Outgoing {
        to: to.to_string(),
        from_name: match server.from_name.as_str() {
            "" => site_name,
            name => name.to_string(),
        },
        subject: subject(&title, &filling, &server.admin_url),
        text: plain(&html),
        html: page(&html, &locale),
    }
}

/// What stands for the values when someone tries a template.
pub(crate) fn examples(template: &MailTemplate, locale: &str) -> Filling {
    let known = template.values().iter().filter(|value| value.key() != MailValue::SITE_NAME);
    known
        .map(|value| {
            let example = value.example();
            let text = if locale.starts_with("ko") { &example.ko } else { &example.en };
            (value.key().to_string(), MailText::Plain(text.clone()))
        })
        .collect()
}
