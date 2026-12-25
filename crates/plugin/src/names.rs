//! What something is called in each language of the site.

use std::collections::BTreeMap;

use serde_json::Value;
use yeollin_core::ContentLanguages;

use crate::{PluginError, PluginResult};

const MAX_LETTERS: usize = 100;

/// By the code of the language.
pub type Names = BTreeMap<String, String>;

pub fn read(stored: &Value) -> PluginResult<Names> {
    serde_json::from_value(stored.clone()).map_err(unreadable)
}

/// For everything that a plugin stores as JSON.
pub fn unreadable(error: impl std::fmt::Display) -> PluginError {
    tracing::error!(%error, "something stored cannot be read or written");
    PluginError::internal()
}

/// `names` with what someone wrote. An empty name is removed, which the default
/// language cannot do without.
pub fn change(
    mut names: Names,
    changes: Names,
    languages: &ContentLanguages,
) -> PluginResult<Names> {
    let codes = languages.codes();
    for (code, name) in changes {
        if !codes.contains(&code) {
            return Err(PluginError::bad_request(format!(
                "`{code}` is not a language of the site"
            )));
        }
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.chars().count() > MAX_LETTERS {
            return Err(PluginError::bad_request(format!(
                "A name has at most {MAX_LETTERS} letters"
            ))
            .with_code("NAME_TOO_LONG"));
        }
        if name.is_empty() {
            names.remove(&code);
        } else {
            names.insert(code, name);
        }
    }
    if !names.contains_key(&languages.default) {
        return Err(
            PluginError::bad_request("The default language needs a name")
                .with_code("NAME_REQUIRED"),
        );
    }
    Ok(names)
}

/// Give a new default language the name of the one before it, unless someone has written
/// one. Answers whether it did.
pub fn take_over(names: &mut Names, before: &str, after: &str) -> bool {
    if names.contains_key(after) {
        return false;
    }
    let Some(name) = names.get(before).or_else(|| names.values().next()).cloned() else {
        return false;
    };
    names.insert(after.to_string(), name);
    true
}

/// The name for administrators. The site may have another default language by now.
pub fn shown<'a>(names: &'a Names, languages: &ContentLanguages) -> &'a str {
    names
        .get(&languages.default)
        .or_else(|| names.values().next())
        .map_or("", String::as_str)
}

/// The name for visitors. The default language stands in for a missing one.
pub fn shown_in<'a>(
    names: &'a Names,
    languages: &ContentLanguages,
    locale: Option<&str>,
) -> &'a str {
    let own = locale.and_then(|locale| names.get(locale));
    own.map_or_else(|| shown(names, languages), String::as_str)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use yeollin_core::ContentLanguage;

    use super::*;

    fn languages() -> ContentLanguages {
        ContentLanguages {
            others: vec![ContentLanguage {
                code: "en".to_string(),
                public: true,
            }],
            ..Default::default()
        }
    }

    fn names(pairs: &[(&str, &str)]) -> Names {
        pairs
            .iter()
            .map(|(code, name)| (code.to_string(), name.to_string()))
            .collect()
    }

    #[rstest]
    #[case::only_what_changed("en", "News", Ok(&[("en", "News"), ("ko", "공지")] as &[_]))]
    #[case::spaces("ko", "  새   소식 ", Ok(&[("en", "Notices"), ("ko", "새 소식")] as &[_]))]
    #[case::removed("en", " ", Ok(&[("ko", "공지")] as &[_]))]
    #[case::default_removed("ko", "", Err("NAME_REQUIRED"))]
    #[case::other_language("ja", "お知らせ", Err("BAD_REQUEST"))]
    #[case::too_long("ko", &"가".repeat(101), Err("NAME_TOO_LONG"))]
    fn changes_names(
        #[case] code: &str,
        #[case] name: &str,
        #[case] expected: Result<&[(&str, &str)], &str>,
    ) {
        let before = names(&[("en", "Notices"), ("ko", "공지")]);
        let after = change(before, names(&[(code, name)]), &languages());
        match expected {
            Ok(expected) => assert_eq!(after.unwrap(), names(expected)),
            Err(code) => assert_eq!(after.unwrap_err().code(), code),
        }
    }

    #[rstest]
    #[case::missing(&[("en", "Notices"), ("ko", "공지")] as &[_], "ja", Some("공지"))]
    #[case::written(&[("en", "Notices"), ("ko", "공지")] as &[_], "en", None)]
    #[case::without_the_one_before(&[("en", "Notices")] as &[_], "ja", Some("Notices"))]
    #[case::nameless(&[] as &[_], "ja", None)]
    fn a_new_default_language_takes_over_a_name(
        #[case] pairs: &[(&str, &str)],
        #[case] after: &str,
        #[case] taken: Option<&str>,
    ) {
        let before = names(pairs);
        let mut names = before.clone();
        assert_eq!(take_over(&mut names, "ko", after), taken.is_some());
        if let Some(name) = taken {
            assert_eq!(names.remove(after).as_deref(), Some(name));
        }
        assert_eq!(names, before);
    }

    #[rstest]
    #[case(&[("en", "Notices"), ("ko", "공지")] as &[_], "공지")]
    #[case::default_language_changed(&[("en", "Notices")] as &[_], "Notices")]
    #[case(&[] as &[_], "")]
    fn shows_a_name(#[case] pairs: &[(&str, &str)], #[case] expected: &str) {
        assert_eq!(shown(&names(pairs), &languages()), expected);
    }

    #[rstest]
    #[case::default(None, "공지")]
    #[case::other(Some("en"), "Notices")]
    #[case::missing(Some("ja"), "공지")]
    fn shows_a_name_to_visitors(#[case] locale: Option<&str>, #[case] expected: &str) {
        let names = names(&[("en", "Notices"), ("ko", "공지")]);
        assert_eq!(shown_in(&names, &languages(), locale), expected);
    }
}
