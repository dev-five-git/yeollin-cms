//! The files that the CMS takes, told by their content and not by their name.

use std::path::Path;

use serde::Deserialize;
use vespera::Schema;

use crate::{PluginError, PluginResult};

/// What a file is for people.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Schema)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Image,
    Document,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Format {
    pub mime: &'static str,
    pub kind: MediaKind,
    /// The usual one first.
    pub extensions: &'static [&'static str],
}

const fn image(mime: &'static str, extensions: &'static [&'static str]) -> Format {
    Format {
        mime,
        kind: MediaKind::Image,
        extensions,
    }
}

const fn document(mime: &'static str, extensions: &'static [&'static str]) -> Format {
    Format {
        mime,
        kind: MediaKind::Document,
        extensions,
    }
}

static JPEG: Format = image("image/jpeg", &["jpg", "jpeg", "jpe", "jfif"]);
static PNG: Format = image("image/png", &["png"]);
static GIF: Format = image("image/gif", &["gif"]);
static WEBP: Format = image("image/webp", &["webp"]);
pub static PDF: Format = document("application/pdf", &["pdf"]);
static HWP: Format = document("application/vnd.hancom.hwp", &["hwp"]);
static HWPX: Format = document("application/hwp+zip", &["hwpx"]);
static DOCX: Format = document(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    &["docx"],
);
static XLSX: Format = document(
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    &["xlsx"],
);
static PPTX: Format = document(
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    &["pptx"],
);
static ALL: [&Format; 10] = [
    &JPEG, &PNG, &GIF, &WEBP, &PDF, &HWP, &HWPX, &DOCX, &XLSX, &PPTX,
];

impl Format {
    /// Look at a whole file.
    pub fn detect(bytes: &[u8]) -> Option<&'static Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(&PNG)
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            Some(&JPEG)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Some(&GIF)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
            Some(&WEBP)
        } else if bytes.starts_with(b"%PDF-") {
            Some(&PDF)
        } else if is_hwp(bytes) {
            Some(&HWP)
        } else if is_hwpx(bytes) {
            Some(&HWPX)
        } else {
            office(bytes)
        }
    }

    /// Look at an uploaded file, and refuse one that is of no known format.
    pub async fn of_upload(path: &Path) -> PluginResult<&'static Self> {
        let bytes = tokio::fs::read(path).await.map_err(|error| {
            tracing::error!(%error, "Could not read an uploaded temporary file");
            PluginError::internal()
        })?;
        Self::detect(&bytes).ok_or_else(|| {
            PluginError::unsupported_media_type(
                "Only JPEG, PNG, GIF, WebP, PDF, HWP, HWPX, DOCX, XLSX, and PPTX files are supported",
            )
        })
    }

    pub fn of_mime(mime: &str) -> Option<&'static Self> {
        ALL.into_iter().find(|format| format.mime == mime)
    }

    /// The name with an extension that fits, so that a document called
    /// `notice.exe` is not saved as a program.
    pub fn file_name(&self, name: &str) -> String {
        let extension = name
            .rsplit_once('.')
            .map(|(_, last)| last.to_ascii_lowercase());
        if extension.is_some_and(|extension| self.extensions.contains(&extension.as_str())) {
            name.to_string()
        } else {
            format!("{name}.{}", self.extensions[0])
        }
    }
}

/// The name that someone's computer gave to a file, without folders.
pub fn safe_file_name(name: Option<&str>) -> String {
    let name: String = name
        .unwrap_or_default()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(255)
        .collect();
    if name.is_empty() {
        "upload".to_string()
    } else {
        name
    }
}

/// Since version 5 a document is a container of streams. The one with the
/// signature is short, so it starts on one of the container's 64-byte sectors.
fn is_hwp(bytes: &[u8]) -> bool {
    const SIGNATURE: &[u8] = b"HWP Document File";
    const CONTAINER: &[u8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1";
    bytes.starts_with(SIGNATURE)
        || (bytes.starts_with(CONTAINER)
            && bytes
                .as_chunks::<64>()
                .0
                .iter()
                .any(|sector| sector.starts_with(SIGNATURE)))
}

/// The first file of the archive names its type and is not compressed. Whether
/// there are scripts makes no difference, as in the older format.
fn is_hwpx(bytes: &[u8]) -> bool {
    const NAME: &[u8] = b"mimetype";
    let Some((header, rest)) = bytes.split_first_chunk::<30>() else {
        return false;
    };
    let name_length = u16::from_le_bytes([header[26], header[27]]);
    let extra_length = u16::from_le_bytes([header[28], header[29]]);
    header.starts_with(b"PK\x03\x04")
        && usize::from(name_length) == NAME.len()
        && rest.starts_with(NAME)
        && rest
            .get(NAME.len() + usize::from(extra_length)..)
            .is_some_and(|content| content.starts_with(b"application/hwp+zip"))
}

/// Documents of Office are ZIP archives that differ in their main part. Those
/// with macros are left out, like the extensions that Office gives them.
fn office(bytes: &[u8]) -> Option<&'static Format> {
    let names = names_in_zip(bytes)?;
    if names.iter().any(|name| name.ends_with(b"vbaProject.bin")) {
        return None;
    }
    // Some programs number the main part, as in `word/document2.xml`.
    let parts: [(&[u8], &'static Format); 3] = [
        (b"word/document", &DOCX),
        (b"xl/workbook", &XLSX),
        (b"ppt/presentation", &PPTX),
    ];
    parts
        .into_iter()
        .find(|(part, _)| {
            names
                .iter()
                .any(|name| name.starts_with(part) && name.ends_with(b".xml"))
        })
        .map(|(_, format)| format)
}

/// The names in the directory at the end of a ZIP archive.
fn names_in_zip(bytes: &[u8]) -> Option<Vec<&[u8]>> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return None;
    }
    let number = |at: usize, length: usize| {
        let digits = bytes.get(at..at + length)?;
        Some(
            digits
                .iter()
                .rev()
                .fold(0, |value, digit| (value << 8) | usize::from(*digit)),
        )
    };
    let end = bytes
        .windows(22)
        .rposition(|record| record.starts_with(b"PK\x05\x06"))?;
    let mut at = number(end + 16, 4)?;
    (0..number(end + 10, 2)?)
        .map(|_| {
            if bytes.get(at..at + 4) != Some(b"PK\x01\x02".as_slice()) {
                return None;
            }
            let start = at + 46;
            let name = start..start + number(at + 28, 2)?;
            at = name.end + number(at + 30, 2)? + number(at + 32, 2)?;
            bytes.get(name)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    /// An archive with empty files of these names.
    fn zip(names: &[&str]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut directory = Vec::new();
        for name in names {
            let offset = (bytes.len() as u32).to_le_bytes();
            let length = (name.len() as u16).to_le_bytes();
            bytes.extend(b"PK\x03\x04");
            bytes.extend([0; 22]);
            bytes.extend(length);
            bytes.extend([0; 2]);
            bytes.extend(name.as_bytes());
            directory.extend(b"PK\x01\x02");
            directory.extend([0; 24]);
            directory.extend(length);
            directory.extend([0; 12]);
            directory.extend(offset);
            directory.extend(name.as_bytes());
        }
        let start = (bytes.len() as u32).to_le_bytes();
        let count = (names.len() as u16).to_le_bytes();
        bytes.extend(&directory);
        bytes.extend(b"PK\x05\x06");
        bytes.extend([0; 4]);
        bytes.extend(count);
        bytes.extend(count);
        bytes.extend((directory.len() as u32).to_le_bytes());
        bytes.extend(start);
        bytes.extend([0; 2]);
        bytes
    }

    /// The start of an archive that names its type.
    fn typed_archive(name: &str, extra: &[u8], mime: &str) -> Vec<u8> {
        let mut bytes = b"PK\x03\x04".to_vec();
        bytes.extend([0; 22]);
        bytes.extend((name.len() as u16).to_le_bytes());
        bytes.extend((extra.len() as u16).to_le_bytes());
        bytes.extend(name.as_bytes());
        bytes.extend(extra);
        bytes.extend(mime.as_bytes());
        bytes.extend(zip(&[
            "version.xml",
            "Contents/content.hpf",
            "Scripts/headerScripts",
        ]));
        bytes
    }

    fn container(stream: &[u8]) -> Vec<u8> {
        let mut bytes = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".to_vec();
        bytes.resize(1024, 0);
        bytes.extend(stream);
        bytes.resize(2048, 0);
        bytes
    }

    #[rstest]
    #[case::png(b"\x89PNG\r\n\x1a\nrest".to_vec(), Some(&PNG))]
    #[case::jpeg(b"\xff\xd8\xffrest".to_vec(), Some(&JPEG))]
    #[case::gif(b"GIF89arest".to_vec(), Some(&GIF))]
    #[case::webp(b"RIFF1234WEBPrest".to_vec(), Some(&WEBP))]
    #[case::pdf(b"%PDF-1.7\n".to_vec(), Some(&PDF))]
    #[case::hwp(container(b"HWP Document File"), Some(&HWP))]
    #[case::hwp_3(b"HWP Document File V3.00 \x1a".to_vec(), Some(&HWP))]
    #[case::hwpx(typed_archive("mimetype", b"", "application/hwp+zip"), Some(&HWPX))]
    #[case::hwpx_with_extra(typed_archive("mimetype", b"extra", "application/hwp+zip"), Some(&HWPX))]
    #[case::epub(typed_archive("mimetype", b"", "application/epub+zip"), None)]
    #[case::type_in_another_file(typed_archive("mimetypes", b"", "application/hwp+zip"), None)]
    #[case::docx(zip(&["[Content_Types].xml", "word/document.xml"]), Some(&DOCX))]
    #[case::docx_of_office_online(zip(&["word/document2.xml"]), Some(&DOCX))]
    #[case::xlsx(zip(&["[Content_Types].xml", "xl/workbook.xml"]), Some(&XLSX))]
    #[case::pptx_with_a_sheet(zip(&["ppt/embeddings/a.xlsx", "ppt/presentation.xml"]), Some(&PPTX))]
    #[case::macros(zip(&["word/document.xml", "word/vbaProject.bin"]), None)]
    #[case::binary_sheet(zip(&["xl/workbook.bin"]), None)]
    #[case::other_archive(zip(&["readme.txt"]), None)]
    #[case::archive_cut_short(zip(&["word/document.xml"])[..60].to_vec(), None)]
    #[case::other_container(container(b"WordDocument"), None)]
    #[case::svg(b"<svg onload=alert(1) />".to_vec(), None)]
    #[case::html(b"<html>%PDF-1.7</html>".to_vec(), None)]
    #[case::text(b"not an image".to_vec(), None)]
    #[case::nothing(vec![], None)]
    fn formats_are_told_by_their_content(
        #[case] bytes: Vec<u8>,
        #[case] expected: Option<&'static Format>,
    ) {
        assert_eq!(Format::detect(&bytes), expected);
    }

    #[test]
    fn a_broken_archive_is_refused_without_a_panic() {
        let whole = zip(&["word/document.xml", "word/styles.xml"]);
        for length in 0..whole.len() {
            assert_eq!(Format::detect(&whole[..length]), None, "{length} bytes");
        }
        for at in 0..whole.len() {
            let mut broken = whole.clone();
            broken[at] = 0xff;
            let _ = Format::detect(&broken);
        }
    }

    #[rstest]
    #[case("사업계획서.pdf", "사업계획서.pdf")]
    #[case("REPORT.PDF", "REPORT.PDF")]
    #[case("notice.exe", "notice.exe.pdf")]
    #[case("upload", "upload.pdf")]
    fn saved_files_have_an_extension_that_fits(#[case] name: &str, #[case] expected: &str) {
        assert_eq!(PDF.file_name(name), expected);
    }

    #[rstest]
    #[case(Some(r"C:\fakepath\photo.png"), "photo.png")]
    #[case(Some("../../photo\n.png"), "photo.png")]
    #[case(Some("\n\r"), "upload")]
    #[case(None, "upload")]
    fn names_have_no_folders_and_control_characters(
        #[case] name: Option<&str>,
        #[case] expected: &str,
    ) {
        assert_eq!(safe_file_name(name), expected);
    }

    #[test]
    fn every_stored_type_is_known() {
        for format in ALL {
            assert_eq!(Format::of_mime(format.mime), Some(format));
        }
        assert_eq!(Format::of_mime("text/html"), None);
    }
}
