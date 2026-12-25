//! What the site says about itself: in its footer, and to search engines.

use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::yeollin_core::is_email;

const MAX_PHONE_CHARS: usize = 50;
const MAX_EMAIL_CHARS: usize = 254;
const REGISTRATION_DIGITS: usize = 10;

/// In one language. Everything can be empty, but the name in the default language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SiteTexts {
    /// Of the site.
    pub name: String,
    /// The organization or company behind the site.
    pub organization: String,
    pub representative: String,
    pub address: String,
    pub copyright: String,
    /// Anything else for the footer. It can have several lines.
    pub note: String,
    /// For search engines.
    pub search_title: String,
    pub search_description: String,
}

impl SiteTexts {
    /// Each with its name and how many letters it can have.
    fn each(&mut self) -> [(&'static str, &mut String, usize); 8] {
        [
            ("name", &mut self.name, 50),
            ("organization", &mut self.organization, 100),
            ("representative", &mut self.representative, 50),
            ("address", &mut self.address, 200),
            ("copyright", &mut self.copyright, 200),
            ("note", &mut self.note, 1000),
            ("searchTitle", &mut self.search_title, 100),
            ("searchDescription", &mut self.search_description, 300),
        ]
    }

    /// Without spaces that nobody sees. Fails with what is too long.
    pub(crate) fn tidy(&mut self) -> Result<(), String> {
        for (name, text, most) in self.each() {
            *text = match name {
                "note" => text.replace("\r\n", "\n").trim().to_string(),
                _ => one_line(text),
            };
            check_length(name, text, most)?;
        }
        Ok(())
    }

    /// Take over from `other` what is empty.
    pub(crate) fn fill(&mut self, other: &Self) {
        let mut other = other.clone();
        for ((_, own, _), (_, other, _)) in self.each().into_iter().zip(other.each()) {
            if own.is_empty() {
                *own = std::mem::take(other);
            }
        }
    }
}

/// The same in every language. Everything can be empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SiteContact {
    /// However people write it, such as `02-123-4567~8`.
    pub phone: String,
    pub fax: String,
    pub email: String,
    /// Of a business or of another organization in Korea, such as `123-45-67890`.
    pub registration_number: String,
}

impl SiteContact {
    /// Written the usual way. Fails with what is not right.
    pub(crate) fn tidy(&mut self) -> Result<(), String> {
        for (name, text) in [("phone", &mut self.phone), ("fax", &mut self.fax)] {
            *text = one_line(text);
            check_length(name, text, MAX_PHONE_CHARS)?;
        }
        self.email = self.email.trim().to_string();
        check_length("email", &self.email, MAX_EMAIL_CHARS)?;
        if !self.email.is_empty() && !is_email(&self.email) {
            return Err("email must be an email address".to_string());
        }
        self.registration_number = registration_number(&self.registration_number)?;
        Ok(())
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn check_length(name: &str, text: &str, most: usize) -> Result<(), String> {
    if text.chars().count() > most {
        return Err(format!("{name} must be at most {most} characters"));
    }
    Ok(())
}

/// With its hyphens, whether someone has written them or not.
fn registration_number(text: &str) -> Result<String, String> {
    let digits: String = text
        .chars()
        .filter(|letter| *letter != '-' && !letter.is_whitespace())
        .collect();
    if digits.is_empty() {
        return Ok(digits);
    }
    if digits.len() != REGISTRATION_DIGITS || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("registrationNumber must have {REGISTRATION_DIGITS} digits"));
    }
    Ok(format!("{}-{}-{}", &digits[..3], &digits[3..5], &digits[5..]))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::with_hyphens("123-45-67890", Some("123-45-67890"))]
    #[case::digits(" 1234567890 ", Some("123-45-67890"))]
    #[case::spaces("123 45 67890", Some("123-45-67890"))]
    #[case::none(" ", Some(""))]
    #[case::too_short("123-45-6789", None)]
    #[case::letters("123-45-6789a", None)]
    #[case::other_digits("１２３４５６７８９０", None)]
    fn writes_registration_numbers_the_usual_way(
        #[case] text: &str,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(registration_number(text).ok().as_deref(), expected);
    }

    #[rstest]
    #[case::everything("02-123-4567~8", "02-123-4569", "help@example.org", true)]
    #[case::nothing("", "", "", true)]
    #[case::two_numbers("02-123-4567, 031-123-4567 (야간)", "", "", true)]
    #[case::no_address("", "", "help@example", false)]
    #[case::too_long(&"1".repeat(51), "", "", false)]
    fn takes_phone_numbers_as_people_write_them(
        #[case] phone: &str,
        #[case] fax: &str,
        #[case] email: &str,
        #[case] expected: bool,
    ) {
        let mut contact = SiteContact {
            phone: phone.to_string(),
            fax: fax.to_string(),
            email: email.to_string(),
            ..SiteContact::default()
        };
        assert_eq!(contact.tidy().is_ok(), expected);
        assert!(!expected || contact.phone == phone);
    }

    #[test]
    fn only_the_note_has_lines() {
        let mut texts = SiteTexts {
            address: " 서울시\n종로구 ".to_string(),
            note: "\r\n평일 9시~18시\r\n점심 12시~13시\n".to_string(),
            ..SiteTexts::default()
        };
        texts.tidy().unwrap();
        assert_eq!(texts.address, "서울시 종로구");
        assert_eq!(texts.note, "평일 9시~18시\n점심 12시~13시");
        texts.note = "가".repeat(1001);
        assert!(texts.tidy().unwrap_err().starts_with("note"));
    }

    #[test]
    fn only_takes_over_what_is_empty() {
        let mut texts = SiteTexts {
            name: "Hanbit".to_string(),
            ..SiteTexts::default()
        };
        texts.fill(&SiteTexts {
            name: "한빛".to_string(),
            address: "서울시".to_string(),
            ..SiteTexts::default()
        });
        assert_eq!((texts.name.as_str(), texts.address.as_str()), ("Hanbit", "서울시"));
        assert!(texts.note.is_empty());
    }
}
