//! HTTP server

use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Once,
    },
    time::Duration,
};

use crate::state::AppState;
use std::future::IntoFuture;

use axum::{
    extract::{ConnectInfo, Request, State},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    Router,
};
use tower_http::cors::{AllowHeaders, Any, CorsLayer};
use tower_http::trace::TraceLayer;
use yeollin_plugin::{
    yeollin_core::{requested_as, requested_from},
    PluginError, Restart, TrustedProxies,
};

/// Addresses and ranges of the reverse proxies in front of the server.
pub const TRUSTED_PROXIES_VAR: &str = "YEOLLIN_TRUSTED_PROXIES";

/// Has the number of a request that makes something. One that comes again has the same.
const REQUEST_NUMBER: &str = "idempotency-key";
const NUMBER_LENGTHS: std::ops::RangeInclusive<usize> = 16..=64;
/// How long requests may take to end once the server is asked to start again. Some never do.
const LAST_REQUESTS: Duration = Duration::from_secs(3);

/// Why the server has stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    Ended,
    /// Someone wants it to start again.
    ToRestart,
}

pub struct Server {
    router: Router,
    state: AppState,
    proxies: TrustedProxies,
}

impl Server {
    pub fn new(router: Router, state: AppState, proxies: TrustedProxies) -> Self {
        Self {
            router,
            state,
            proxies,
        }
    }

    pub async fn run(self, restart: Restart) -> anyhow::Result<Stopped> {
        // Add middleware
        let router = self.router.layer(middleware::from_fn(number_request));
        let router = router
            .layer(TraceLayer::new_for_http().make_span_with(request_span))
            .layer(for_other_sites());
        let router = router.layer(middleware::from_fn_with_state(
            Arc::new(self.proxies),
            find_client,
        ));

        let addr = self.state.addr();
        tracing::info!("Starting Yeollin CMS server on {}", addr);

        let listener = tokio::net::TcpListener::bind(&addr).await?;
        let asked = Arc::new(AtomicBool::new(false));
        let service = router.into_make_service_with_connect_info::<SocketAddr>();
        let own = asked.clone();
        let served = axum::serve(listener, service).with_graceful_shutdown(async move {
            restart.asked().await;
            own.store(true, Ordering::SeqCst);
        });
        let too_long = async {
            while !asked.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            tokio::time::sleep(LAST_REQUESTS).await;
        };
        tokio::select! {
            ended = served.into_future() => ended?,
            () = too_long => tracing::warn!("Some requests were cut off"),
        }
        Ok(if asked.load(Ordering::SeqCst) { Stopped::ToRestart } else { Stopped::Ended })
    }
}

/// Sites read the public API from the browsers of their visitors, too. There are no cookies, so
/// this lets nobody act for someone else. Browsers do not take `*` for `Authorization`, which
/// members send, so the answer names the headers that they ask for.
fn for_other_sites() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(AllowHeaders::mirror_request())
}

/// What the log says about a request. Not what comes after the `?`: it can have a name that
/// someone looked for, a key, or a token.
fn request_span(request: &Request) -> tracing::Span {
    tracing::debug_span!("request", method = %request.method(), path = request.uri().path())
}

/// Tells handlers who the request comes from, as an `Extension<ClientIp>`, and the
/// audit history as well.
async fn find_client(
    State(proxies): State<Arc<TrustedProxies>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    mut request: Request,
    next: Next,
) -> Response {
    static OVERLOOKED: Once = Once::new();
    if proxies.overlooks(request.headers()) {
        OVERLOOKED.call_once(|| {
            tracing::warn!(
                peer = %peer.ip(),
                "Requests come through a proxy that {TRUSTED_PROXIES_VAR} does not name, so everyone behind it counts as one address"
            );
        });
    }
    let client = proxies.client(peer.ip(), request.headers());
    request.extensions_mut().insert(client);
    requested_from(client.0, next.run(request)).await
}

/// Lets a transaction find out whether the request has come before.
async fn number_request(request: Request, next: Next) -> Response {
    let Some(number) = request.headers().get(REQUEST_NUMBER) else {
        return next.run(request).await;
    };
    // Others would mix up requests that have nothing to do with each other.
    let is_plain = |number: &&str| {
        NUMBER_LENGTHS.contains(&number.len())
            && number.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    };
    match number.to_str().ok().filter(is_plain).map(str::to_string) {
        Some(number) => requested_as(number, next.run(request)).await,
        None => PluginError::bad_request("Idempotency-Key needs 16 to 64 letters, digits, or hyphens")
            .with_code("INVALID_REQUEST_NUMBER")
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use axum::{body::Body, http::StatusCode, routing::post};
    use rstest::rstest;
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn other_sites_may_send_the_token_of_a_member() {
        let router = Router::new().route("/", post(|| async {})).layer(for_other_sites());
        let asked = Request::builder()
            .method("OPTIONS")
            .uri("/")
            .header("origin", "https://www.example.com")
            .header("access-control-request-method", "POST")
            .header("access-control-request-headers", "authorization,idempotency-key")
            .body(Body::empty())
            .unwrap();
        let answer = router.oneshot(asked).await.unwrap();
        let header = |name: &str| answer.headers()[name].to_str().unwrap().to_string();
        assert_eq!(header("access-control-allow-origin"), "*");
        assert_eq!(header("access-control-allow-headers"), "authorization,idempotency-key");
        assert!(!answer.headers().contains_key("access-control-allow-credentials"));
    }

    #[test]
    fn the_log_has_no_address_with_what_someone_typed() {
        #[derive(Clone, Default)]
        struct Written(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Written {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let written = Written::default();
        let own = written.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || own.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            let request = Request::get("/signin?username=kim&password=hidden");
            request_span(&request.body(Body::empty()).unwrap()).in_scope(|| tracing::info!("asked"));
        });

        let log = String::from_utf8(written.0.lock().unwrap().clone()).unwrap();
        assert!(log.contains("/signin") && log.contains("asked"), "{log}");
        assert!(!log.contains("kim") && !log.contains("hidden"), "{log}");
    }

    #[rstest]
    #[case::none(None, StatusCode::OK)]
    #[case::a_uuid(Some("0b6f0b1e-7d0c-4f8e-9d5a-2f1c8a7b6e5d"), StatusCode::OK)]
    #[case::too_short(Some("1"), StatusCode::BAD_REQUEST)]
    #[case::too_long(Some("0123456789012345678901234567890123456789012345678901234567890123456789"), StatusCode::BAD_REQUEST)]
    #[case::other_characters(Some("0123456789 abcdef"), StatusCode::BAD_REQUEST)]
    #[tokio::test]
    async fn only_takes_numbers_that_are_hard_to_mix_up(
        #[case] number: Option<&str>,
        #[case] status: StatusCode,
    ) {
        let router = Router::new()
            .route("/", post(|| async {}))
            .layer(middleware::from_fn(number_request));
        let mut request = Request::post("/");
        if let Some(number) = number {
            request = request.header(REQUEST_NUMBER, number);
        }
        let answer = router.oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(answer.status(), status);
    }
}
