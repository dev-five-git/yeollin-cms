//! Who the site is: its name, logos, content language, and time zone.
//!
//! Other plugins read the same values through
//! `SettingsStore::read_persisted::<SiteSettings>(db, site::PLUGIN_NAME)`.

pub mod logo;
mod routes;

use serde::{de, Deserialize, Deserializer, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    sea_orm::DatabaseTransaction,
    yeollin_core::{has_content, ContentLanguage, ContentLanguages},
    PluginError,
};

pub const PLUGIN_NAME: &str = "site";
const MAX_NAME_CHARS: usize = 50;
const MAX_ADMIN_NAME_CHARS: usize = 40;
/// What people call the plugin, to find its records with.
pub(crate) const TITLES: [&str; 2] = ["Site", "사이트 설정"];

/// Site identity. An empty name means setup has not named the site yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SiteSettings {
    pub name: String,
    /// What the admin calls itself. Empty to call it after the site.
    pub admin_name: String,
    /// Language the public API answers in when the caller names none.
    pub default_locale: String,
    /// Languages that content is translated into.
    pub languages: Vec<ContentLanguage>,
    /// IANA name, such as `Asia/Seoul`.
    pub time_zone: String,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            name: String::new(),
            admin_name: String::new(),
            default_locale: "ko".to_string(),
            languages: vec![],
            time_zone: "Asia/Seoul".to_string(),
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
    time_zone: String,
}

impl<'de> Deserialize<'de> for SiteSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = RawSiteSettings::deserialize(deserializer)?;
        let name = raw.name.trim();
        if name.chars().count() > MAX_NAME_CHARS {
            return Err(de::Error::custom(format!(
                "name must be at most {MAX_NAME_CHARS} characters"
            )));
        }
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
            if raw.languages[..index].iter().any(|other| other.code == language.code)
                || language.code == raw.default_locale
            {
                return Err(de::Error::custom(format!(
                    "`{}` is listed twice",
                    language.code
                )));
            }
        }
        if raw.time_zone.parse::<chrono_tz::Tz>().is_err() {
            return Err(de::Error::custom(
                "timeZone must be an IANA name such as `Asia/Seoul`",
            ));
        }
        Ok(Self {
            name: name.to_string(),
            admin_name: admin_name.to_string(),
            default_locale: raw.default_locale,
            languages: raw.languages,
            time_zone: raw.time_zone,
        })
    }
}

/// Keep the default language while there is content.
///
/// Entries do not say which language they are in, because it is the default one.
/// Another default would turn every Korean text into an English one.
async fn check(db: &DatabaseTransaction, site: &SiteSettings) -> Result<(), PluginError> {
    let current = ContentLanguages::load(db).await?;
    if site.default_locale != current.default && has_content(db).await? {
        return Err(PluginError::conflict(format!(
            "The default language stays `{}`, because existing content is written in it",
            current.default
        ))
        .with_code("DEFAULT_LANGUAGE_IN_USE"));
    }
    Ok(())
}

/// `ko`, or `en-US` with a region.
fn is_locale(code: &str) -> bool {
    let (language, region) = match code.split_once('-') {
        Some((language, region)) => (language, Some(region)),
        None => (code, None),
    };
    (2..=3).contains(&language.len())
        && language.bytes().all(|byte| byte.is_ascii_lowercase())
        && region.is_none_or(|region| {
            region.len() == 2 && region.bytes().all(|byte| byte.is_ascii_uppercase())
        })
}

yeollin_plugin::yeollin_plugin! {
    name: "site",
    author: "DevFive",
    title: "Site",
    title_ko: "사이트 설정",
    description: "Sets the name, default language, and time zone of the site.",
    description_ko: "사이트 이름, 기본 언어, 시간대를 정합니다.",
    runtime_storage: true,
    settings: SiteSettings,
    settings_check: check,
    settings_lists: { languages: "code" },
    public_api_routes: ["/public", "/logo"],
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(name: &str, locale: &str, zone: &str) -> Result<SiteSettings, serde_json::Error> {
        serde_json::from_value(serde_json::json!({
            "name": name, "defaultLocale": locale, "timeZone": zone
        }))
    }

    #[test]
    fn a_name_is_trimmed_and_bounded() {
        assert_eq!(parse("  한빛문화재단 ", "ko", "Asia/Seoul").unwrap().name, "한빛문화재단");
        assert!(parse(&"가".repeat(MAX_NAME_CHARS), "ko", "Asia/Seoul").is_ok());
        assert!(parse(&"가".repeat(MAX_NAME_CHARS + 1), "ko", "Asia/Seoul").is_err());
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
        for locale in ["ko", "en-US", "fil"] {
            assert!(parse("", locale, "UTC").is_ok(), "{locale}");
        }
        for locale in ["", "KO", "korean", "en-us", "en-"] {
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
        for wrong in [&["en", "en"][..], &["ko"], &["english"]] {
            assert!(parse(wrong).is_err(), "{wrong:?}");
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
