//! Mail that plugins send.
//!
//! A plugin declares a [`MailTemplate`] for each kind of mail, with the words to begin
//! with, which administrators can change. Whoever has something to tell hands a [`Mail`]
//! to the [`Mailer`], in the transaction in which it happens. One plugin of the
//! application sends them. Without it nobody gets any, and the others work as before.

use std::{future::Future, pin::Pin, sync::Arc};

use chrono::{DateTime, Utc};
use sea_orm::{DatabaseConnection, DatabaseTransaction, TransactionTrait};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_core::{RichText, Seal};

use crate::{PluginError, WidgetText};

/// Something that is different in every mail, such as the name of a form. Templates have it
/// as `{{form-name}}`, and people read and write its name in their own language there.
#[derive(Clone, Debug)]
pub struct MailValue {
    key: &'static str,
    name: WidgetText,
    example: WidgetText,
    needed: bool,
}

impl MailValue {
    pub fn new(key: &'static str, name: WidgetText, example: WidgetText) -> Self {
        Self {
            key,
            name,
            example,
            needed: false,
        }
    }

    /// What the site is called, which is known without anyone saying it.
    pub fn site_name() -> Self {
        Self::new(
            Self::SITE_NAME,
            WidgetText::new("Site name", "사이트 이름"),
            WidgetText::new("Example site", "예시 사이트"),
        )
    }

    pub const SITE_NAME: &'static str = "site-name";

    /// The mail is of no use without it, so nobody can save a text that leaves it out.
    #[must_use]
    pub fn needed(mut self) -> Self {
        self.needed = true;
        self
    }

    pub fn key(&self) -> &'static str {
        self.key
    }

    pub fn name(&self) -> &WidgetText {
        &self.name
    }

    /// What mails that someone sends to try the template have instead.
    pub fn example(&self) -> &WidgetText {
        &self.example
    }

    pub fn is_needed(&self) -> bool {
        self.needed
    }
}

/// What a template says until someone changes it.
#[derive(Clone, Copy, Debug)]
pub struct FirstWords {
    pub subject: &'static str,
    /// HTML that [`RichText`] keeps as it is.
    pub body: &'static str,
}

/// A kind of mail.
#[derive(Clone, Debug)]
pub struct MailTemplate {
    name: &'static str,
    title: WidgetText,
    note: WidgetText,
    en: FirstWords,
    ko: FirstWords,
    values: Vec<MailValue>,
    in_default_language: bool,
    hears: Option<HearOfMail>,
    again_at: Option<AgainAt>,
}

/// Where a plugin lets people send its mails again, such as with another text. It hands in a
/// new one with the same `about` then.
#[derive(Clone, Debug)]
pub struct AgainAt {
    /// A page of the admin. The `person` of the mail follows, as in `/forms?id=`.
    pub page: &'static str,
    /// What the history of mails says of one that failed, and that another has replaced.
    pub replaced: WidgetText,
    /// What it says once the text is gone there, but not at the plugin.
    pub possible: WidgetText,
}

impl MailTemplate {
    /// `name` is how the plugin asks for it, such as `forms-received`. `note` tells
    /// administrators who gets it and when.
    pub fn new(
        name: &'static str,
        title: WidgetText,
        note: WidgetText,
        en: FirstWords,
        ko: FirstWords,
    ) -> Self {
        Self {
            name,
            title,
            note,
            en,
            ko,
            values: vec![],
            in_default_language: false,
            hears: None,
            again_at: None,
        }
    }

    /// Let the history of mails lead to where people send these again.
    #[must_use]
    pub fn sent_again_at(mut self, place: AgainAt) -> Self {
        self.again_at = Some(place);
        self
    }

    /// See [`Self::sent_again_at()`].
    pub fn again_at(&self) -> Option<&AgainAt> {
        self.again_at.as_ref()
    }

    /// Hear what becomes of each of these mails that has an `about`.
    #[must_use]
    pub fn heard_by(mut self, hears: HearOfMail) -> Self {
        self.hears = Some(hears);
        self
    }

    /// Always send it in the default language of the site, such as to administrators, whose
    /// language nobody knows. Translations are only of use once another one is the default.
    #[must_use]
    pub fn in_default_language(mut self) -> Self {
        self.in_default_language = true;
        self
    }

    /// Offer another value, after those before.
    #[must_use]
    pub fn with(mut self, value: MailValue) -> Self {
        self.values.push(value);
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn title(&self) -> &WidgetText {
        &self.title
    }

    pub fn note(&self) -> &WidgetText {
        &self.note
    }

    /// Nothing for languages that no plugin brings words in.
    pub fn first_words(&self, locale: &str) -> Option<FirstWords> {
        match locale {
            "en" => Some(self.en),
            "ko" => Some(self.ko),
            _ => None,
        }
    }

    pub fn values(&self) -> &[MailValue] {
        &self.values
    }

    /// See [`Self::in_default_language()`].
    pub fn is_in_default_language(&self) -> bool {
        self.in_default_language
    }
}

/// Every template of the installed plugins, in the order they were registered.
#[derive(Clone, Debug, Default)]
pub struct MailTemplates(Arc<Vec<MailTemplate>>);

impl MailTemplates {
    /// # Panics
    ///
    /// When two plugins declare the same name.
    pub fn new(templates: Vec<MailTemplate>) -> Self {
        for (index, template) in templates.iter().enumerate() {
            assert!(
                templates[..index].iter().all(|other| other.name != template.name),
                "the template `{}` of mails is declared twice",
                template.name
            );
        }
        Self(Arc::new(templates))
    }

    pub fn iter(&self) -> impl Iterator<Item = &MailTemplate> {
        self.0.iter()
    }

    pub fn get(&self, name: &str) -> Option<&MailTemplate> {
        self.iter().find(|template| template.name == name)
    }

    /// Tell the plugin that handed in a mail what became of it. Does nothing if it does not
    /// want to know, or is not in the application anymore.
    ///
    /// A plugin that fails changes nothing of its own, and only the log has it. Whoever sends
    /// mails has to remember that one is gone, or it would go out again and again.
    pub async fn tell(
        &self,
        db: &DatabaseTransaction,
        template: &str,
        about: Option<&str>,
        outcome: MailOutcome,
    ) -> Result<(), PluginError> {
        let hears = self.get(template).and_then(|template| template.hears);
        let (Some(hears), Some(about)) = (hears, about) else { return Ok(()) };
        let own = db.begin().await?;
        match hears(&own, about, outcome).await {
            Ok(()) => own.commit().await?,
            Err(error) => {
                tracing::error!(?error, template, ?outcome, "A plugin did not hear of its mail");
                own.rollback().await?;
            }
        }
        Ok(())
    }
}

/// What became of a mail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailOutcome {
    /// The server has taken it. Whether it arrived is not known.
    Sent,
    /// Nobody tries it again, unless an administrator asks for that. With the reason, as the
    /// history of mails has it, such as `noAnswer`.
    Failed(&'static str),
    /// It had failed, and an administrator sends it again.
    Again,
}

/// Hears of a mail by its `about`, in the transaction that writes down what became of it.
pub type HearOfMail = for<'a> fn(
    &'a DatabaseTransaction,
    &'a str,
    MailOutcome,
)
    -> Pin<Box<dyn Future<Output = Result<(), PluginError>> + Send + 'a>>;

/// What stands for a value in one mail.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum MailText {
    /// Every character as it is.
    Plain(String),
    Formatted(RichText),
    /// Address of a page, which people can open from the mail.
    Link(String),
    /// A page of the admin, such as `/forms/submissions`.
    AdminPage(String),
}

/// A mail for one person.
#[derive(Clone, Debug)]
pub struct Mail {
    /// Name of a [`MailTemplate`].
    pub template: &'static str,
    /// Address.
    pub to: String,
    /// Language of the person. The default one of the site if nobody has finished the
    /// template in it, or if visitors cannot see it yet.
    pub locale: Option<String>,
    pub values: Vec<(&'static str, MailText)>,
    /// When it is of no use anymore, such as with a link that works for half an hour. Nobody
    /// can send such a mail again by hand.
    pub until: Option<DateTime<Utc>>,
    /// Random ID of the person at the plugin that sends it, for [`Mailer::forget`]. Not for
    /// mails to administrators.
    pub person: Option<String>,
    /// Random ID of what it tells, for [`MailTemplate::heard_by`].
    pub about: Option<String>,
}

/// Takes a mail as part of a transaction, and sends it once that is done.
pub type TakeMail = for<'a> fn(
    &'a DatabaseTransaction,
    Mail,
)
    -> Pin<Box<dyn Future<Output = Result<(), PluginError>> + Send + 'a>>;

/// Forgets every mail to someone, by the `person` of the mails.
pub type ForgetMails = for<'a> fn(
    &'a DatabaseTransaction,
    &'a str,
)
    -> Pin<Box<dyn Future<Output = Result<(), PluginError>> + Send + 'a>>;

/// Whether mails can go out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum MailState {
    Ready,
    /// Nobody has set up a server yet.
    NotSetUp,
    /// Someone has to enter the password of the server again.
    NeedsPassword,
}

/// Tells whether mails can go out now. They are taken in any case.
pub type TellMailState = for<'a> fn(
    &'a DatabaseConnection,
    &'a Seal,
)
    -> Pin<Box<dyn Future<Output = Result<MailState, PluginError>> + Send + 'a>>;

/// What the plugin that sends the mails of all others does for them.
#[derive(Clone, Copy)]
pub struct MailCarrier {
    pub take: TakeMail,
    pub forget: ForgetMails,
    pub state: TellMailState,
}

/// Where plugins hand in their mails.
#[derive(Clone, Copy, Default)]
pub struct Mailer(Option<MailCarrier>);

impl Mailer {
    pub fn new(carrier: Option<MailCarrier>) -> Self {
        Self(carrier)
    }

    /// Whether the application has a plugin that sends mails.
    pub fn is_there(&self) -> bool {
        self.0.is_some()
    }

    /// Have a mail sent if the transaction succeeds. Does nothing if nobody sends mails.
    pub async fn send(&self, db: &DatabaseTransaction, mail: Mail) -> Result<(), PluginError> {
        match self.0 {
            Some(carrier) => (carrier.take)(db, mail).await,
            None => Ok(()),
        }
    }

    /// Delete every mail to someone from the history, also those to an address that the person
    /// had before, and those that still wait. For plugins that erase what they know.
    pub async fn forget(&self, db: &DatabaseTransaction, person: &str) -> Result<(), PluginError> {
        match self.0 {
            Some(carrier) => (carrier.forget)(db, person).await,
            None => Ok(()),
        }
    }

    /// Nothing if nobody sends mails.
    pub async fn state(
        &self,
        db: &DatabaseConnection,
        seal: &Seal,
    ) -> Result<Option<MailState>, PluginError> {
        match self.0 {
            Some(carrier) => (carrier.state)(db, seal).await.map(Some),
            None => Ok(None),
        }
    }
}
