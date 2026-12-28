//! Static file serving for embedded vinext output
//!
//! This module provides utilities to serve embedded static files from
//! a vinext static export (`out/` directory).

use axum::{
    body::Body,
    http::{header, Request, Response, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use include_dir::Dir;
use std::path::Path;
use tower_http::compression::{
    predicate::{DefaultPredicate, NotForContentType, Predicate},
    CompressionLayer,
};

/// Files below it are named after what is in them, or after the build.
const NAMED_AFTER_CONTENT: &str = "_next/static/";

/// Create a router that serves embedded static files
///
/// # Example
///
/// ```rust,ignore
/// use include_dir::{include_dir, Dir};
/// use yeollin::static_router;
///
/// static STATIC_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/../.yeollin/app/out");
///
/// let router = static_router(&STATIC_DIR);
/// ```
pub fn static_router(dir: &'static Dir<'static>) -> Router {
    // Only the screens, which are the same for everyone. How long an answer of the API gets
    // when it is compressed could tell something about the secrets in it.
    let worth_it = DefaultPredicate::new().and(NotForContentType::const_new("font/"));
    Router::new()
        .fallback(get(move |req: Request<Body>| async move {
            serve_static_file(dir, req.uri().path())
        }))
        .layer(CompressionLayer::new().compress_when(worth_it))
}

/// Serve a static file from an embedded directory
fn serve_static_file(dir: &'static Dir<'static>, path: &str) -> impl IntoResponse {
    // Normalize path
    let path = path.trim_start_matches('/');

    // Try exact path first
    if let Some(response) = try_serve_file(dir, path) {
        return response;
    }

    // Handle legacy Next-compatible RSC path encoding used by static exports
    // URL: example-plugin/settings/__next.!KHBsdWdpbnMp.example-plugin.!KGV4YW1wbGUp.txt
    // File: example-plugin/settings/__next.!KHBsdWdpbnMp/example-plugin/!KGV4YW1wbGUp.txt
    if let Some(response) = try_serve_rsc_file(dir, path) {
        return response;
    }

    // Try with .html extension for static routes
    let html_path = format!("{}.html", path);
    if let Some(response) = try_serve_file(dir, &html_path) {
        return response;
    }

    // Try index.html in directory
    let index_path = if path.is_empty() {
        "index.html".to_string()
    } else {
        format!("{}/index.html", path)
    };
    if let Some(response) = try_serve_file(dir, &index_path) {
        return response;
    }

    // 404 fallback - try serving 404.html if it exists
    if let Some(response) = try_serve_file(dir, "404.html") {
        return (StatusCode::NOT_FOUND, response.into_response()).into_response();
    }

    // Ultimate fallback
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

/// Try to serve a legacy Next-compatible RSC file with path encoding conversion
/// Converts dots to slashes in __next.* file paths
fn try_serve_rsc_file(dir: &'static Dir<'static>, path: &str) -> Option<Response<Body>> {
    // Find __next. segment in the path
    let next_idx = path.find("__next.")?;

    // Split into prefix (route path) and RSC filename
    let (prefix, rsc_part) = path.split_at(next_idx);

    // Check if this is an RSC .txt file
    if !rsc_part.ends_with(".txt") {
        return None;
    }

    // Remove .txt extension for processing
    let rsc_without_ext = rsc_part.trim_end_matches(".txt");

    // Convert dots to slashes after __next. prefix
    // But preserve the initial __next.!xxx segment
    if rsc_without_ext.contains(".!") {
        // Has encoded segments like __next.!KHBsdWdpbnMp.example-plugin.!KGV4YW1wbGUp
        let converted = rsc_without_ext.replacen(".", "/", 100);
        // Restore __next. prefix
        let converted = format!("__next.{}", converted.trim_start_matches("__next/"));
        let full_path = format!("{}{}.txt", prefix, converted);

        if let Some(response) = try_serve_file(dir, &full_path) {
            return Some(response);
        }
    }

    None
}

/// Try to serve a file at the given path
fn try_serve_file(dir: &'static Dir<'static>, path: &str) -> Option<Response<Body>> {
    let file = dir.get_file(path)?;
    let contents = file.contents();

    let content_type = guess_content_type(path);
    // Another version of the application brings other names, so nobody has to ask again.
    let keep = match path.starts_with(NAMED_AFTER_CONTENT) {
        true => "public, max-age=31536000, immutable",
        false => "no-cache",
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_LENGTH, contents.len())
        .header(header::CACHE_CONTROL, keep)
        // Nobody can put the admin into a page of their own and have people press its buttons.
        .header(header::CONTENT_SECURITY_POLICY, "frame-ancestors 'none'")
        .header(header::X_FRAME_OPTIONS, "DENY")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        // A link to another site does not tell it the address of a page of the admin.
        .header(header::REFERRER_POLICY, "same-origin")
        .body(Body::from(contents))
        .ok()
}

/// Guess content type from file extension
fn guess_content_type(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    match ext {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "txt" => "text/plain; charset=utf-8",
        "rsc" => "text/x-component; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use include_dir::{DirEntry, File};
    use rstest::rstest;
    use tower::ServiceExt;

    use super::*;

    const LONG: &[u8] = &[b'a'; 4_000];
    static SCREENS: Dir = Dir::new(
        "",
        &[
            DirEntry::File(File::new("signin.html", LONG)),
            DirEntry::File(File::new("404.html", LONG)),
            DirEntry::Dir(Dir::new(
                "_next",
                &[DirEntry::Dir(Dir::new(
                    "_next/static",
                    &[
                        DirEntry::File(File::new("_next/static/a1.js", LONG)),
                        DirEntry::File(File::new("_next/static/b2.woff2", LONG)),
                    ],
                ))],
            )),
        ],
    );
    const FOR_LONG: &str = "public, max-age=31536000, immutable";

    #[rstest]
    #[case::a_page("/signin", "gzip", StatusCode::OK, true, "no-cache")]
    #[case::a_script("/_next/static/a1.js", "gzip, br", StatusCode::OK, true, FOR_LONG)]
    #[case::without_compression("/_next/static/a1.js", "identity", StatusCode::OK, false, FOR_LONG)]
    #[case::a_font_is_compressed_already("/_next/static/b2.woff2", "gzip", StatusCode::OK, false, FOR_LONG)]
    // Whoever still has the page of another version must not keep the answer.
    #[case::a_script_that_is_gone("/_next/static/old.js", "gzip", StatusCode::NOT_FOUND, true, "no-cache")]
    #[tokio::test]
    async fn screens_are_small_and_kept(
        #[case] path: &str,
        #[case] takes: &str,
        #[case] status: StatusCode,
        #[case] is_small: bool,
        #[case] keep: &str,
    ) {
        let request = Request::get(path).header(header::ACCEPT_ENCODING, takes);
        let answer = static_router(&SCREENS).oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(answer.status(), status);
        assert_eq!(answer.headers().contains_key(header::CONTENT_ENCODING), is_small);
        assert_eq!(answer.headers()[header::CACHE_CONTROL], keep);
        assert_eq!(answer.headers()[header::X_FRAME_OPTIONS], "DENY");
        assert_eq!(answer.headers()[header::CONTENT_SECURITY_POLICY], "frame-ancestors 'none'");
        let length = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap().len();
        assert!(if is_small { length < 100 } else { length == LONG.len() }, "{length}");
    }

    #[test]
    fn test_content_type_guessing() {
        assert_eq!(guess_content_type("index.html"), "text/html; charset=utf-8");
        assert_eq!(guess_content_type("style.css"), "text/css; charset=utf-8");
        assert_eq!(
            guess_content_type("app.js"),
            "application/javascript; charset=utf-8"
        );
        assert_eq!(
            guess_content_type("data.json"),
            "application/json; charset=utf-8"
        );
        assert_eq!(guess_content_type("image.png"), "image/png");
        assert_eq!(
            guess_content_type("index.rsc"),
            "text/x-component; charset=utf-8"
        );
    }
}
