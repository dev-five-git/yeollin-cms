//! Who the site is: its name, logos, content language, and time zone.
//!
//! Other plugins read the same values through
//! `SettingsStore::read_persisted::<SiteSettings>(db, site::PLUGIN_NAME)`.

mod clock;
mod info;
pub mod logo;
mod routes;

use std::collections::BTreeMap;

pub use clock::Clock;
pub use info::{SiteContact, SiteTexts};
use serde::{de, Deserialize, Deserializer, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{change_languages, ContentLanguage, ContentLanguages, MissingTranslation},
    PluginError, SettingsChange,
};

pub const PLUGIN_NAME: &str = "site";
const MAX_ADMIN_NAME_CHARS: usize = 40;
/// What people call the plugin, to find its records with.
pub(crate) const TITLES: [&str; 2] = ["Site", "사이트 설정"];

/// Site identity. An empty name means setup has not named the site yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SiteSettings {
    /// The one of the default language, which `texts` has as well. Changing either of
    /// them changes both.
    pub name: String,
    /// What the admin calls itself. Empty to call it after the site.
    pub admin_name: String,
    /// Language the public API answers in when the caller names none.
    pub default_locale: String,
    /// Languages that content is translated into. The default one can be among them,
    /// for its place in the list, and is always public.
    pub languages: Vec<ContentLanguage>,
    /// What visitors get in a language that an entry is not finished in.
    pub missing_translation: MissingTranslation,
    /// IANA name, such as `Asia/Seoul`.
    pub time_zone: String,
    /// The same in every language.
    pub contact: SiteContact,
    /// By language, also those that were taken off the site.
    pub texts: BTreeMap<String, SiteTexts>,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            name: String::new(),
            admin_name: String::new(),
            default_locale: "ko".to_string(),
            languages: vec![],
            missing_translation: MissingTranslation::default(),
            time_zone: "Asia/Seoul".to_string(),
            contact: SiteContact::default(),
            texts: BTreeMap::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSiteSettings {
    name: String,
    #[serde(default)]
    admin_name: String,
    default_locale: String,
    #[serde(default)]
    languages: Vec<ContentLanguage>,
    #[serde(default)]
    missing_translation: MissingTranslation,
    time_zone: String,
    #[serde(default)]
    contact: SiteContact,
    /// Missing in settings from before the site had them.
    texts: Option<BTreeMap<String, SiteTexts>>,
}

impl SiteSettings {
    fn content_languages(&self) -> ContentLanguages {
        ContentLanguages {
            default: self.default_locale.clone(),
            others: self.languages.clone(),
            missing_translation: self.missing_translation,
        }
    }

    /// What visitors read in a language of the site. The default one stands in for
    /// whatever is empty, and the name of the site for a title that nobody has written.
    pub fn texts_in(&self, locale: &str) -> SiteTexts {
        let mut texts = self.texts.get(locale).cloned().unwrap_or_default();
        if let Some(default) = self.texts.get(&self.default_locale) {
            texts.fill(default);
        }
        if texts.search_title.is_empty() {
            texts.search_title.clone_from(&texts.name);
        }
        texts
    }

    /// Whether a language would take over something of the default one in its place.
    pub(crate) fn lacks(&self, locale: &str) -> bool {
        let own = self.texts.get(locale).cloned().unwrap_or_default();
        let mut filled = own.clone();
        if let Some(default) = self.texts.get(&self.default_locale) {
            filled.fill(default);
        }
        filled != own
    }

    /// Bring `name` and the texts in line with each other and with the languages.
    fn settle(&mut self, before: &Self) -> Result<(), PluginError> {
        let languages = self.content_languages().codes();
        let is_known = |code: &String| languages.contains(code) || before.texts.contains_key(code);
        if let Some(code) = self.texts.keys().find(|code| !is_known(code)) {
            return Err(PluginError::bad_request(format!("`{code}` is not a language of the site")));
        }
        let mut default = self.texts.remove(&self.default_locale).unwrap_or_default();
        if self.name != before.name {
            default.name.clone_from(&self.name);
        }
        if self.default_locale != before.default_locale {
            // What nobody has written in the new one would disappear from the site.
            if let Some(old) = self.texts.get(&before.default_locale) {
                default.fill(old);
            }
        }
        if default.name.is_empty() && !before.name.is_empty() {
            return Err(PluginError::bad_request("The site needs a name in the default language")
                .with_code("NAME_REQUIRED"));
        }
        self.name.clone_from(&default.name);
        self.texts.insert(self.default_locale.clone(), default);
        self.texts.retain(|_, texts| *texts != SiteTexts::default());
        Ok(())
    }
}

impl<'de> Deserialize<'de> for SiteSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let mut raw = RawSiteSettings::deserialize(deserializer)?;
        let admin_name = raw.admin_name.trim();
        if admin_name.chars().count() > MAX_ADMIN_NAME_CHARS {
            return Err(de::Error::custom(format!(
                "adminName must be at most {MAX_ADMIN_NAME_CHARS} characters"
            )));
        }
        if !is_locale(&raw.default_locale) {
            return Err(de::Error::custom(
                "defaultLocale must be a language code such as `ko` or `en-US`",
            ));
        }
        for (index, language) in raw.languages.iter().enumerate() {
            if !is_locale(&language.code) {
                return Err(de::Error::custom(format!(
                    "`{}` must be a language code such as `ko` or `en-US`",
                    language.code
                )));
            }
            if raw.languages[..index].iter().any(|other| other.code == language.code) {
                return Err(de::Error::custom(format!(
                    "`{}` is listed twice",
                    language.code
                )));
            }
        }
        for language in &mut raw.languages {
            language.public |= language.code == raw.default_locale;
        }
        let mut name = SiteTexts {
            name: raw.name,
            ..SiteTexts::default()
        };
        name.tidy().map_err(de::Error::custom)?;
        let mut texts = raw.texts.unwrap_or_else(|| {
            BTreeMap::from([(raw.default_locale.clone(), name.clone())])
        });
        for (code, texts) in &mut texts {
            if !is_locale(code) {
                return Err(de::Error::custom(format!(
                    "`{code}` must be a language code such as `ko` or `en-US`"
                )));
            }
            texts.tidy().map_err(|error| de::Error::custom(format!("{code}: {error}")))?;
        }
        texts.retain(|_, texts| *texts != SiteTexts::default());
        raw.contact.tidy().map_err(de::Error::custom)?;
        if raw.time_zone.parse::<chrono_tz::Tz>().is_err() {
            return Err(de::Error::custom(
                "timeZone must be an IANA name such as `Asia/Seoul`",
            ));
        }
        Ok(Self {
            name: name.name,
            admin_name: admin_name.to_string(),
            default_locale: raw.default_locale,
            languages: raw.languages,
            missing_translation: raw.missing_translation,
            time_zone: raw.time_zone,
            contact: raw.contact,
            texts,
        })
    }
}

/// Bring the content in line with the languages, or refuse a default language that
/// some of it is not finished in.
async fn check(change: SettingsChange<'_, SiteSettings>) -> Result<(), PluginError> {
    let SettingsChange { transaction, before, after, collections, trash, names } = change;
    if after.default_locale != before.default_locale
        && !after.languages.iter().any(|language| language.code == before.default_locale)
    {
        // What was public stays so.
        after.languages.push(ContentLanguage {
            code: before.default_locale.clone(),
            public: true,
        });
    }
    after.settle(before)?;
    let (before, after) = (before.content_languages(), after.content_languages());
    if before.default != after.default {
        names.follow(transaction.connection(), &before.default, &after.default).await?;
    }
    change_languages(transaction, collections, trash, &before, &after).await?;
    Ok(())
}

/// `ko`, `zh-Hans` with a script, or `en-US` with a region.
fn is_locale(code: &str) -> bool {
    let mut parts = code.split('-').peekable();
    let language = parts.next().is_some_and(|language| {
        (2..=3).contains(&language.len()) && language.bytes().all(|byte| byte.is_ascii_lowercase())
    });
    parts.next_if(|script| {
        let (first, rest) = script.split_at(script.len().min(1));
        script.len() == 4
            && first.bytes().all(|byte| byte.is_ascii_uppercase())
            && rest.bytes().all(|byte| byte.is_ascii_lowercase())
    });
    parts.next_if(|region| {
        region.len() == 2 && region.bytes().all(|byte| byte.is_ascii_uppercase())
    });
    language && parts.next().is_none()
}

yeollin_plugin::yeollin_plugin! {
    name: "site",
    author: "DevFive",
    title: "Site",
    title_ko: "사이트 설정",
    description: "Sets the name, contact details, languages, and time zone of the site.",
    description_ko: "사이트 이름과 연락처, 언어, 시간대를 정합니다.",
    runtime_storage: true,
    settings: SiteSettings,
    settings_check: check,
    settings_lists: { languages: "code" },
    public_api_routes: ["/public", "/logo"],
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn parse(name: &str, locale: &str, zone: &str) -> Result<SiteSettings, serde_json::Error> {
        serde_json::from_value(serde_json::json!({
            "name": name, "defaultLocale": locale, "timeZone": zone
        }))
    }

    #[test]
    fn a_name_is_trimmed_and_bounded() {
        assert_eq!(parse("  한빛문화재단 ", "ko", "Asia/Seoul").unwrap().name, "한빛문화재단");
        assert!(parse(&"가".repeat(50), "ko", "Asia/Seoul").is_ok());
        assert!(parse(&"가".repeat(51), "ko", "Asia/Seoul").is_err());
    }

    #[test]
    fn the_admin_can_have_a_name_of_its_own() {
        let parse = |name: &str| {
            serde_json::from_value::<SiteSettings>(serde_json::json!({
                "name": "한빛", "adminName": name, "defaultLocale": "ko", "timeZone": "UTC"
            }))
        };
        assert_eq!(parse(" 한빛 운영실 ").unwrap().admin_name, "한빛 운영실");
        assert!(parse(&"가".repeat(MAX_ADMIN_NAME_CHARS)).is_ok());
        assert!(parse(&"가".repeat(MAX_ADMIN_NAME_CHARS + 1)).is_err());
    }

    #[test]
    fn locales_and_zones_must_exist() {
        for locale in ["ko", "en-US", "fil", "zh-Hans", "zh-Hant-TW"] {
            assert!(parse("", locale, "UTC").is_ok(), "{locale}");
        }
        for locale in ["", "KO", "korean", "en-us", "en-", "zh-hans", "zh-TW-Hant", "한"] {
            assert!(parse("", locale, "UTC").is_err(), "{locale}");
        }
        for zone in ["", "Seoul", "UTC+9", "Asia/Nowhere"] {
            assert!(parse("", "ko", zone).is_err(), "{zone}");
        }
    }

    #[test]
    fn languages_are_listed_once() {
        let parse = |languages: &[&str]| {
            let languages: Vec<_> = languages
                .iter()
                .map(|code| serde_json::json!({ "code": code, "public": false }))
                .collect();
            serde_json::from_value::<SiteSettings>(serde_json::json!({
                "name": "", "defaultLocale": "ko", "timeZone": "UTC", "languages": languages,
            }))
        };
        assert_eq!(parse(&["en", "ja"]).unwrap().languages.len(), 2);
        let with_default = parse(&["en", "ko"]).unwrap().languages;
        assert_eq!(with_default.iter().map(|language| language.public).collect::<Vec<_>>(), [false, true]);
        for wrong in [&["en", "en"][..], &["english"]] {
            assert!(parse(wrong).is_err(), "{wrong:?}");
        }
    }

    /// A site in Korean and English that also has texts in Japanese from before.
    fn site() -> SiteSettings {
        serde_json::from_value(serde_json::json!({
            "name": "한빛문화재단", "defaultLocale": "ko", "timeZone": "Asia/Seoul",
            "languages": [{ "code": "en", "public": true }],
            "texts": {
                "ko": { "name": "한빛문화재단", "address": "서울시 종로구", "copyright": "© 한빛" },
                "en": { "name": "Hanbit Foundation", "address": "Jongno-gu, Seoul" },
                "ja": { "name": "ハンビッ文化財団" },
            },
        }))
        .unwrap()
    }

    #[test]
    fn a_site_from_before_keeps_its_name() {
        let site = parse("한빛문화재단", "en", "UTC").unwrap();
        assert_eq!(site.texts["en"].name, "한빛문화재단");
        assert!(parse("", "ko", "UTC").unwrap().texts.is_empty());
    }

    #[rstest]
    #[case::own("en", "Hanbit Foundation", "Jongno-gu, Seoul", "© 한빛")]
    #[case::default("ko", "한빛문화재단", "서울시 종로구", "© 한빛")]
    #[case::none("fr", "한빛문화재단", "서울시 종로구", "© 한빛")]
    fn the_default_language_stands_in(
        #[case] locale: &str,
        #[case] name: &str,
        #[case] address: &str,
        #[case] copyright: &str,
    ) {
        let texts = site().texts_in(locale);
        assert_eq!((texts.name.as_str(), texts.address.as_str()), (name, address));
        assert_eq!((texts.copyright.as_str(), texts.search_title.as_str()), (copyright, name));
    }

    #[rstest]
    #[case::own("Hanbit", "한빛 소개", "Hanbit")]
    #[case::default_language("", "한빛 소개", "한빛 소개")]
    #[case::name("", "", "Hanbit Foundation")]
    fn searches_get_a_title(#[case] own: &str, #[case] default: &str, #[case] expected: &str) {
        let mut site = site();
        site.texts.get_mut("en").unwrap().search_title = own.to_string();
        site.texts.get_mut("ko").unwrap().search_title = default.to_string();
        assert_eq!(site.texts_in("en").search_title, expected);
    }

    #[test]
    fn a_new_default_language_takes_over_what_it_lacks() {
        let before = site();
        let mut after = SiteSettings {
            default_locale: "en".to_string(),
            ..before.clone()
        };
        after.languages.push(ContentLanguage {
            code: "ko".to_string(),
            public: true,
        });
        after.settle(&before).unwrap();
        assert_eq!(after.name, "Hanbit Foundation");
        let english = &after.texts["en"];
        assert_eq!((english.address.as_str(), english.copyright.as_str()), ("Jongno-gu, Seoul", "© 한빛"));
        assert_eq!(after.texts["ko"], before.texts["ko"]);
    }

    #[rstest]
    #[case::some("en", true)]
    #[case::everything("fr", true)]
    #[case::default("ko", false)]
    fn tells_what_a_language_lacks(#[case] locale: &str, #[case] expected: bool) {
        let mut site = site();
        assert_eq!(site.lacks(locale), expected);
        let default = site.texts["ko"].clone();
        site.texts.entry(locale.to_string()).or_default().fill(&default);
        assert!(!site.lacks(locale));
    }

    #[rstest]
    #[case::by_the_name(|site: &mut SiteSettings| site.name = "한빛".to_string(), Ok("한빛"))]
    #[case::by_the_texts(|site: &mut SiteSettings| site.texts.get_mut("ko").unwrap().name = "한빛".to_string(), Ok("한빛"))]
    #[case::another_language(|site: &mut SiteSettings| site.texts.get_mut("en").unwrap().name.clear(), Ok("한빛문화재단"))]
    #[case::without_a_name(|site: &mut SiteSettings| site.texts.get_mut("ko").unwrap().name.clear(), Err("NAME_REQUIRED"))]
    #[case::language_from_before(|site: &mut SiteSettings| site.texts.get_mut("ja").unwrap().name = "ハンビッ".to_string(), Ok("한빛문화재단"))]
    #[case::unknown_language(|site: &mut SiteSettings| drop(site.texts.insert("fr".to_string(), SiteTexts { name: "Hanbit".to_string(), ..SiteTexts::default() })), Err("BAD_REQUEST"))]
    fn the_name_is_the_one_of_the_default_language(
        #[case] change: fn(&mut SiteSettings),
        #[case] expected: Result<&str, &str>,
    ) {
        let before = site();
        let mut after = before.clone();
        change(&mut after);
        let settled = after.settle(&before);
        match expected {
            Ok(name) => {
                settled.unwrap();
                assert_eq!((after.name.as_str(), after.texts["ko"].name.as_str()), (name, name));
            }
            Err(code) => assert_eq!(settled.unwrap_err().code(), code),
        }
    }

    #[test]
    fn the_default_is_valid() {
        let default = serde_json::to_value(SiteSettings::default()).unwrap();
        assert_eq!(
            serde_json::from_value::<SiteSettings>(default).unwrap(),
            SiteSettings::default()
        );
    }
}
