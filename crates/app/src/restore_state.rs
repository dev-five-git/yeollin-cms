//! What everyone else notices of a restore.
//!
//! Whatever they do now would be gone in a moment, so nothing works until it is over.

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Serialize;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{BackupWork, Backups, RestoreStep, SiteBackups},
    PluginError,
};

const PATH: &str = "/api/restore";

#[derive(Debug, Serialize, Schema)]
pub struct RestoreProgress {
    /// `checking`, `files`, `database`, or `starting`, which is when the server is about to
    /// stop for a moment.
    pub step: String,
    /// How much of the rest is done, from 0 to 99.
    pub percent: u8,
}

#[derive(Debug, Serialize, Schema)]
pub struct RestoreStateResponse {
    /// Nothing if the server is not going back to a backup.
    pub restoring: Option<RestoreProgress>,
}

/// Tell how far a restore is. Everyone may know, as nobody is signed in after it.
#[vespera::route(get, path = "/api/restore", tags = ["system"])]
pub async fn get_restore_state(
    site: Option<Extension<SiteBackups>>,
) -> Json<RestoreStateResponse> {
    let restoring = site.and_then(|Extension(site)| {
        let Some(BackupWork::Restoring(step)) = site.backups.doing() else { return None };
        let step = match step {
            RestoreStep::Checking => "checking",
            RestoreStep::Files => "files",
            RestoreStep::Database => "database",
            RestoreStep::Starting => "starting",
        };
        Some(RestoreProgress { step: step.to_string(), percent: site.backups.percent() })
    });
    Json(RestoreStateResponse { restoring })
}

/// Keeps everyone out until a restore is over.
pub async fn wait_for_restore(
    State(backups): State<Backups>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    let is_restoring = matches!(backups.doing(), Some(BackupWork::Restoring(_)));
    if is_restoring && path.starts_with("/api/") && path != PATH {
        return PluginError::unavailable("The site is going back to a backup")
            .with_code("RESTORING")
            .into_response();
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::StatusCode, middleware, routing::get, Router};
    use rstest::rstest;
    use tower::ServiceExt;
    use yeollin_plugin::RuntimeStorage;

    use super::*;

    #[rstest]
    #[case::api("/api/members", true, StatusCode::SERVICE_UNAVAILABLE)]
    #[case::progress("/api/restore", true, StatusCode::OK)]
    #[case::pages("/signin", true, StatusCode::OK)]
    #[case::after_it("/api/members", false, StatusCode::OK)]
    #[tokio::test]
    async fn nothing_works_until_it_is_over(
        #[case] path: &str,
        #[case] is_restoring: bool,
        #[case] expected: StatusCode,
    ) {
        let backups = Backups::new(RuntimeStorage::new("nowhere"), None);
        let restoring = BackupWork::Restoring(RestoreStep::Checking);
        let _working = is_restoring.then(|| backups.begin(restoring).unwrap());
        let router = Router::new()
            .fallback(get(|| async { "fine" }))
            .layer(middleware::from_fn_with_state(backups, wait_for_restore));
        let request = axum::http::Request::get(path).body(Body::empty()).unwrap();
        assert_eq!(router.oneshot(request).await.unwrap().status(), expected);
    }
}
