//! Reference compile-time typed content collections.

mod widgets;

use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{yeollin_core::RichText, ContentFields};

/// Fields specific to the reference pages collection.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PageFields {
    pub excerpt: String,
    pub body: RichText,
    /// Shared by every language.
    pub hero_image: Option<String>,
    /// Describes the image to people who cannot see it.
    #[serde(default)]
    pub hero_alt: String,
}

impl ContentFields for PageFields {
    fn validate(&self) -> Result<(), String> {
        if self.excerpt.chars().count() > 240 {
            return Err("excerpt must be at most 240 characters".to_string());
        }
        if self.hero_alt.chars().count() > 240 {
            return Err("heroAlt must be at most 240 characters".to_string());
        }
        if let Some(reference) = self.hero_image.as_deref() {
            let id = reference
                .strip_prefix("media:")
                .ok_or_else(|| "heroImage must be a media reference".to_string())?;
            if id.len() != 32
                || !id
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            {
                return Err("heroImage must be a canonical media reference".to_string());
            }
        }
        Ok(())
    }

    fn missing_text(&self) -> Vec<&'static str> {
        if self.body.is_empty() {
            vec!["body"]
        } else {
            vec![]
        }
    }

    fn missing_media_text(&self) -> Vec<&'static str> {
        if self.hero_image.is_some() && self.hero_alt.trim().is_empty() {
            vec!["heroAlt"]
        } else {
            vec![]
        }
    }

    fn text(&self) -> Result<serde_json::Value, serde_json::Error> {
        Ok(serde_json::json!([self.excerpt, self.body]))
    }

    fn media(&self) -> Option<&str> {
        self.hero_image.as_deref()
    }

    fn share_media(&mut self, source: &Self) {
        self.hero_image.clone_from(&source.hero_image);
    }

    fn clear_media_text(&mut self) {
        self.hero_alt.clear();
    }
}

yeollin_plugin::yeollin_content_collection! {
    module: pages,
    name: "pages",
    label: "Pages",
    label_ko: "페이지",
    fields: crate::PageFields,
    order: 30,
}

yeollin_plugin::yeollin_plugin! {
    name: "content",
    author: "DevFive",
    title: "Pages",
    title_ko: "페이지",
    description: "Writes and publishes the pages of the site in each language.",
    description_ko: "사이트의 페이지를 언어별로 쓰고 게시합니다.",
    frontend: false,
    collections: [pages::registration()],
    widgets: [widgets::draft_pages()],
}
