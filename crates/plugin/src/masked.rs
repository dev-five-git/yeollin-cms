//! What lists show of people, so that nobody reads more than it takes to tell them apart.

/// An address that says little about whose it is, such as `sk***@example.com`.
pub fn masked_email(address: &str) -> String {
    let Some((name, domain)) = address.rsplit_once('@') else {
        return "***".to_string();
    };
    // At least one letter stays hidden.
    let shown = name.chars().count().saturating_sub(1).min(2);
    format!("{}***@{domain}", name.chars().take(shown).collect::<String>())
}

/// A name without its middle, such as `김*늘`.
pub fn masked_name(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    match letters.as_slice() {
        [] => String::new(),
        [_] => "*".to_string(),
        [first, _] => format!("{first}*"),
        [first, middle @ .., last] => format!("{first}{}{last}", "*".repeat(middle.len())),
    }
}

/// The last four digits of a phone number with its beginning, such as `010-****-5678`.
pub fn masked_phone(digits: &str) -> String {
    const LAST: usize = 4;
    let digits: Vec<char> = digits.chars().collect();
    let first = if digits.starts_with(&['0', '2']) { 2 } else { 3 };
    // A short one would show nearly everything.
    if digits.len() < first + LAST + 2 {
        return "****".to_string();
    }
    let part = |letters: &[char]| letters.iter().collect::<String>();
    format!("{}-****-{}", part(&digits[..first]), part(&digits[digits.len() - LAST..]))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::usual("sky@example.com", "sk***@example.com")]
    #[case::two_letters("ab@example.com", "a***@example.com")]
    #[case::one_letter("a@example.com", "***@example.com")]
    #[case::korean("하늘이@example.com", "하늘***@example.com")]
    #[case::no_address("sky", "***")]
    fn emails(#[case] address: &str, #[case] expected: &str) {
        assert_eq!(masked_email(address), expected);
    }

    #[rstest]
    #[case::three("김하늘", "김*늘")]
    #[case::two("이윤", "이*")]
    #[case::four("남궁민수", "남**수")]
    #[case::one("김", "*")]
    #[case::none("", "")]
    #[case::with_a_space("Kim Sky", "K*****y")]
    fn names(#[case] name: &str, #[case] expected: &str) {
        assert_eq!(masked_name(name), expected);
    }

    #[rstest]
    #[case::mobile("01012345678", "010-****-5678")]
    #[case::seoul("0212345678", "02-****-5678")]
    #[case::from_abroad("4915112345678", "491-****-5678")]
    #[case::short("12345678", "****")]
    fn phones(#[case] digits: &str, #[case] expected: &str) {
        assert_eq!(masked_phone(digits), expected);
    }
}
