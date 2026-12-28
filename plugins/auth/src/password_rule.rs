//! Passwords that people who guess would try first, for administrators and members alike.
//! The admin has the same rule in `packages/app/src/lib/password-rule.ts`.

/// Rows of the keyboard that people type from one end to the other.
const ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];

/// Why a password that is long enough is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weakness {
    /// Anyone would try it first.
    Obvious,
    /// It is the username or the email.
    SameAsAccount,
}

/// What is wrong with a password of the account with that username and email.
pub fn weakness(password: &str, username: Option<&str>, email: Option<&str>) -> Option<Weakness> {
    let plain = password.to_lowercase();
    let username = username.map(|username| username.trim().to_lowercase());
    let email = email.map(|email| email.trim().to_lowercase());
    let local =
        email.as_deref().and_then(|email| email.split_once('@')).map(|(local, _)| local.to_string());
    if [username, local, email].into_iter().flatten().any(|own| own == plain) {
        return Some(Weakness::SameAsAccount);
    }
    is_obvious(&plain).then_some(Weakness::Obvious)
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
