//! The session of someone who uses the admin in a browser, in cookies that no script can read.

use axum::http::{header, HeaderMap, HeaderValue};

pub const ACCESS_TOKEN: &str = "access_token";
pub const REFRESH_TOKEN: &str = "refresh_token";

/// The pages of the admin send this along when they start a session. Everyone else gets the
/// tokens in the answer, as a script or an application keeps them on its own.
const SESSION_IN: &str = "yeollin-session";

/// Whether the session belongs into cookies.
#[must_use]
pub fn are_asked_for(request: &HeaderMap) -> bool {
    request.get(SESSION_IN).is_some_and(|own| own == "cookie")
}

/// Value of a cookie of the request.
#[must_use]
pub fn read<'a>(request: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let pairs = request.get(header::COOKIE)?.to_str().ok()?.split(';');
    pairs.filter_map(|pair| pair.trim().split_once('=')).find_map(|(own, value)| (own == name).then_some(value))
}

/// Headers of an answer that keep the tokens in the browser until it is closed. Nothing says
/// how long, or the browser would write them to the disk.
#[must_use]
pub fn keep(request: &HeaderMap, access_token: &str, refresh_token: &str) -> HeaderMap {
    set(request, [(ACCESS_TOKEN, access_token), (REFRESH_TOKEN, refresh_token)], "")
}

/// Headers of an answer that take the tokens out of the browser.
#[must_use]
pub fn forget(request: &HeaderMap) -> HeaderMap {
    set(request, [(ACCESS_TOKEN, ""), (REFRESH_TOKEN, "")], "; Max-Age=0")
}

fn set(request: &HeaderMap, cookies: [(&str, &str); 2], until: &str) -> HeaderMap {
    // The server itself only speaks HTTP. A browser says with every POST what the address of
    // the page begins with, and drops a secure cookie that comes without TLS.
    let has_tls = request.get(header::ORIGIN).is_some_and(|page| page.as_bytes().starts_with(b"https://"));
    let secure = if has_tls { "; Secure" } else { "" };
    let mut answer = HeaderMap::new();
    for (name, value) in cookies {
        let cookie = format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax{secure}{until}");
        if let Ok(cookie) = HeaderValue::try_from(cookie) {
            answer.append(header::SET_COOKIE, cookie);
        }
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(headers: &[(&'static str, &'static str)]) -> HeaderMap {
        headers.iter().map(|(name, value)| (name.parse().unwrap(), HeaderValue::from_static(value))).collect()
    }

    fn cookies(answer: &HeaderMap) -> Vec<&str> {
        answer.get_all(header::SET_COOKIE).iter().map(|own| own.to_str().unwrap()).collect()
    }

    #[test]
    fn no_script_reads_the_session_and_no_disk_keeps_it() {
        assert_eq!(
            cookies(&keep(&request(&[("origin", "https://admin.example.com")]), "a.b.c", "0f")),
            [
                "access_token=a.b.c; Path=/; HttpOnly; SameSite=Lax; Secure",
                "refresh_token=0f; Path=/; HttpOnly; SameSite=Lax; Secure",
            ]
        );
        // Without TLS a browser would not take a secure one, and nobody could sign in.
        for plain in [request(&[("origin", "http://10.0.0.5:3001")]), request(&[])] {
            assert_eq!(cookies(&keep(&plain, "a", "b"))[0], "access_token=a; Path=/; HttpOnly; SameSite=Lax");
        }
    }

    #[test]
    fn leaving_takes_both_away() {
        assert_eq!(
            cookies(&forget(&request(&[]))),
            [
                "access_token=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
                "refresh_token=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
            ]
        );
    }

    #[test]
    fn a_cookie_is_found_by_its_whole_name() {
        let sent = request(&[("cookie", "refresh_token_old=no; theme=dark; refresh_token=abc")]);
        assert_eq!(read(&sent, REFRESH_TOKEN), Some("abc"));
        assert_eq!(read(&sent, ACCESS_TOKEN), None);
        assert_eq!(read(&request(&[]), REFRESH_TOKEN), None);
    }

    #[test]
    fn only_the_pages_of_the_admin_get_cookies() {
        assert!(are_asked_for(&request(&[("yeollin-session", "cookie")])));
        assert!(!are_asked_for(&request(&[])));
    }
}
