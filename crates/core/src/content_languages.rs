//! Languages that content is written in, and how far each one is.

use sea_orm::{ConnectionTrait, EntityTrait};
use serde::{Deserialize, Serialize};
use vespera::Schema;

use crate::{models::settings, ContentError};

/// Where the `site` plugin keeps the languages.
const SITE_SETTINGS: &str = "site";

/// The languages of the site. An entry holds the default one itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContentLanguages {
    #[serde(rename = "defaultLocale")]
    pub default: String,
    /// May have the default one as well, for its place among the others.
    #[serde(rename = "languages")]
    pub others: Vec<ContentLanguage>,
    pub missing_translation: MissingTranslation,
}

/// What the public API answers in a language that an entry is not finished in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum MissingTranslation {
    /// The text of the default language.
    #[default]
    DefaultLanguage,
    /// The entry without a text.
    Empty,
}

/// A language that content is translated into.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ContentLanguage {
    /// Code such as `en` or `en-US`.
    pub code: String,
    /// Whether the public API serves it.
    pub public: bool,
}

impl Default for ContentLanguages {
    fn default() -> Self {
        Self {
            default: "ko".to_string(),
            others: vec![],
            missing_translation: MissingTranslation::default(),
        }
    }
}

impl ContentLanguages {
    /// Read them from the settings of the `site` plugin.
    pub async fn load(db: &impl ConnectionTrait) -> Result<Self, ContentError> {
        let Some(row) = settings::Entity::find_by_id(SITE_SETTINGS).one(db).await? else {
            return Ok(Self::default());
        };
        Ok(serde_json::from_value(row.value)?)
    }

    /// Every code once, the default one first.
    pub fn codes(&self) -> Vec<String> {
        let others = self.others.iter().map(|language| &language.code);
        std::iter::once(&self.default)
            .chain(others.filter(|code| **code != self.default))
            .cloned()
            .collect()
    }

    /// The language with this code, unless it is the default one.
    pub fn other(&self, code: &str) -> Option<&ContentLanguage> {
        self.others
            .iter()
            .find(|language| language.code == code && language.code != self.default)
    }

    /// Whether visitors get content in this language.
    pub fn shows(&self, code: &str) -> bool {
        code == self.default || self.other(code).is_some_and(|language| language.public)
    }
}

/// How far an entry is in one language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "lowercase")]
pub enum LanguageState {
    /// Nothing has been written.
    Missing,
    /// Not declared complete, or a required text of the default language is empty.
    Draft,
    Complete,
    /// Complete, but the default language has changed since.
    Outdated,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LanguageStatus {
    pub locale: String,
    pub state: LanguageState,
}
