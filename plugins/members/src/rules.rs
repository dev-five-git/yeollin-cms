//! What people can enter when they join.

use yeollin_plugin::yeollin_core::is_email;

/// Counted in letters. Short enough to remember, and long enough with the lock.
pub(crate) const MIN_PASSWORD_CHARS: usize = 10;
/// Hashing longer ones only costs time.
const MAX_PASSWORD_CHARS: usize = 128;
const USERNAME_CHARS: std::ops::RangeInclusive<usize> = 4..=32;
const MAX_NAME_CHARS: usize = 50;
const MAX_SLUG_LEN: usize = 50;
const MAX_EMAIL_LEN: usize = 254;
const PHONE_DIGITS: std::ops::RangeInclusive<usize> = 8..=15;
/// Rows of the keyboard that people type from one end to the other.
const ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];

/// Why something cannot be saved. Sites have their own words for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Problem {
    Missing,
    Format,
    TooLong,
    TooShort,
    /// Anyone would try it first.
    Obvious,
    /// It is the username or the email.
    SameAsAccount,
    /// Someone else has it.
    Taken,
    /// Another row of the same file has it.
    Repeated,
    /// It is about something that has changed since.
    Outdated,
    /// The day is over already.
    Past,
}

impl Problem {
    /// As sites get it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Format => "format",
            Self::TooLong => "tooLong",
            Self::TooShort => "tooShort",
            Self::Obvious => "obvious",
            Self::SameAsAccount => "sameAsAccount",
            Self::Taken => "taken",
            Self::Repeated => "repeated",
            Self::Outdated => "outdated",
            Self::Past => "past",
        }
    }
}

/// As it is compared and stored. Older sites may have had capital letters.
pub(crate) fn username(text: &str) -> Result<String, Problem> {
    let username = text.trim().to_lowercase();
    if username.is_empty() {
        return Err(Problem::Missing);
    }
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-".contains(&byte);
    if !username.bytes().all(plain) {
        return Err(Problem::Format);
    }
    match username.len() {
        length if length < *USERNAME_CHARS.start() => Err(Problem::TooShort),
        length if length > *USERNAME_CHARS.end() => Err(Problem::TooLong),
        _ => Ok(username),
    }
}

pub(crate) fn name(text: &str) -> Result<String, Problem> {
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match name.chars().count() {
        0 => Err(Problem::Missing),
        length if length > MAX_NAME_CHARS => Err(Problem::TooLong),
        _ => Ok(name),
    }
}

/// What sites know a kind of members by. Nobody can change it later.
pub(crate) fn slug(text: &str) -> Result<String, Problem> {
    let slug = text.trim();
    if slug.is_empty() {
        return Err(Problem::Missing);
    }
    if slug.len() > MAX_SLUG_LEN {
        return Err(Problem::TooLong);
    }
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    if !slug.bytes().all(plain) || slug.split('-').any(str::is_empty) {
        return Err(Problem::Format);
    }
    Ok(slug.to_string())
}

/// Something that an administrator writes, in as many lines as it takes.
pub(crate) fn text(text: &str, most: usize) -> Result<String, Problem> {
    let text = text.trim();
    match text.chars().count() {
        0 => Err(Problem::Missing),
        length if length > most => Err(Problem::TooLong),
        _ => Ok(text.to_string()),
    }
}

/// As the person writes it. Compare [`email_key`]s.
pub(crate) fn email(text: &str) -> Result<String, Problem> {
    let email = text.trim();
    if email.is_empty() {
        return Err(Problem::Missing);
    }
    if email.len() > MAX_EMAIL_LEN {
        return Err(Problem::TooLong);
    }
    if !is_email(email) {
        return Err(Problem::Format);
    }
    Ok(email.to_string())
}

/// The same for every way to write an address.
pub(crate) fn email_key(email: &str) -> String {
    email.trim().to_lowercase()
}

/// Digits only, so that people find it however they write it. Nothing if it is left out.
pub(crate) fn phone(text: &str) -> Result<Option<String>, Problem> {
    let written: String =
        text.chars().filter(|letter| !letter.is_whitespace() && !"-.()".contains(*letter)).collect();
    if written.is_empty() {
        return Ok(None);
    }
    // The same number as people write it in Korea.
    let digits = match written.strip_prefix("+82") {
        Some(rest) => format!("0{}", rest.trim_start_matches('0')),
        None => written.trim_start_matches('+').to_string(),
    };
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) || !PHONE_DIGITS.contains(&digits.len()) {
        return Err(Problem::Format);
    }
    Ok(Some(digits))
}

/// Whether someone may have this password with that username and email.
pub(crate) fn password(
    password: &str,
    username: Option<&str>,
    email: Option<&str>,
) -> Result<(), Problem> {
    match password.chars().count() {
        0 => return Err(Problem::Missing),
        length if length < MIN_PASSWORD_CHARS => return Err(Problem::TooShort),
        length if length > MAX_PASSWORD_CHARS => return Err(Problem::TooLong),
        _ => {}
    }
    let plain = password.to_lowercase();
    let own = [username.map(str::to_lowercase), email.map(email_key)];
    let local = email.and_then(|email| email.split_once('@')).map(|(local, _)| local.to_lowercase());
    if own.into_iter().chain([local]).flatten().any(|text| text == plain) {
        return Err(Problem::SameAsAccount);
    }
    match is_obvious(&plain) {
        true => Err(Problem::Obvious),
        false => Ok(()),
    }
}

/// The same few letters again and again, or one after the other.
fn is_obvious(password: &str) -> bool {
    let letters: Vec<char> = password.chars().collect();
    let repeats = (1..=4).any(|length| {
        letters.iter().zip(letters.iter().skip(length)).all(|(letter, later)| letter == later)
    });
    let runs = |step: i64| {
        letters.windows(2).all(|pair| {
            let (from, to) = (i64::from(u32::from(pair[0])), i64::from(u32::from(pair[1])));
            // Zero comes after nine.
            let around = pair[0].is_ascii_digit() && pair[1].is_ascii_digit() && from - to == 9 * step;
            to - from == step || around
        })
    };
    let backwards: String = letters.iter().rev().collect();
    let keys = ROWS.concat();
    repeats || runs(1) || runs(-1) || [password, &backwards].iter().any(|text| keys.contains(*text))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::plain(" general ", Ok("general"))]
    #[case::two_words("school-2", Ok("school-2"))]
    #[case::missing("", Err(Problem::Missing))]
    #[case::capital("General", Err(Problem::Format))]
    #[case::underscore("my_kind", Err(Problem::Format))]
    #[case::hyphen_at_the_end("kind-", Err(Problem::Format))]
    #[case::two_hyphens("my--kind", Err(Problem::Format))]
    fn slugs(#[case] text: &str, #[case] expected: Result<&str, Problem>) {
        assert_eq!(slug(text), expected.map(str::to_string));
    }

    #[rstest]
    #[case::plain(" spam ", Ok("spam"))]
    #[case::two_lines("one\n\ntwo", Ok("one\n\ntwo"))]
    #[case::only_space(" \n ", Err(Problem::Missing))]
    #[case::as_long_as_it_can_be("가나다라마바사아자차", Ok("가나다라마바사아자차"))]
    #[case::too_long("가나다라마바사아자차카", Err(Problem::TooLong))]
    fn words_of_administrators(#[case] written: &str, #[case] expected: Result<&str, Problem>) {
        assert_eq!(text(written, 10), expected.map(str::to_string));
    }

    #[rstest]
    #[case::plain("sky1004", Ok("sky1004"))]
    #[case::of_an_older_site(" Sky_10-04 ", Ok("sky_10-04"))]
    #[case::shortest("abcd", Ok("abcd"))]
    #[case::missing("  ", Err(Problem::Missing))]
    #[case::short("abc", Err(Problem::TooShort))]
    #[case::long("a234567890123456789012345678901234", Err(Problem::TooLong))]
    #[case::korean("하늘하늘", Err(Problem::Format))]
    #[case::an_email("sky@example.com", Err(Problem::Format))]
    fn usernames(#[case] text: &str, #[case] expected: Result<&str, Problem>) {
        assert_eq!(username(text), expected.map(str::to_string));
    }

    #[rstest]
    #[case::korean(" 김  하늘 ", Ok("김 하늘"))]
    #[case::missing(" ", Err(Problem::Missing))]
    fn names(#[case] text: &str, #[case] expected: Result<&str, Problem>) {
        assert_eq!(name(text), expected.map(str::to_string));
    }

    #[rstest]
    #[case::as_written(" Sky@Example.com ", Ok("Sky@Example.com"))]
    #[case::missing("", Err(Problem::Missing))]
    #[case::no_domain("sky@", Err(Problem::Format))]
    fn emails(#[case] text: &str, #[case] expected: Result<&str, Problem>) {
        assert_eq!(email(text), expected.map(str::to_string));
        assert_eq!(email_key(" Sky@Example.com "), "sky@example.com");
    }

    #[rstest]
    #[case::left_out(" ", Ok(None))]
    #[case::hyphens("010-1234-5678", Ok(Some("01012345678")))]
    #[case::from_abroad("+82 10 1234 5678", Ok(Some("01012345678")))]
    #[case::from_abroad_with_zero("+82-010-1234-5678", Ok(Some("01012345678")))]
    #[case::of_another_country("+1 (415) 555-0100", Ok(Some("14155550100")))]
    #[case::short("1234", Err(Problem::Format))]
    #[case::letters("010-ABCD-5678", Err(Problem::Format))]
    fn phones(#[case] text: &str, #[case] expected: Result<Option<&str>, Problem>) {
        assert_eq!(phone(text), expected.map(|digits| digits.map(str::to_string)));
    }

    #[rstest]
    #[case::good("blue-door 27", Ok(()))]
    #[case::korean("하늘을나는고래열마리", Ok(()))]
    #[case::missing("", Err(Problem::Missing))]
    #[case::nine("bluedoor2", Err(Problem::TooShort))]
    #[case::digits("1234567890", Err(Problem::Obvious))]
    #[case::digits_and_on("123456789012", Err(Problem::Obvious))]
    #[case::digits_down("9876543210", Err(Problem::Obvious))]
    #[case::letters("abcdefghijk", Err(Problem::Obvious))]
    #[case::one_letter("aaaaaaaaaa", Err(Problem::Obvious))]
    #[case::two_letters("1212121212", Err(Problem::Obvious))]
    #[case::a_word_again("love1love1love1", Ok(()))]
    #[case::three_letters("abcabcabcabc", Err(Problem::Obvious))]
    #[case::a_row_of_keys("QWERTYUIOP", Err(Problem::Obvious))]
    #[case::a_row_backwards("poiuytrewq", Err(Problem::Obvious))]
    #[case::the_username("Sky-is-blue", Err(Problem::SameAsAccount))]
    #[case::the_email("sky.blue.sea@example.com", Err(Problem::SameAsAccount))]
    #[case::the_email_before_the_at("sky.blue.sea", Err(Problem::SameAsAccount))]
    fn passwords(#[case] text: &str, #[case] expected: Result<(), Problem>) {
        let checked = password(text, Some("sky-is-blue"), Some("Sky.Blue.Sea@example.com"));
        assert_eq!(checked, expected);
    }
}
