//! Files that come with a response.
//!
//! They are temporary until the whole response has arrived and fits its form.
//! One that breaks off or is refused leaves nothing behind.

use axum::extract::multipart::{Multipart, MultipartError};
use tokio::io::AsyncWriteExt;
use vespera::tempfile::NamedTempFile;
use yeollin_plugin::{
    format::{safe_file_name, Format},
    PluginError, PluginResult,
};

use crate::{
    fields::{file_field, FormField},
    routes::SubmitFormRequest,
};

const MEGABYTE: usize = 1024 * 1024;
const MAX_FILE_BYTES: usize = 10 * MEGABYTE;
/// All files of one response together.
const MAX_FILES_BYTES: usize = 20 * MEGABYTE;
/// Everything else that is asked, as JSON.
const MAX_ANSWERS_BYTES: usize = MEGABYTE;
pub(crate) const REQUEST_BODY_BYTES: usize = MAX_FILES_BYTES + MAX_ANSWERS_BYTES + 64 * 1024;

pub(crate) struct Upload {
    pub field_id: String,
    pub name: String,
    pub mime_type: &'static str,
    pub size_bytes: i64,
    /// Deleted when this is dropped, also if the sender hangs up.
    pub file: NamedTempFile,
}

/// Read the first part, which has the same JSON as a response without files.
pub(crate) async fn read_answers(multipart: &mut Multipart) -> PluginResult<SubmitFormRequest> {
    let first = multipart.next_field().await.map_err(broken)?;
    let Some(mut part) = first.filter(|part| part.name() == Some("response")) else {
        return Err(PluginError::bad_request(
            "The first part must be `response`, and files come after it",
        ));
    };
    let mut json = Vec::new();
    while let Some(chunk) = part.chunk().await.map_err(broken)? {
        if json.len() + chunk.len() > MAX_ANSWERS_BYTES {
            return Err(PluginError::payload_too_large("The answers are too long"));
        }
        json.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&json).map_err(|error| {
        PluginError::bad_request(format!("The `response` part does not fit: {error}"))
    })
}

/// Read the other parts, each of them a file named after its field.
pub(crate) async fn read_files(
    multipart: &mut Multipart,
    fields: &[FormField],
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
        file_field(fields, &field_id, before)?;

        let file = NamedTempFile::new().map_err(failed)?;
        let mut target = tokio::fs::File::from_std(file.reopen().map_err(failed)?);
        let mut size = 0;
        while let Some(chunk) = part.chunk().await.map_err(broken)? {
            size += chunk.len();
            if size > MAX_FILE_BYTES || total + size > MAX_FILES_BYTES {
                return Err(PluginError::payload_too_large(format!(
                    "A file may have {} MB, and all files of a response {} MB together",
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
        file_field(fields, &field_id, before + 1)?;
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
        PluginError::payload_too_large("The response is too large")
    } else {
        PluginError::bad_request("The multipart body is broken")
    }
}

fn failed(error: std::io::Error) -> PluginError {
    tracing::error!(%error, "Could not write an uploaded temporary file");
    PluginError::internal()
}
