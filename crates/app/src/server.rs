//! HTTP server

use std::{
    net::SocketAddr,
    sync::{Arc, Once},
};

use crate::state::AppState;
use axum::{
    extract::{ConnectInfo, Request, State},
    middleware::{self, Next},
    response::Response,
    Router,
};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use yeollin_plugin::{yeollin_core::requested_from, TrustedProxies};

/// Addresses and ranges of the reverse proxies in front of the server.
pub const TRUSTED_PROXIES_VAR: &str = "YEOLLIN_TRUSTED_PROXIES";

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

    pub async fn run(self) -> anyhow::Result<()> {
        // Add middleware
        let router = self.router.layer(TraceLayer::new_for_http()).layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );
        let router = router.layer(middleware::from_fn_with_state(
            Arc::new(self.proxies),
            find_client,
        ));

        let addr = self.state.addr();
        tracing::info!("Starting Yeollin CMS server on {}", addr);

        let listener = tokio::net::TcpListener::bind(&addr).await?;
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await?;

        Ok(())
    }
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
