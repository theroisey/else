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
    pub mail_health: Arc<MailHealth>,
    pub push: Arc<dyn crate::push::PushSender>,
    /// Wakes the push worker after a write that created notifications.
    pub push_wake: Arc<tokio::sync::Notify>,
}

/// Login-code delivery health: consecutive failures and sends still in flight.
#[derive(Default)]
pub struct MailHealth {
    failures: std::sync::atomic::AtomicU32,
    in_flight: std::sync::atomic::AtomicUsize,
}

impl MailHealth {
    pub fn consecutive_failures(&self) -> u32 {
        self.failures.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn in_flight(&self) -> usize {
        self.in_flight.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn started(&self) {
        self.in_flight
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    /// Records the outcome. Three or more failures in a row log at `error` level,
    /// so an SMTP outage is visible even though users always see "code sent".
    pub fn finished(&self, error: Option<String>) {
        use std::sync::atomic::Ordering::Relaxed;
        match error {
            None => self.failures.store(0, Relaxed),
            Some(e) => {
                let n = self.failures.fetch_add(1, Relaxed) + 1;
                if n >= 3 {
                    tracing::error!(consecutive_failures = n, error = %e, "login code delivery is failing");
                } else {
                    tracing::warn!(error = %e, "login code delivery failed");
                }
            }
        }
        self.in_flight.fetch_sub(1, Relaxed);
    }
    /// Waits up to `limit` for pending sends (used on shutdown).
    pub async fn drain(&self, limit: std::time::Duration) {
        let deadline = tokio::time::Instant::now() + limit;
        while self.in_flight() > 0 && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }
}

impl AppState {
    pub fn new(
        db: Db,
        config: Config,
        mailer: Arc<dyn Mailer>,
        push: Arc<dyn crate::push::PushSender>,
    ) -> Self {
        Self {
            db,
            config: Arc::new(config),
            mailer,
            mail_health: Arc::default(),
            push,
            push_wake: Arc::default(),
        }
    }
}

/// API routes (added by later tasks).
fn api() -> Router<AppState> {
    Router::new()
        .route(
            "/api/{*rest}",
            axum::routing::any(|| async { crate::error::ApiError::NotFound }),
        )
        .merge(crate::routes::auth::routes())
        .merge(crate::routes::me::routes())
        .merge(crate::routes::users::routes())
        .merge(crate::routes::clients::routes())
        .merge(crate::routes::currencies::routes())
        .merge(crate::routes::services::routes())
        .merge(crate::routes::charges::routes())
        .merge(crate::routes::partners::routes())
        .merge(crate::routes::expenses::routes())
        .merge(crate::routes::files::routes())
        .merge(crate::routes::notifications::routes())
        .merge(crate::routes::requests::routes())
        .merge(crate::routes::settings::routes())
        .merge(crate::routes::push::routes())
        .merge(crate::routes::tasks::routes())
        .merge(crate::routes::reminders::routes())
        .merge(crate::routes::recurring::routes())
        .merge(crate::routes::audit::routes())
        .merge(crate::routes::search::routes())
}

const CSP: &str = "default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; \
connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

fn header(name: &'static str, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    )
}

/// Re-sends the session cookie when the extractor slid the session expiry.
async fn slide_cookie(
    axum::extract::State(state): axum::extract::State<AppState>,
    mut req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let token = crate::auth::session::token_from_headers(req.headers()).map(str::to_owned);
    let signal = crate::auth::session::SlideSignal::default();
    req.extensions_mut().insert(signal.clone());
    let mut res = next.run(req).await;
    if signal.0.load(std::sync::atomic::Ordering::Relaxed)
        && !res.headers().contains_key(axum::http::header::SET_COOKIE)
        && let Some(token) = token
        && let Ok(v) = HeaderValue::from_str(&crate::auth::session::set_cookie(
            &token,
            state.config.cookie_secure,
        ))
    {
        res.headers_mut().insert(axum::http::header::SET_COOKIE, v);
    }
    res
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
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            slide_cookie,
        ))
        // File downloads set their own stricter CSP; everything else gets the app's.
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(CSP),
        ))
        .layer(header("x-content-type-options", "nosniff"))
        .layer(header("referrer-policy", "same-origin"))
        .with_state(state)
}
