//! Addresses of rules, in the form that they are kept and compared in.

use percent_encoding::{
    percent_decode_str, percent_encode, utf8_percent_encode, CONTROLS, NON_ALPHANUMERIC,
};
use yeollin_plugin::{AdminPages, PluginError, PluginResult};

const MAX_ADDRESS_BYTES: usize = 2_048;

/// What the server itself answers, so no rule can.
const RESERVED: &[&str] = &["/api", "/health", "/favicon.ico"];
const RESERVED_BELOW: &[&str] = &[
    "/api/",
    "/_next/",
    "/static/",
    "/@",
    "/__vite_hmr",
    "/node_modules/",
    "/src/",
    "/df/",
];

/// Checks an old address, and gives the form to keep it in.
pub(crate) fn source(admin_pages: &AdminPages, typed: &str) -> PluginResult<String> {
    let path = own_path(typed).filter(|_| !typed.contains(['?', '#'])).ok_or_else(|| {
        PluginError::bad_request("The old address must be a path such as /old-page, without ? or #")
            .with_code("SOURCE_INVALID")
    })?;
    if path == "/" {
        return Err(PluginError::bad_request("The first page cannot lead somewhere else")
            .with_code("SOURCE_HOME"));
    }
    if RESERVED.contains(&path.as_str())
        || RESERVED_BELOW.iter().any(|prefix| path.starts_with(prefix))
    {
        return Err(PluginError::bad_request("The server answers this address itself")
            .with_code("SOURCE_RESERVED"));
    }
    if admin_pages.contains(&path) {
        return Err(PluginError::bad_request("The admin has a page at this address")
            .with_code("SOURCE_ADMIN_PAGE"));
    }
    Ok(path)
}

/// Checks a new address: a path of this server, or one of another over HTTPS.
pub(crate) fn destination(typed: &str) -> PluginResult<String> {
    let elsewhere = typed.strip_prefix("https://").is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        is_plain(typed) && !host.is_empty() && !host.contains('@') && !host.starts_with('.')
    });
    if elsewhere || own_path(typed).is_some() {
        Ok(readable(typed))
    } else {
        Err(PluginError::bad_request("The new address must be a path or an https address")
            .with_code("DESTINATION_INVALID"))
    }
}

/// The path that an address has on this server, without what comes after it. A
/// slash at its end makes no difference.
pub(crate) fn own_path(address: &str) -> Option<String> {
    let path = readable(address.split(['?', '#']).next().unwrap_or_default());
    if !is_plain(address) || !path.starts_with('/') || path.contains("//") || path.contains("..") {
        return None;
    }
    Some(match path.strip_suffix('/') {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => path,
    })
}

/// The one form for all ways to write an address. Letters are as people read them,
/// although browsers send and copy those outside of ASCII encoded. What would mean
/// something else without its encoding keeps it, such as a slash or a space.
pub(crate) fn readable(address: &str) -> String {
    let mut form = String::with_capacity(address.len());
    let mut rest = address;
    while let Some(start) = rest.find('%') {
        form.push_str(&rest[..start]);
        rest = &rest[start..];
        let encoded = encoded_length(rest);
        if encoded == 0 {
            form.push('%');
            rest = &rest[1..];
            continue;
        }
        let bytes: Vec<u8> = percent_decode_str(&rest[..encoded]).collect();
        for chunk in bytes.utf8_chunks() {
            for letter in chunk.valid().chars() {
                if stands_for_itself(letter) {
                    form.push(letter);
                } else {
                    let bytes = letter.to_string().into_bytes();
                    form.extend(percent_encode(&bytes, NON_ALPHANUMERIC));
                }
            }
            form.extend(percent_encode(chunk.invalid(), NON_ALPHANUMERIC));
        }
        rest = &rest[encoded..];
    }
    form.push_str(rest);
    form
}

/// How far encoded letters go at the start of a text.
fn encoded_length(text: &str) -> usize {
    let (letters, _) = text.as_bytes().as_chunks();
    3 * letters
        .iter()
        .take_while(|[sign, high, low]| {
            *sign == b'%' && high.is_ascii_hexdigit() && low.is_ascii_hexdigit()
        })
        .count()
}

fn stands_for_itself(letter: char) -> bool {
    if letter.is_ascii() {
        letter.is_ascii_alphanumeric() || "-._~".contains(letter)
    } else {
        !letter.is_control() && !letter.is_whitespace()
    }
}

/// An address that fits into a header.
pub(crate) fn encoded(address: &str) -> String {
    utf8_percent_encode(address, CONTROLS).to_string()
}

fn is_plain(address: &str) -> bool {
    address.len() <= MAX_ADDRESS_BYTES
        && !address.contains(|letter: char| {
            letter == '\\' || letter.is_control() || letter.is_whitespace()
        })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::plain("/old", Ok("/old"))]
    #[case::slash_at_the_end("/old/", Ok("/old"))]
    #[case::as_read("/공지/여름", Ok("/공지/여름"))]
    #[case::as_copied("/%EA%B3%B5%EC%A7%80", Ok("/공지"))]
    #[case::lowercase("/%ea%b3%b5%ec%a7%80", Ok("/공지"))]
    #[case::partly_copied("/공지/%EA%B3%B5", Ok("/공지/공"))]
    #[case::encoded_space("/old%20page", Ok("/old%20page"))]
    #[case::encoded_space_and_letters("/old%20%EA%B3%B5", Ok("/old%20공"))]
    #[case::encoded_slash("/old%2fpage", Ok("/old%2Fpage"))]
    #[case::encoded_for_no_reason("/%6Fld%2Dpage", Ok("/old-page"))]
    #[case::only_a_percent_sign("/100%", Ok("/100%"))]
    #[case::invisible_space("/old%C2%A0page", Ok("/old%C2%A0page"))]
    #[case::not_utf8("/%FF", Ok("/%FF"))]
    #[case::below_nothing_reserved("/apis", Ok("/apis"))]
    #[case::empty("", Err("SOURCE_INVALID"))]
    #[case::no_slash("old", Err("SOURCE_INVALID"))]
    #[case::another_host("//old", Err("SOURCE_INVALID"))]
    #[case::two_slashes_at_the_end("/old//", Err("SOURCE_INVALID"))]
    #[case::whole_address("https://example.com/old", Err("SOURCE_INVALID"))]
    #[case::query("/old?x=1", Err("SOURCE_INVALID"))]
    #[case::fragment("/old#x", Err("SOURCE_INVALID"))]
    #[case::up("/../old", Err("SOURCE_INVALID"))]
    #[case::hidden_up("/%2E%2E/old", Err("SOURCE_INVALID"))]
    #[case::spaces_around(" /old ", Err("SOURCE_INVALID"))]
    #[case::backslash("/old\\page", Err("SOURCE_INVALID"))]
    #[case::first_page("/", Err("SOURCE_HOME"))]
    #[case::api("/api", Err("SOURCE_RESERVED"))]
    #[case::below_the_api("/api/users", Err("SOURCE_RESERVED"))]
    #[case::asset("/_next/static/app.js", Err("SOURCE_RESERVED"))]
    #[case::admin("/signin", Err("SOURCE_ADMIN_PAGE"))]
    #[case::hidden_api("/%61pi/users", Err("SOURCE_RESERVED"))]
    #[case::hidden_admin("/%73ignin", Err("SOURCE_ADMIN_PAGE"))]
    #[case::admin_with_a_slash("/signin/", Err("SOURCE_ADMIN_PAGE"))]
    fn old_addresses_are_paths_that_nothing_else_answers(
        #[case] typed: &str,
        #[case] expected: Result<&str, &str>,
    ) {
        let admin_pages = AdminPages::new(["/signin".to_string()]);
        let checked = source(&admin_pages, typed);
        let checked = checked.as_deref().map_err(PluginError::code);
        assert_eq!(checked, expected);
    }

    #[rstest]
    #[case::path("/new", true)]
    #[case::first_page("/", true)]
    #[case::slash_at_the_end("/new/", true)]
    #[case::query_and_fragment("/new?id=3#top", true)]
    #[case::other_letters("/새-주소", true)]
    #[case::elsewhere("https://example.com/new?from=legacy", true)]
    #[case::only_a_host("https://example.com", true)]
    #[case::not_encrypted("http://example.com", false)]
    #[case::no_scheme("docs.example.com", false)]
    #[case::no_host("https://", false)]
    #[case::credentials("https://me@example.com", false)]
    #[case::another_host("//example.com", false)]
    #[case::hidden_host("/\\example.com", false)]
    #[case::space("/new path", false)]
    #[case::space_before(" /new", false)]
    fn new_addresses_are_paths_or_encrypted(#[case] typed: &str, #[case] accepted: bool) {
        assert_eq!(destination(typed).is_ok(), accepted);
    }

    #[test]
    fn a_header_has_only_ascii_letters() {
        assert_eq!(encoded("/새?q=a%20b#끝"), "/%EC%83%88?q=a%20b#%EB%81%9D");
    }
}
