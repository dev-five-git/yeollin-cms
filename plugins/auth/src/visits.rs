//! Keeps who signed in, who tried to, and who signed out.

use std::net::IpAddr;

use axum::http::{header, HeaderMap};
use yeollin_plugin::{Event, EventBus, EventError, PluginError};

use crate::{
    audit::{AddressRefused, SecondStepFailed, SignInFailed, SignInLocked, SignedIn, Visit},
    throttle,
};

/// Someone who gets nowhere may go on trying as often as they like, with a new
/// username each time. One record in five minutes tells enough. The time is the same
/// on every site, because the activity log says it with the record.
const ONCE: throttle::Limit = throttle::Limit {
    failures: 1,
    minutes: 5,
};

/// Whether this did not happen in the last five minutes.
fn is_new(what: &str, who: &str, address: IpAddr) -> bool {
    // Usernames are in small letters, so none of them makes a key like this.
    throttle::take(&format!("ONCE|{what}|{who}|{address}"), ONCE).is_some()
}

/// Keep how a sign-in ended. Questions on the way, such as the one for a code, are
/// not an end.
pub(crate) async fn record_sign_in<T>(
    events: &EventBus,
    visit: Visit,
    address: IpAddr,
    outcome: &Result<T, PluginError>,
) {
    let code = match outcome {
        Ok(_) => return record(events, &SignedIn(visit)).await,
        Err(error) => error.code(),
    };
    // Records of nobody known are all the same, as they do not tell what was typed.
    let who = visit.username.clone().unwrap_or_default();
    match code {
        "INVALID_CREDENTIALS" | "TEMPORARY_PASSWORD_EXPIRED"
            if !who.is_empty() || is_new("failed", "", address) =>
        {
            record(events, &SignInFailed(visit)).await;
        }
        "OTP_INVALID" => record(events, &SecondStepFailed(visit)).await,
        "TOO_MANY_ATTEMPTS" | "OTP_LOCKED" if is_new("locked", &who, address) => {
            record(events, &SignInLocked(visit)).await;
        }
        "ADDRESS_NOT_ALLOWED" if is_new("refused", "", address) => {
            record(events, &AddressRefused(visit)).await;
        }
        _ => {}
    }
}

/// A record that cannot be written must not keep anyone from working.
pub(crate) async fn record(events: &EventBus, event: &impl Event) {
    if let Err(error) = write(events, event).await {
        tracing::error!(%error, "could not keep a record of a visit");
    }
}

async fn write(events: &EventBus, event: &impl Event) -> Result<(), EventError> {
    let mut transaction = events.begin().await?;
    transaction.emit(event).await?;
    transaction.commit().await
}

/// Browser and system, such as `Chrome · Windows`, if the request tells.
pub(crate) fn browser(headers: &HeaderMap) -> Option<String> {
    let agent = headers.get(header::USER_AGENT)?.to_str().ok()?;
    // Most browsers also claim to be the ones further down.
    let names = [
        ("Whale/", "Whale"),
        ("SamsungBrowser/", "Samsung Internet"),
        ("Edg", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("FxiOS/", "Firefox"),
        ("CriOS/", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ];
    let systems = [
        ("Windows", "Windows"),
        ("Android", "Android"),
        ("iPhone", "iOS"),
        ("iPad", "iPadOS"),
        ("Macintosh", "macOS"),
        ("CrOS", "ChromeOS"),
        ("Linux", "Linux"),
    ];
    let find = |known: &[(&str, &'static str)]| {
        known.iter().find(|(mark, _)| agent.contains(mark)).map(|(_, name)| *name)
    };
    let known: Vec<_> = [find(&names), find(&systems)].into_iter().flatten().collect();
    (!known.is_empty()).then(|| known.join(" · "))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::chrome("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36", Some("Chrome · Windows"))]
    #[case::edge("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0", Some("Edge · Windows"))]
    #[case::whale("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Whale/4.35.0.0 Safari/537.36", Some("Whale · macOS"))]
    #[case::samsung("Mozilla/5.0 (Linux; Android 16; SM-S938N) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/29.0 Chrome/136.0.0.0 Mobile Safari/537.36", Some("Samsung Internet · Android"))]
    #[case::iphone("Mozilla/5.0 (iPhone; CPU iPhone OS 26_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1", Some("Safari · iOS"))]
    #[case::firefox("Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0", Some("Firefox · Linux"))]
    #[case::a_script("curl/8.17.0", None)]
    fn a_browser_goes_by_its_own_name(#[case] agent: &str, #[case] expected: Option<&str>) {
        let headers = HeaderMap::from_iter([(header::USER_AGENT, agent.parse().unwrap())]);
        assert_eq!(browser(&headers).as_deref(), expected);
    }

    #[test]
    fn the_same_is_new_once_for_each_address() {
        let [office, home] = ["203.0.113.24", "198.51.100.17"].map(|ip| ip.parse().unwrap());
        assert!(is_new("locked", "haneul", office));
        assert!(!is_new("locked", "haneul", office));
        assert!(is_new("locked", "haneul", home));
        assert!(is_new("locked", "doyun", office));
        assert!(is_new("refused", "haneul", office));
    }
}
