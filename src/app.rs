use std::path::PathBuf;

use axum::{Router, routing::get};
use tower_http::services::{ServeDir, ServeFile};

/// Shared state for every request handler.
#[derive(Clone)]
pub struct AppState {
    pub web_dir: PathBuf,
}

impl AppState {
    pub fn new(web_dir: PathBuf) -> Self {
        Self { web_dir }
    }
}

/// Builds the HTTP router: health, API (added later) and the SPA fallback.
pub fn router(state: AppState) -> Router {
    let index = state.web_dir.join("index.html");
    let spa = ServeDir::new(&state.web_dir).fallback(ServeFile::new(index));
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .fallback_service(spa)
        .with_state(state)
}
