use std::sync::Arc;

use axum::http::{HeaderName, HeaderValue};
use axum::{Router, routing::get};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::auth::mailer::Mailer;
use crate::config::Config;
use crate::db::Db;

/// Shared state for every request handler.
#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub config: Arc<Config>,
    pub mailer: Arc<dyn Mailer>,
}

impl AppState {
    pub fn new(db: Db, config: Config, mailer: Arc<dyn Mailer>) -> Self {
        Self {
            db,
            config: Arc::new(config),
            mailer,
        }
    }
}

/// API routes (added by later tasks).
fn api() -> Router<AppState> {
    Router::new()
        .merge(crate::routes::auth::routes())
        .merge(crate::routes::me::routes())
        .merge(crate::routes::users::routes())
}

const CSP: &str = "default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; \
connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

fn header(name: &'static str, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    )
}

/// Builds the HTTP router: health, API and the SPA fallback.
pub fn router(state: AppState) -> Router {
    router_with(state, Router::new())
}

/// Same as [`router`] with extra routes merged in (used by tests).
pub fn router_with(state: AppState, extra: Router<AppState>) -> Router {
    let index = state.config.web_dir.join("index.html");
    let spa = ServeDir::new(&state.config.web_dir).fallback(ServeFile::new(index));
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .merge(api())
        .merge(extra)
        .fallback_service(spa)
        .layer(header("content-security-policy", CSP))
        .layer(header("x-content-type-options", "nosniff"))
        .layer(header("referrer-policy", "same-origin"))
        .with_state(state)
}
