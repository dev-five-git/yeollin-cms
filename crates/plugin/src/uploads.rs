//! Files that visitors send together with what they write.
//!
//! They are temporary until everything has arrived and fits. A request that breaks off or is
//! refused leaves nothing behind.

use axum::extract::multipart::{Multipart, MultipartError};
use serde::de::DeserializeOwned;
use tokio::io::AsyncWriteExt;
use vespera::tempfile::NamedTempFile;

use crate::{
    format::{safe_file_name, Format},
    PluginError, PluginResult,
};

const MEGABYTE: usize = 1024 * 1024;
const MAX_FILE_BYTES: usize = 10 * MEGABYTE;
/// All files of one request together.
const MAX_FILES_BYTES: usize = 20 * MEGABYTE;
/// Everything else that people send, as JSON.
const MAX_ANSWERS_BYTES: usize = MEGABYTE;
/// For the `request_body_limit` of a plugin that takes such files.
pub const REQUEST_BODY_BYTES: usize = MAX_FILES_BYTES + MAX_ANSWERS_BYTES + 64 * 1024;

pub struct Upload {
    /// Name of its part.
    pub field_id: String,
    pub name: String,
    pub mime_type: &'static str,
    pub size_bytes: i64,
    /// Deleted when this is dropped, also if the sender hangs up.
    pub file: NamedTempFile,
}

/// Read the first part, which has this name and the same JSON as a request without files.
pub async fn read_answers<T: DeserializeOwned>(
    multipart: &mut Multipart,
    name: &str,
) -> PluginResult<T> {
    let first = multipart.next_field().await.map_err(broken)?;
    let Some(mut part) = first.filter(|part| part.name() == Some(name)) else {
        return Err(PluginError::bad_request(format!(
            "The first part must be `{name}`, and files come after it"
        )));
    };
    let mut json = Vec::new();
    while let Some(chunk) = part.chunk().await.map_err(broken)? {
        if json.len() + chunk.len() > MAX_ANSWERS_BYTES {
            return Err(PluginError::payload_too_large("The answers are too long"));
        }
        json.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&json).map_err(|error| {
        PluginError::bad_request(format!("The `{name}` part does not fit: {error}"))
    })
}

/// Read the other parts, each of them a file. `check` refuses names that nobody asked for, and
/// more files than a name may have.
pub async fn read_files(
    multipart: &mut Multipart,
    check: impl Fn(&str, usize) -> PluginResult<()>,
) -> PluginResult<Vec<Upload>> {
    let mut uploads: Vec<Upload> = Vec::new();
    let mut total = 0;
    while let Some(mut part) = multipart.next_field().await.map_err(broken)? {
        let field_id = part.name().unwrap_or_default().to_string();
        let given = part.file_name().map(ToString::to_string);
        let before = uploads
            .iter()
            .filter(|upload| upload.field_id == field_id)
            .count();
        check(&field_id, before)?;

        let file = NamedTempFile::new().map_err(failed)?;
        let mut target = tokio::fs::File::from_std(file.reopen().map_err(failed)?);
        let mut size = 0;
        while let Some(chunk) = part.chunk().await.map_err(broken)? {
            size += chunk.len();
            if size > MAX_FILE_BYTES || total + size > MAX_FILES_BYTES {
                return Err(PluginError::payload_too_large(format!(
                    "A file may have {} MB, and all files together {} MB",
                    MAX_FILE_BYTES / MEGABYTE,
                    MAX_FILES_BYTES / MEGABYTE,
                )));
            }
            target.write_all(&chunk).await.map_err(failed)?;
        }
        target.flush().await.map_err(failed)?;
        if size == 0 {
            // Browsers send a part without a name if no file was chosen.
            if given.is_none_or(|name| name.is_empty()) {
                continue;
            }
            return Err(PluginError::bad_request("An uploaded file is empty"));
        }
        check(&field_id, before + 1)?;
        total += size;

        let format = Format::of_upload(file.path()).await?;
        uploads.push(Upload {
            field_id,
            name: format.file_name(&safe_file_name(given.as_deref())),
            mime_type: format.mime,
            size_bytes: size as i64,
            file,
        });
    }
    Ok(uploads)
}

fn broken(error: MultipartError) -> PluginError {
    if error.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
        PluginError::payload_too_large("The request is too large")
    } else {
        PluginError::bad_request("The multipart body is broken")
    }
}

fn failed(error: std::io::Error) -> PluginError {
    tracing::error!(%error, "Could not write an uploaded temporary file");
    PluginError::internal()
}
