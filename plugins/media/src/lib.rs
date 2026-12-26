//! Runtime-backed library of images and documents for Yeollin CMS.

pub mod models;
pub mod routes;
mod trash;
mod widgets;

use serde::{de, Deserialize, Deserializer, Serialize};
use vespera::Schema;

use yeollin_plugin::{format::MediaKind, AccountPlace};

pub(crate) const PLUGIN_NAME: &str = "media";
const DEFAULT_IMAGE_MEGABYTES: u32 = 5;
const MAX_IMAGE_MEGABYTES: u32 = 10;
const DEFAULT_DOCUMENT_MEGABYTES: u32 = 20;
/// Also written out in `UploadMediaRequest`, which takes only a literal.
const MAX_DOCUMENT_MEGABYTES: u32 = 50;
const REQUEST_BODY_BYTES: usize = MAX_DOCUMENT_MEGABYTES as usize * 1024 * 1024 + 64 * 1024;

/// What is asked of files. Documents hold many pictures, so they get more room.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MediaSettings {
    /// Largest image in megabytes, from 1 to 10
    pub max_upload_megabytes: u32,
    /// Largest document in megabytes, from 1 to 50
    pub max_document_megabytes: u32,
    /// Whether the main image needs an alternative text before content is public.
    /// Without one, screen readers skip the image
    pub alt_text_required: bool,
}

impl MediaSettings {
    pub(crate) fn limit_megabytes(&self, kind: MediaKind) -> u32 {
        match kind {
            MediaKind::Image => self.max_upload_megabytes,
            MediaKind::Document => self.max_document_megabytes,
        }
    }
}

impl Default for MediaSettings {
    fn default() -> Self {
        Self {
            max_upload_megabytes: DEFAULT_IMAGE_MEGABYTES,
            max_document_megabytes: DEFAULT_DOCUMENT_MEGABYTES,
            alt_text_required: true,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMediaSettings {
    max_upload_megabytes: u32,
    /// Absent in settings from before documents had a limit of their own.
    #[serde(default = "default_document_megabytes")]
    max_document_megabytes: u32,
    #[serde(default = "required")]
    alt_text_required: bool,
}

const fn default_document_megabytes() -> u32 {
    DEFAULT_DOCUMENT_MEGABYTES
}

const fn required() -> bool {
    true
}

impl<'de> Deserialize<'de> for MediaSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let RawMediaSettings {
            max_upload_megabytes,
            max_document_megabytes,
            alt_text_required,
        } = RawMediaSettings::deserialize(deserializer)?;
        for (name, value, most) in [
            (
                "maxUploadMegabytes",
                max_upload_megabytes,
                MAX_IMAGE_MEGABYTES,
            ),
            (
                "maxDocumentMegabytes",
                max_document_megabytes,
                MAX_DOCUMENT_MEGABYTES,
            ),
        ] {
            if !(1..=most).contains(&value) {
                return Err(de::Error::custom(format!(
                    "{name} must be between 1 and {most}"
                )));
            }
        }
        Ok(Self {
            max_upload_megabytes,
            max_document_megabytes,
            alt_text_required,
        })
    }
}

yeollin_plugin::yeollin_plugin! {
    name: "media",
    author: "DevFive",
    title: "Media",
    title_ko: "미디어",
    description: "Keeps images and documents to use in content.",
    description_ko: "이미지와 문서를 올려 두고 콘텐츠에 씁니다.",
    settings: MediaSettings,
    public_api_routes: ["/file"],
    runtime_storage: true,
    serves_images: true,
    request_body_limit: REQUEST_BODY_BYTES,
    widgets: [widgets::usage()],
    trash: [trash::kind()],
    accounts: [AccountPlace::column(models::asset::Column::UploadedBy)],
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    #[rstest]
    #[case(json!({ "maxUploadMegabytes": 5 }), Some((5, 20)))]
    #[case(json!({ "maxUploadMegabytes": 10, "maxDocumentMegabytes": 50 }), Some((10, 50)))]
    #[case(json!({ "maxUploadMegabytes": 0 }), None)]
    #[case(json!({ "maxUploadMegabytes": 11 }), None)]
    #[case(json!({ "maxUploadMegabytes": 5, "maxDocumentMegabytes": 0 }), None)]
    #[case(json!({ "maxUploadMegabytes": 5, "maxDocumentMegabytes": 51 }), None)]
    fn each_kind_of_file_has_a_bounded_limit(
        #[case] value: serde_json::Value,
        #[case] expected: Option<(u32, u32)>,
    ) {
        let settings = serde_json::from_value::<MediaSettings>(value).ok();
        let limits = settings.map(|settings| {
            (
                settings.limit_megabytes(MediaKind::Image),
                settings.limit_megabytes(MediaKind::Document),
            )
        });
        assert_eq!(limits, expected);
    }

    #[test]
    fn metadata_declares_the_exact_public_file_route() {
        let metadata = metadata();
        assert_eq!(metadata.public_api_routes, ["/api/media/file"]);
        assert!(metadata.requires_runtime_storage);
        assert_eq!(metadata.request_body_limit, Some(REQUEST_BODY_BYTES));
    }
}
