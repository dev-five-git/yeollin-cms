//! Stored files on their way to someone who saves them.

use axum::{
    body::Body,
    http::{header, HeaderValue, Response},
};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use tokio::io::AsyncRead;
use tokio_util::io::ReaderStream;

use crate::{PluginError, PluginResult};

/// Answer with a file that browsers save under its name, and never open as a page.
/// `caching` is the value of `Cache-Control`. If less than `size_bytes` comes, browsers say so.
pub fn download(
    file: impl AsyncRead + Send + 'static,
    name: &str,
    mime_type: &str,
    size_bytes: i64,
    caching: &str,
) -> PluginResult<Response<Body>> {
    let disposition = format!(
        "attachment; filename*=UTF-8''{}",
        utf8_percent_encode(name, NON_ALPHANUMERIC)
    );
    let mut answer = Response::new(Body::from_stream(ReaderStream::new(file)));
    let headers = answer.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, mime_type),
        (header::CONTENT_LENGTH, size_bytes.to_string().as_str()),
        (header::CONTENT_DISPOSITION, disposition.as_str()),
        (header::CACHE_CONTROL, caching),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        let value = HeaderValue::from_str(value).map_err(|error| {
            tracing::error!(%error, %name, "A stored file cannot form a header");
            PluginError::internal()
        })?;
        headers.insert(name, value);
    }
    Ok(answer)
}
