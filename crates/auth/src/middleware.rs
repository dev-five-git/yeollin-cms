//! Auth middleware for Axum

use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{header, Extensions, StatusCode},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
};
use serde::{Deserialize, Serialize};

use crate::claims::Claims;
use crate::config::AuthConfig;
use crate::cookies;
use crate::jwt::verify_token;

/// The session could not be looked up, so nobody can say whether it is live.
#[derive(Debug, Clone, Copy)]
pub struct SessionUnavailable;

/// What became of the session behind a token.
#[derive(Debug, Clone)]
pub enum SessionState {
    /// With the user as they are now.
    Live(CurrentUser),
    Ended,
    /// The request comes from this address, which may not use the admin.
    AddressNotAllowed(IpAddr),
}

type SessionAnswer =
    Pin<Box<dyn Future<Output = Result<SessionState, SessionUnavailable>> + Send>>;

/// Decides whether a verified token still belongs to a live session.
///
/// A signature only proves that this server issued the token.
pub type SessionCheck = Arc<dyn Fn(&Extensions, CurrentUser) -> SessionAnswer + Send + Sync>;

/// Auth state for middleware
#[derive(Clone)]
pub struct AuthState {
    pub config: Arc<AuthConfig>,
    session_check: Option<SessionCheck>,
}

impl AuthState {
    pub fn new(config: AuthConfig) -> Self {
        Self {
            config: Arc::new(config),
            session_check: None,
        }
    }

    /// Look every token's session up instead of trusting the signature alone.
    #[must_use]
    pub fn with_session_check(mut self, check: SessionCheck) -> Self {
        self.session_check = Some(check);
        self
    }
}

/// Current user extracted from JWT
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentUser {
    pub sub: String,
    pub role: Option<String>,
    pub data: Option<serde_json::Value>,
}

impl From<Claims> for CurrentUser {
    fn from(claims: Claims) -> Self {
        Self {
            sub: claims.sub,
            role: claims.role,
            data: claims.data,
        }
    }
}

/// Auth middleware function
/// Checks JWT token and handles routing based on authentication state:
/// - Public routes: Always accessible
/// - Guest routes: Only accessible when NOT logged in (redirects to dashboard if logged in)
/// - Protected routes: Requires valid token (redirects to signin if not logged in)
///
/// Usage:
/// ```rust,ignore
/// use axum::{Router, middleware};
/// use yeollin_auth::{AuthState, auth_middleware};
///
/// let auth_state = AuthState::new(auth_config);
/// let app = Router::new()
///     .route("/protected", get(handler))
///     .layer(middleware::from_fn_with_state(auth_state, auth_middleware));
/// ```
pub async fn auth_middleware(
    State(state): State<AuthState>,
    mut request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();

    // Frontend assets don't need auth
    if is_frontend_asset(&path, state.config.dev_mode) {
        return next.run(request).await;
    }

    // Check if path is public (accessible regardless of auth status)
    if state.config.is_public_route(&path) {
        return next.run(request).await;
    }

    // Try to extract and verify token
    let token = extract_token(&request);
    let mut valid_user = token.and_then(|t| {
        verify_token(&state.config, &t)
            .ok()
            .filter(|claims| claims.is_access_token())
            .map(CurrentUser::from)
    });
    let mut refused_address = None;
    if let (Some(check), Some(user)) = (&state.session_check, valid_user.clone()) {
        match check(request.extensions(), user).await {
            Ok(SessionState::Live(user)) => valid_user = Some(user),
            Ok(SessionState::Ended) => valid_user = None,
            Ok(SessionState::AddressNotAllowed(address)) => {
                valid_user = None;
                refused_address = Some(address);
            }
            // The session is probably fine, so do not send the person to sign in.
            Err(SessionUnavailable) if path.starts_with("/api/") => {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    axum::Json(serde_json::json!({
                        "error": "The service is temporarily unavailable",
                        "code": "UNAVAILABLE"
                    })),
                )
                    .into_response();
            }
            // A page holds no data of its own. It loads, asks the API, and
            // explains the failure better than an empty response would.
            Err(SessionUnavailable) => {}
        }
    }

    // Check if path is guest route (only accessible when NOT logged in)
    if state.config.is_guest_route(&path) {
        if valid_user.is_some() && !leaves_for_restore(&request) {
            // User is logged in, redirect to dashboard
            return guest_redirect(&state.config, &path);
        }
        // User is not logged in, allow access to guest route
        return next.run(request).await;
    }

    // Protected route - require valid token
    match (valid_user, refused_address) {
        (Some(user), _) => {
            request.extensions_mut().insert(user);
            next.run(request).await
        }
        (None, Some(address)) => address_response(&state.config, &path, address),
        (None, None) => unauthorized_response(&state.config, &request),
    }
}

/// Bundled output namespaces that exist in both dev and release builds.
const BUILT_ASSET_PREFIXES: &[&str] = &["/_next/", "/static/"];

/// Paths served only by the Vite dev server. They are absent from a release
/// binary, so exempting them outside dev mode would grant an auth bypass for
/// routes the application itself may still answer.
const DEV_ASSET_PREFIXES: &[&str] = &["/@", "/__vite_hmr", "/node_modules/", "/src/", "/df/"];

/// Individually exempt files, matched exactly.
///
/// Matching a *suffix* such as `.ico` here would exempt every path ending in it,
/// letting `/memo/1.ico` reach a handler unauthenticated.
const EXEMPT_FILES: &[&str] = &["/favicon.ico"];

fn is_frontend_asset(path: &str, dev_mode: bool) -> bool {
    if path.contains("..") {
        return false;
    }

    if EXEMPT_FILES.contains(&path) {
        return true;
    }

    if BUILT_ASSET_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
    {
        return true;
    }

    dev_mode
        && DEV_ASSET_PREFIXES
            .iter()
            .any(|prefix| path.starts_with(prefix))
}

/// Extract token from request (header or cookie)
pub fn extract_token(request: &Request) -> Option<String> {
    // Try Authorization header first
    if let Some(auth_header) = request.headers().get(header::AUTHORIZATION) {
        if let Ok(auth_str) = auth_header.to_str() {
            if let Some(token) = auth_str.strip_prefix("Bearer ") {
                return Some(token.to_string());
            }
        }
    }

    cookies::read(request.headers(), cookies::ACCESS_TOKEN).map(str::to_string)
}

/// Whether the sign-in page has to say that the site goes back to a backup. Nobody can end
/// their session until that is over, so the browser still has it.
fn leaves_for_restore(request: &Request) -> bool {
    let query = request.uri().query().unwrap_or_default();
    form_urlencoded::parse(query.as_bytes()).any(|(name, value)| name == "reason" && value == "restoring")
}

/// Return unauthorized response (redirect for pages, 401 for API)
fn unauthorized_response(config: &AuthConfig, request: &Request) -> Response {
    if request.uri().path().starts_with("/api/") {
        (
            StatusCode::UNAUTHORIZED,
            // Tells an ended session apart from a 401 that a handler returns,
            // for example for a wrong password.
            [(header::WWW_AUTHENTICATE, "Bearer")],
            axum::Json(serde_json::json!({
                "error": "Unauthorized",
                "code": "UNAUTHORIZED"
            })),
        )
            .into_response()
    } else {
        Redirect::temporary(&signin_location(config, request)).into_response()
    }
}

/// Tell people whose address may not use the admin why it does not open, and
/// which address to ask an administrator to allow.
fn address_response(config: &AuthConfig, path: &str, address: IpAddr) -> Response {
    if path.starts_with("/api/") {
        (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({
                "error": "The admin cannot be used from this address",
                "code": "ADDRESS_NOT_ALLOWED",
                "address": address
            })),
        )
            .into_response()
    } else {
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("reason", "address")
            .append_pair("address", &address.to_string())
            .finish();
        Redirect::temporary(&format!("{}?{query}", config.signin_redirect)).into_response()
    }
}

/// Sign-in URL that lets the page explain itself and return the visitor.
///
/// `next` is set only for document navigations, since a client-side data request
/// names a payload rather than a page. `reason=expired` means the browser still
/// holds a session cookie, so the visitor was signed in before.
fn signin_location(config: &AuthConfig, request: &Request) -> String {
    let mut query = form_urlencoded::Serializer::new(String::new());

    let is_navigation = request
        .headers()
        .get(header::ACCEPT)
        .and_then(|accept| accept.to_str().ok())
        .is_some_and(|accept| accept.contains("text/html"));
    let target = request
        .uri()
        .path_and_query()
        .map_or("/", |target| target.as_str());
    if is_navigation && target != config.dashboard_redirect {
        query.append_pair("next", target);
    }
    if extract_token(request).is_some() || cookies::read(request.headers(), cookies::REFRESH_TOKEN).is_some() {
        query.append_pair("reason", "expired");
    }

    let query = query.finish();
    if query.is_empty() {
        config.signin_redirect.clone()
    } else {
        format!("{}?{query}", config.signin_redirect)
    }
}

/// Return redirect to dashboard for logged-in users on guest routes
fn guest_redirect(config: &AuthConfig, path: &str) -> Response {
    if path.starts_with("/api/") {
        // For API routes, return 403 Forbidden (authenticated but not allowed)
        (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({
                "error": "Already authenticated",
                "code": "ALREADY_AUTHENTICATED"
            })),
        )
            .into_response()
    } else {
        Redirect::temporary(&config.dashboard_redirect).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::{is_frontend_asset, leaves_for_restore, signin_location};
    use crate::config::AuthConfig;
    use axum::{body::Body, extract::Request};

    const DEV: bool = true;
    const PROD: bool = false;

    fn location(uri: &str, headers: &[(&str, &str)]) -> String {
        let mut request = Request::builder().uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        signin_location(
            &AuthConfig::default(),
            &request.body(Body::empty()).unwrap(),
        )
    }

    const NAVIGATION: (&str, &str) = ("accept", "text/html,application/xhtml+xml");

    #[test]
    fn signin_redirect_carries_the_requested_page() {
        assert_eq!(
            location("/forms?page=2&q=a", &[NAVIGATION]),
            "/signin?next=%2Fforms%3Fpage%3D2%26q%3Da"
        );
        // The dashboard is the default destination, so it is not repeated.
        assert_eq!(location("/", &[NAVIGATION]), "/signin");
        // A data request names a payload, which is not a page to return to.
        assert_eq!(
            location("/forms.rsc", &[("accept", "text/x-component")]),
            "/signin"
        );
    }

    #[test]
    fn signin_redirect_reports_a_lapsed_session() {
        for cookie in [
            "refresh_token=abc",
            "access_token=stale",
            "theme=dark; refresh_token=abc",
        ] {
            assert_eq!(
                location("/", &[NAVIGATION, ("cookie", cookie)]),
                "/signin?reason=expired",
                "{cookie}"
            );
        }
        // A name that merely starts the same is a different cookie.
        assert_eq!(
            location("/", &[NAVIGATION, ("cookie", "refresh_token_old=abc")]),
            "/signin"
        );
    }

    #[test]
    fn only_a_restore_keeps_a_session_on_the_sign_in_page() {
        let leaves = |uri: &str| leaves_for_restore(&Request::builder().uri(uri).body(Body::empty()).unwrap());
        assert!(leaves("/signin?reason=restoring"));
        assert!(!leaves("/signin?reason=expired&next=%2Fforms"));
        assert!(!leaves("/signin"));
    }

    #[test]
    fn allows_built_assets_in_every_mode() {
        for path in ["/_next/static/chunk.js", "/static/logo.svg", "/favicon.ico"] {
            assert!(is_frontend_asset(path, PROD), "expected asset: {path}");
            assert!(is_frontend_asset(path, DEV), "expected asset: {path}");
        }
    }

    #[test]
    fn allows_vite_dev_assets_only_in_dev_mode() {
        for path in [
            "/@id/virtual:vite-rsc/entry-browser",
            "/@vite/client",
            "/__vite_hmr",
            "/node_modules/vinext/dist/client.js",
            "/src/app/page.tsx",
            "/df/index.ts",
        ] {
            assert!(is_frontend_asset(path, DEV), "expected dev asset: {path}");
            assert!(
                !is_frontend_asset(path, PROD),
                "dev asset must not bypass auth in production: {path}"
            );
        }
    }

    #[test]
    fn keeps_application_routes_protected() {
        for path in ["/", "/signin", "/example-plugin", "/api/menus"] {
            assert!(
                !is_frontend_asset(path, DEV),
                "expected application path: {path}"
            );
        }
    }

    #[test]
    fn icon_suffix_does_not_exempt_application_routes() {
        for path in [
            "/memo/1.ico",
            "/api/auth/me.ico",
            "/api/menus.ico",
            "/example-plugin/items/secret.ico",
        ] {
            assert!(
                !is_frontend_asset(path, DEV),
                "`.ico` suffix must not bypass auth: {path}"
            );
        }
    }

    #[test]
    fn traversal_attempts_are_never_assets() {
        for path in ["/_next/../memo/1", "/static/../../api/menus", "/src/../memo"] {
            assert!(
                !is_frontend_asset(path, DEV),
                "traversal must not be treated as an asset: {path}"
            );
        }
    }

    #[test]
    fn public_and_guest_routes_match_whole_paths_only() {
        let config = AuthConfig::default();

        assert!(config.is_public_route("/health"));
        assert!(config.is_public_route("/health/"));
        assert!(config.is_public_route("/api/auth/login"));
        assert!(config.is_guest_route("/signin"));

        for path in [
            "/healthz",
            "/health-check",
            "/health/details",
            "/api/auth/login-extra",
            "/api/auth/login/escalate",
        ] {
            assert!(
                !config.is_public_route(path),
                "prefix must not widen public access: {path}"
            );
        }

        for path in ["/signinx", "/signin/reset"] {
            assert!(
                !config.is_guest_route(path),
                "prefix must not widen guest access: {path}"
            );
        }
    }

    #[test]
    fn unknown_routes_stay_protected() {
        let config = AuthConfig::default();

        for path in ["/", "/memo", "/whatever", "/api/unknown"] {
            assert!(!config.is_public_route(path), "unexpectedly public: {path}");
        }
    }

    #[test]
    fn weak_jwt_secrets_are_rejected() {
        assert!(AuthConfig::default().validate().is_err());
        assert!(AuthConfig::new("short").validate().is_err());
        assert!(AuthConfig::new("y".repeat(31)).validate().is_err());
        assert!(AuthConfig::new("y".repeat(32)).validate().is_ok());
    }
}
