//! Keeps who signed in, who tried to, and who signed out.

use axum::http::{header, HeaderMap};
use yeollin_plugin::{Event, EventBus, EventError, PluginError};

use crate::{
    audit::{AddressRefused, SecondStepFailed, SignInFailed, SignInLocked, SignedIn, Visit},
    throttle,
};

/// Keep how a sign-in ended. Questions on the way, such as the one for a code, are
/// not an end.
pub(crate) async fn record_sign_in<T>(
    events: &EventBus,
    visit: Visit,
    outcome: &Result<T, PluginError>,
    refusal: Refusal,
) {
    let code = match outcome {
        Ok(_) => return record(events, &SignedIn(visit)).await,
        Err(error) => error.code(),
    };
    match code {
        "INVALID_CREDENTIALS" | "TEMPORARY_PASSWORD_EXPIRED" => {
            record(events, &SignInFailed(visit)).await;
        }
        "OTP_INVALID" => record(events, &SecondStepFailed(visit)).await,
        "TOO_MANY_ATTEMPTS" | "OTP_LOCKED" if refusal.is_new() => {
            record(events, &SignInLocked(visit)).await;
        }
        "ADDRESS_NOT_ALLOWED" if refusal.is_new() => {
            record(events, &AddressRefused(visit)).await;
        }
        _ => {}
    }
}

/// Someone who is shut out may go on trying as often as they like. One record for
/// each time they are shut out tells enough.
pub(crate) struct Refusal {
    pub(crate) bucket: String,
    pub(crate) minutes: u32,
}

impl Refusal {
    fn is_new(&self) -> bool {
        let once = throttle::Limit {
            failures: 1,
            minutes: self.minutes,
        };
        throttle::take(&format!("{}|refused", self.bucket), once).is_some()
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
    fn a_refusal_is_new_once() {
        let refusal = |bucket: &str| Refusal {
            bucket: bucket.to_string(),
            minutes: 5,
        };
        assert!(refusal("a visitor").is_new());
        assert!(!refusal("a visitor").is_new());
        assert!(refusal("another visitor").is_new());
    }
}
