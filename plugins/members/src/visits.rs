//! People who are on their way to another service and back.
//!
//! What a service tells about someone is only in the memory of the server until the person has
//! agreed to become a member, for half an hour at most.
//!
//! The site keeps a secret in the browser that begins, and sends it with the ticket that comes
//! back. So nobody can have others sign in to an account by sending them a link.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use yeollin_plugin::{JobContext, PluginResult};

use crate::{
    connections::end_unless_member,
    session::{hash_of, new_token},
    social::{Person, Service},
};

/// To sign in at the service.
const AWAY: Duration = Duration::from_secs(10 * 60);
/// To read what there is to agree to.
const DECIDING: Duration = Duration::from_secs(30 * 60);
/// To do what needed the service once more.
const CONFIRMED: Duration = Duration::from_secs(5 * 60);
/// Of each kind. More at once are not people.
const MOST: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Or to join.
    SignIn,
    /// Sign in with this service as well from now on. ID of the member.
    Connect(String),
    /// Show that it is really the member, in place of a password.
    Confirm(String),
}

pub(crate) struct Started {
    pub service: Service,
    pub return_to: String,
    pub purpose: Purpose,
    pub nonce: String,
    secret: String,
    until: Instant,
}

#[derive(Clone)]
pub(crate) struct Arrived {
    pub service: Service,
    pub purpose: Purpose,
    pub person: Person,
    secret: String,
    until: Instant,
}

impl Arrived {
    pub(crate) fn key(&self) -> String {
        self.service.key_of(&self.person.subject)
    }
}

#[derive(Default)]
struct Visits {
    started: HashMap<String, Started>,
    arrived: HashMap<String, Arrived>,
    /// The member with the time until which it counts.
    confirmed: HashMap<String, (String, Instant)>,
}

static VISITS: LazyLock<Mutex<Visits>> = LazyLock::new(Mutex::default);

/// Arrivals whose time is over stay for [`tidy`], which tells the service.
fn with<R>(f: impl FnOnce(&mut Visits) -> R) -> R {
    let mut all = VISITS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = Instant::now();
    all.started.retain(|_, own| own.until > now);
    all.confirmed.retain(|_, (_, until)| *until > now);
    f(&mut all)
}

/// The state and the nonce for the service, and the secret for the browser. Nothing if too
/// many are on their way.
pub(crate) fn begin(
    service: Service,
    return_to: String,
    purpose: Purpose,
) -> Option<[String; 3]> {
    let [state, nonce, secret] = [new_token(), new_token(), new_token()];
    let started = Started {
        service,
        return_to,
        purpose,
        nonce: nonce.clone(),
        secret: hash_of(&secret),
        until: Instant::now() + AWAY,
    };
    with(|all| {
        (all.started.len() < MOST && all.arrived.len() < MOST).then(|| {
            all.started.insert(state.clone(), started);
            [state, nonce, secret]
        })
    })
}

/// Whoever has come back with this state. Only once.
pub(crate) fn come_back(state: &str) -> Option<Started> {
    with(|all| all.started.remove(state))
}

/// Answers the ticket that the site gets.
pub(crate) fn arrive(started: Started, person: Person) -> String {
    let ticket = new_token();
    let arrived = Arrived {
        service: started.service,
        purpose: started.purpose,
        person,
        secret: started.secret,
        until: Instant::now() + DECIDING,
    };
    with(|all| all.arrived.insert(ticket.clone(), arrived));
    ticket
}

pub(crate) fn find(ticket: &str, secret: &str) -> Option<Arrived> {
    let secret = hash_of(secret);
    with(|all| {
        let own = all.arrived.get(ticket)?;
        (own.secret == secret && own.until > Instant::now()).then(|| own.clone())
    })
}

/// The ticket has done what it was for.
pub(crate) fn finish(ticket: &str) {
    with(|all| all.arrived.remove(ticket));
}

/// A value that counts once in place of the password of this member.
pub(crate) fn confirm(member_id: String) -> String {
    let token = new_token();
    with(|all| all.confirmed.insert(token.clone(), (member_id, Instant::now() + CONFIRMED)));
    token
}

pub(crate) fn is_confirmed(token: &str, member_id: &str) -> bool {
    with(|all| match all.confirmed.get(token) {
        Some((id, _)) if id == member_id => all.confirmed.remove(token).is_some(),
        _ => false,
    })
}

impl Visits {
    /// Those whose time is over, unless the same person is still deciding in another window.
    fn take_over(&mut self, now: Instant) -> Vec<Arrived> {
        let all = std::mem::take(&mut self.arrived);
        let (over, still): (HashMap<_, _>, HashMap<_, _>) =
            all.into_iter().partition(|(_, own)| own.until <= now);
        self.arrived = still;
        let deciding = |key: &str| self.arrived.values().any(|own| own.key() == key);
        over.into_values().filter(|own| !deciding(&own.key())).collect()
    }
}

/// Forget people who did not become members, and end the connection that the service has made.
pub(crate) async fn tidy(context: JobContext) -> anyhow::Result<()> {
    let work = async {
        for own in with(|all| all.take_over(Instant::now())) {
            end_unless_member(&context.db, &context.seal, &own).await?;
        }
        PluginResult::Ok(())
    };
    work.await.map_err(|error| anyhow::anyhow!("{error:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(subject: &str) -> Person {
        Person {
            subject: subject.to_string(),
            email: None,
            name: None,
            tokens: Default::default(),
        }
    }

    fn visit(subject: &str) -> (String, String) {
        let begun = begin(Service::Kakao, "https://example.com".to_string(), Purpose::SignIn);
        let [state, _, secret] = begun.unwrap();
        let started = come_back(&state).unwrap();
        assert!(come_back(&state).is_none(), "only once");
        (arrive(started, person(subject)), secret)
    }

    #[test]
    fn a_ticket_is_of_use_only_in_the_browser_that_began() {
        let (ticket, secret) = visit("visits-browser");
        assert!(find(&ticket, "another").is_none());
        assert_eq!(find(&ticket, &secret).unwrap().key(), "kakao:visits-browser");
        finish(&ticket);
        assert!(find(&ticket, &secret).is_none());
    }

    #[test]
    fn a_confirmation_counts_once_and_for_one_member() {
        let token = confirm("sky".to_string());
        assert!(!is_confirmed(&token, "rain"));
        assert!(is_confirmed(&token, "sky"));
        assert!(!is_confirmed(&token, "sky"));
    }

    #[test]
    fn nobody_is_cut_off_who_is_still_deciding() {
        let now = Instant::now();
        let arrived = |subject: &str, minutes: u64| Arrived {
            service: Service::Kakao,
            purpose: Purpose::SignIn,
            person: person(subject),
            secret: String::new(),
            until: now + Duration::from_secs(60 * minutes),
        };
        let mut visits = Visits::default();
        for (ticket, own) in
            [("a", arrived("twice", 1)), ("b", arrived("twice", 3)), ("c", arrived("once", 1))]
        {
            visits.arrived.insert(ticket.to_string(), own);
        }
        let mut over = |minutes: u64| {
            let own = visits.take_over(now + Duration::from_secs(60 * minutes));
            own.into_iter().map(|own| own.person.subject).collect::<Vec<_>>()
        };
        assert!(over(0).is_empty());
        assert_eq!(over(2), ["once"]);
        assert_eq!(over(4), ["twice"]);
    }
}
