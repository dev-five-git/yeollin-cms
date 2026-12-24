//! Logos of the admin, one for each background.
//!
//! They are kept next to the settings instead of in them, because a file cannot be
//! part of a settings request. The media library does not show them.

use std::path::Path;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncReadExt;
use vespera::Schema;
use yeollin_plugin::{
    sea_orm::ConnectionTrait, PluginError, SettingsError, SettingsStore, StorageError,
};

/// Next to the settings of plugins, whose names have no dot.
const LOGOS_KEY: &str = "site.logos";
const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Twice what the sign-in page and the header show, for sharp screens.
const MIN_HEIGHT: u32 = 80;

/// What a logo is drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum Background {
    Light,
    Dark,
}

impl Background {
    /// Name of the logo in the activity log.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Light => "logoLight",
            Self::Dark => "logoDark",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct Logo {
    /// Another one for every file, so browsers can keep what they have.
    pub id: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase", default)]
pub struct Logos {
    pub light: Option<Logo>,
    pub dark: Option<Logo>,
}

impl Logos {
    pub(crate) async fn load(db: &impl ConnectionTrait) -> Result<Self, SettingsError> {
        SettingsStore::read_persisted(db, LOGOS_KEY).await
    }

    pub(crate) async fn save(&self, db: &impl ConnectionTrait) -> Result<(), SettingsError> {
        SettingsStore::write_persisted(db, LOGOS_KEY, self).await
    }

    /// Put another logo in the place of the one that is answered.
    pub(crate) fn replace(&mut self, background: Background, logo: Option<Logo>) -> Option<Logo> {
        let place = match background {
            Background::Light => &mut self.light,
            Background::Dark => &mut self.dark,
        };
        std::mem::replace(place, logo)
    }

    pub(crate) fn has(&self, id: &str) -> bool {
        [&self.light, &self.dark].into_iter().flatten().any(|logo| logo.id == id)
    }
}

/// Width and height of a file that can be a logo.
pub(crate) async fn measure(file: &Path, size_bytes: u64) -> Result<(u32, u32), PluginError> {
    if size_bytes > MAX_BYTES {
        return Err(PluginError::payload_too_large("A logo can have at most 2 MB")
            .with_code("LOGO_TOO_LARGE"));
    }
    let mut head = vec![];
    let opened = tokio::fs::File::open(file).await.map_err(StorageError::from)?;
    opened.take(24).read_to_end(&mut head).await.map_err(StorageError::from)?;
    let Some((width, height)) = png_size(&head) else {
        return Err(PluginError::unsupported_media_type("A logo has to be a PNG image")
            .with_code("LOGO_NOT_PNG"));
    };
    if height < MIN_HEIGHT {
        return Err(PluginError::bad_request(format!(
            "A logo has to be at least {MIN_HEIGHT} pixels high"
        ))
        .with_code("LOGO_TOO_LOW"));
    }
    Ok((width, height))
}

/// The size is in the first chunk, which every PNG image starts with.
fn png_size(head: &[u8]) -> Option<(u32, u32)> {
    let size = head.strip_prefix(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR")?;
    let number = |at: usize| Some(u32::from_be_bytes(size.get(at..at + 4)?.try_into().ok()?));
    let (width, height) = (number(0)?, number(4)?);
    (width > 0 && height > 0).then_some((width, height))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut head = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        head.extend(width.to_be_bytes());
        head.extend(height.to_be_bytes());
        head.extend([8, 6, 0, 0, 0]);
        head
    }

    #[rstest]
    #[case::a_logo(png(320, 80), Some((320, 80)))]
    #[case::no_width(png(0, 80), None)]
    #[case::cut_off(png(320, 80)[..20].to_vec(), None)]
    #[case::only_the_signature(b"\x89PNG\r\n\x1a\nimage".to_vec(), None)]
    #[case::another_format(b"GIF89a".to_vec(), None)]
    fn the_size_comes_from_the_file(
        #[case] head: Vec<u8>,
        #[case] expected: Option<(u32, u32)>,
    ) {
        assert_eq!(png_size(&head), expected);
    }

    #[rstest]
    #[case::fits(png(320, 80), 2 * 1024 * 1024, None)]
    #[case::too_large(png(320, 80), 2 * 1024 * 1024 + 1, Some("LOGO_TOO_LARGE"))]
    #[case::too_low(png(320, 79), 2_000, Some("LOGO_TOO_LOW"))]
    #[case::not_png(b"GIF89a".to_vec(), 2_000, Some("LOGO_NOT_PNG"))]
    #[tokio::test]
    async fn refusals_have_a_code(
        #[case] content: Vec<u8>,
        #[case] size_bytes: u64,
        #[case] code: Option<&str>,
    ) {
        let file = vespera::tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), content).unwrap();
        let measured = measure(file.path(), size_bytes).await;
        assert_eq!(measured.err().map(|error| error.code().to_string()).as_deref(), code);
    }

    #[test]
    fn each_background_has_a_logo_of_its_own() {
        let logo = |id: &str| Logo {
            id: id.to_string(),
            file_name: "logo.png".to_string(),
            size_bytes: 1,
            width: 1,
            height: 80,
        };
        let mut logos = Logos::default();
        assert_eq!(logos.replace(Background::Dark, Some(logo("a"))), None);
        assert_eq!(logos.replace(Background::Dark, Some(logo("b"))), Some(logo("a")));
        assert_eq!(logos.light, None);
        assert!(logos.has("b") && !logos.has("a"));
    }
}
