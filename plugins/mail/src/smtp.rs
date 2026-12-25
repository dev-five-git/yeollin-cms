//! Talking to the server for mails.

use std::{future::Future, time::Duration};

use lettre::{
    message::{Mailbox, MultiPart},
    transport::smtp::{
        authentication::{Credentials, Mechanism},
        client::{AsyncSmtpConnection, TlsParameters},
        commands::{Data, Mail as From, Rcpt},
        extension::{ClientId, Extension, MailBodyParameter, MailParameter},
        response::Severity,
        Error,
    },
    Address, Message,
};
use serde::Serialize;
use vespera::Schema;

use crate::{models::servers, server::Security};

/// For each step, so that a server that says nothing does not hold up the others.
const PATIENCE: Duration = Duration::from_secs(20);
const MECHANISMS: [Mechanism; 2] = [Mechanism::Plain, Mechanism::Login];

/// Why a mail was not sent. Neither says to whom, nor what the server answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// Nobody has set up a server yet.
    NoSettings,
    /// Someone has to enter the password again, as the server has got another signing key.
    NoPassword,
    /// It was waiting when someone restored a backup, and may have been sent before.
    Restored,
    /// There is no such server.
    UnknownHost,
    /// The server cannot be reached, or not with this encryption.
    Unreachable,
    /// The server does not accept the account.
    Login,
    /// The server does not send for this sender.
    Sender,
    /// The server did not say anything for too long, or wants to be asked later.
    NoAnswer,
    UnknownAddress,
    MailboxFull,
    /// The server does not take the mail.
    Refused,
    Failed,
}

impl Reason {
    pub(crate) const ALL: [Self; 12] = [
        Self::NoSettings,
        Self::NoPassword,
        Self::Restored,
        Self::UnknownHost,
        Self::Unreachable,
        Self::Login,
        Self::Sender,
        Self::NoAnswer,
        Self::UnknownAddress,
        Self::MailboxFull,
        Self::Refused,
        Self::Failed,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::NoSettings => "noSettings",
            Self::NoPassword => "noPassword",
            Self::Restored => "restored",
            Self::UnknownHost => "unknownHost",
            Self::Unreachable => "unreachable",
            Self::Login => "login",
            Self::Sender => "sender",
            Self::NoAnswer => "noAnswer",
            Self::UnknownAddress => "unknownAddress",
            Self::MailboxFull => "mailboxFull",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }

    pub(crate) fn named(name: &str) -> Self {
        Self::ALL.into_iter().find(|reason| reason.name() == name).unwrap_or(Self::Failed)
    }

    /// Whether every other mail would fail as well.
    pub(crate) const fn is_about_the_server(self) -> bool {
        matches!(self, Self::UnknownHost | Self::Unreachable | Self::Login | Self::Sender)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    pub reason: Reason,
    /// Whether trying again is of no use.
    pub lasting: bool,
    /// What the server said, for whoever tries the settings.
    pub reply: Option<String>,
}

/// What a step is about, which decides what a refusal means.
#[derive(Clone, Copy)]
enum Step {
    Connect,
    Login,
    Sender,
    Recipient,
    Text,
}

/// A mail as it goes out.
pub(crate) struct Outgoing {
    pub to: String,
    /// Name of the sender.
    pub from_name: String,
    pub subject: String,
    pub html: String,
    pub text: String,
}

/// What the answer of a server means.
fn refusal(step: Step, code: u16, reply: &str) -> (Reason, bool) {
    let lasting = code >= 500;
    let says = |status: &str| reply.contains(status);
    let reason = match step {
        // It wants an account, whatever this was about.
        _ if code == 530 => Reason::Login,
        Step::Connect => Reason::Unreachable,
        Step::Login => Reason::Login,
        Step::Sender => Reason::Sender,
        Step::Recipient | Step::Text => {
            if code == 552 || code == 452 || says("5.2.2") || says("4.2.2") {
                Reason::MailboxFull
            } else if says("5.1.1") || says("5.1.2") || says("5.1.3") || says("5.1.10") {
                Reason::UnknownAddress
            } else if !lasting {
                Reason::NoAnswer
            } else if matches!(step, Step::Recipient) && code == 550 && !says("5.7.") {
                Reason::UnknownAddress
            } else {
                Reason::Refused
            }
        }
    };
    (reason, lasting)
}

fn failure(step: Step, error: &Error) -> Failure {
    let reply = error.to_string();
    if let Some(code) = error.status() {
        let (reason, lasting) = refusal(step, u16::from(code), &reply);
        return Failure { reason, lasting, reply: Some(reply) };
    }
    let reason = match step {
        // Such as a server that offers no way to sign in that this knows.
        Step::Login if error.is_client() => Reason::Login,
        Step::Connect | Step::Login => Reason::Unreachable,
        _ => Reason::NoAnswer,
    };
    Failure { reason, lasting: false, reply: None }
}

async fn within<T>(step: Step, work: impl Future<Output = Result<T, Error>>) -> Result<T, Failure> {
    match tokio::time::timeout(PATIENCE, work).await {
        Ok(result) => result.map_err(|error| failure(step, &error)),
        Err(_) => Err(Failure {
            reason: match step {
                Step::Connect => Reason::Unreachable,
                _ => Reason::NoAnswer,
            },
            lasting: false,
            reply: None,
        }),
    }
}

fn lasting(reason: Reason) -> Failure {
    Failure { reason, lasting: true, reply: None }
}

/// Send one mail and say goodbye.
pub(crate) async fn send(server: &servers::Model, mail: &Outgoing) -> Result<(), Failure> {
    let from: Address = server.from_address.parse().map_err(|_| lasting(Reason::Sender))?;
    let to: Address = mail.to.parse().map_err(|_| lasting(Reason::UnknownAddress))?;
    let name = Some(mail.from_name.clone()).filter(|name| !name.is_empty());
    let mut message = Message::builder()
        .from(Mailbox::new(name, from.clone()))
        .to(Mailbox::new(None, to.clone()))
        .subject(mail.subject.clone());
    if let Ok(address) = server.reply_to.parse::<Address>() {
        message = message.reply_to(Mailbox::new(None, address));
    }
    let content = MultiPart::alternative_plain_html(mail.text.clone(), mail.html.clone());
    let message = message.multipart(content).map_err(|error| {
        tracing::error!(%error, "A mail could not be put together");
        lasting(Reason::Failed)
    })?;

    let mut connection = connect(server).await?;
    let result = hand_over(&mut connection, server, from, to, &message.formatted()).await;
    // It has the mail or does not want it. Either way there is nothing more to say.
    let _ = tokio::time::timeout(PATIENCE, connection.abort()).await;
    result
}

async fn connect(server: &servers::Model) -> Result<AsyncSmtpConnection, Failure> {
    let port = u16::try_from(server.port).unwrap_or(587);
    let address = (server.host.as_str(), port);
    let found = tokio::time::timeout(PATIENCE, tokio::net::lookup_host(address)).await;
    if !found.is_ok_and(|found| found.is_ok_and(|mut all| all.next().is_some())) {
        return Err(Failure { reason: Reason::UnknownHost, lasting: false, reply: None });
    }
    let hello = server
        .from_address
        .rsplit_once('@')
        .map_or_else(ClientId::default, |(_, domain)| ClientId::Domain(domain.to_string()));
    let security = Security::of(server);
    let tls = || {
        TlsParameters::new_rustls(server.host.clone()).map_err(|error| failure(Step::Connect, &error))
    };
    let from_the_beginning = match security {
        Security::Tls => Some(tls()?),
        Security::StartTls | Security::None => None,
    };
    let connecting = AsyncSmtpConnection::connect_tokio1(
        address,
        Some(PATIENCE),
        &hello,
        from_the_beginning,
        None,
    );
    let mut connection = within(Step::Connect, connecting).await?;
    if security == Security::StartTls {
        // Fails if the server cannot do it, so that nothing goes over the line unencrypted.
        within(Step::Connect, connection.starttls(tls()?, &hello)).await?;
    }
    Ok(connection)
}

async fn hand_over(
    connection: &mut AsyncSmtpConnection,
    server: &servers::Model,
    from: Address,
    to: Address,
    message: &[u8],
) -> Result<(), Failure> {
    if !server.username.is_empty() {
        let account = Credentials::new(server.username.clone(), server.password.clone());
        within(Step::Login, connection.auth(&MECHANISMS, &account)).await?;
    }
    let mut options = vec![];
    if connection.server_info().supports_feature(Extension::EightBitMime) {
        options.push(MailParameter::Body(MailBodyParameter::EightBitMime));
    }
    let answer = within(Step::Sender, connection.command(From::new(Some(from), options))).await?;
    accepted(Step::Sender, &answer)?;
    let answer = within(Step::Recipient, connection.command(Rcpt::new(to, vec![]))).await?;
    accepted(Step::Recipient, &answer)?;
    let answer = within(Step::Text, connection.command(Data)).await?;
    accepted(Step::Text, &answer)?;
    let answer = within(Step::Text, connection.message(message)).await?;
    accepted(Step::Text, &answer)
}

fn accepted(step: Step, answer: &lettre::transport::smtp::response::Response) -> Result<(), Failure> {
    if answer.is_positive() {
        return Ok(());
    }
    let reply = answer.message().collect::<Vec<_>>().join(" ");
    let code = u16::from(answer.code());
    let (reason, _) = refusal(step, code, &reply);
    let lasting = answer.code().severity == Severity::PermanentNegativeCompletion;
    Err(Failure { reason, lasting, reply: Some(format!("{code} {reply}")) })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::nobody(Step::Recipient, 550, "5.1.1 User unknown", Reason::UnknownAddress, true)]
    #[case::nobody_without_a_status(Step::Recipient, 550, "No such user", Reason::UnknownAddress, true)]
    #[case::not_allowed(Step::Recipient, 550, "5.7.1 Relaying denied", Reason::Refused, true)]
    #[case::full(Step::Recipient, 552, "Mailbox full", Reason::MailboxFull, true)]
    #[case::full_for_now(Step::Recipient, 452, "4.2.2 Over quota", Reason::MailboxFull, false)]
    #[case::later(Step::Recipient, 451, "4.7.1 Greylisted", Reason::NoAnswer, false)]
    #[case::spam(Step::Text, 550, "Message rejected as spam", Reason::Refused, true)]
    #[case::password(Step::Login, 535, "5.7.8 Bad credentials", Reason::Login, true)]
    #[case::login_later(Step::Login, 454, "4.7.0 Temporary failure", Reason::Login, false)]
    #[case::without_an_account(Step::Sender, 530, "5.7.0 Authentication Required", Reason::Login, true)]
    #[case::sender(Step::Sender, 553, "5.7.1 Sender not owned", Reason::Sender, true)]
    fn answers_have_a_meaning(
        #[case] step: Step,
        #[case] code: u16,
        #[case] reply: &str,
        #[case] reason: Reason,
        #[case] lasting: bool,
    ) {
        assert_eq!(refusal(step, code, reply), (reason, lasting));
    }

    #[test]
    fn reasons_are_found_by_their_name() {
        for reason in Reason::ALL {
            assert_eq!(Reason::named(reason.name()), reason);
        }
        assert_eq!(Reason::named("from a later version"), Reason::Failed);
    }
}
