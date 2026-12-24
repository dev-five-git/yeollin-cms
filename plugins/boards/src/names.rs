//! What something is called in each language of the site.

use std::collections::BTreeMap;

use serde_json::Value;
use yeollin_plugin::{yeollin_core::ContentLanguages, PluginError, PluginResult};

const MAX_LETTERS: usize = 100;

/// By the code of the language.
pub(crate) type Names = BTreeMap<String, String>;

pub(crate) fn read(stored: &Value) -> PluginResult<Names> {
    serde_json::from_value(stored.clone()).map_err(unreadable)
}

pub(crate) fn unreadable(error: impl std::fmt::Display) -> PluginError {
    tracing::error!(%error, "a board cannot be read or written");
    PluginError::internal()
}

/// `names` with what someone wrote. An empty name is removed, which the default
/// language cannot do without.
pub(crate) fn change(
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

/// The name for administrators. The site may have another default language by now.
pub(crate) fn shown<'a>(names: &'a Names, languages: &ContentLanguages) -> &'a str {
    names
        .get(&languages.default)
        .or_else(|| names.values().next())
        .map_or("", String::as_str)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use yeollin_plugin::yeollin_core::ContentLanguage;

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
    #[case(&[("en", "Notices"), ("ko", "공지")] as &[_], "공지")]
    #[case::default_language_changed(&[("en", "Notices")] as &[_], "Notices")]
    #[case(&[] as &[_], "")]
    fn shows_a_name(#[case] pairs: &[(&str, &str)], #[case] expected: &str) {
        assert_eq!(shown(&names(pairs), &languages()), expected);
    }
}
