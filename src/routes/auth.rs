//! Login by email code, and logout.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::app::AppState;
use crate::auth::{ViewAsExit, otp, require_origin, session};
use crate::db::DbError;
use crate::error::{ApiError, ApiJson};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/auth/code", post(request_code))
        .route("/api/auth/verify", post(verify))
        .route("/api/auth/logout", post(logout))
}

/// Client IP: the peer address, or the last `X-Forwarded-For` hop when `TRUST_PROXY` is on.
fn client_ip(state: &AppState, headers: &HeaderMap, peer: Option<SocketAddr>) -> String {
    if state.config.trust_proxy
        && let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .map(str::trim)
            .filter(|v| v.parse::<std::net::IpAddr>().is_ok())
    {
        return rate_key(ip);
    }
    peer.map(|p| rate_key(&p.ip().to_string()))
        .unwrap_or_else(|| "unknown".into())
}

#[derive(Deserialize)]
struct CodeBody {
    email: String,
}

async fn request_code(
    State(state): State<AppState>,
    headers: HeaderMap,
    ext: axum::http::Extensions,
    ApiJson(body): ApiJson<CodeBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_origin(&headers, &state)?;
    let peer = ext.get::<ConnectInfo<SocketAddr>>().map(|c| c.0);
    let ip = client_ip(&state, &headers, peer);
    let email = body.email;
    let delivery = state
        .db
        .write(move |tx| otp::request(tx, &email, &ip))
        .await
        .map_err(ApiError::from)?;
    // Mail goes out after commit and off the request path, so known and unknown
    // emails answer in the same time.
    if let Some(d) = delivery {
        let mailer = state.mailer.clone();
        let health = state.mail_health.clone();
        health.started();
        tokio::spawn(async move {
            let result = mailer.send_code(&d.to, &d.code, &d.locale).await;
            health.finished(result.as_ref().err().map(|e| e.to_string()));
        });
    }
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct VerifyBody {
    email: String,
    code: String,
}

async fn verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    ext: axum::http::Extensions,
    ApiJson(body): ApiJson<VerifyBody>,
) -> Result<Response, ApiError> {
    require_origin(&headers, &state)?;
    let peer = ext.get::<ConnectInfo<SocketAddr>>().map(|c| c.0);
    let ip = client_ip(&state, &headers, peer);
    let result = state
        .db
        .write(move |tx| otp::verify(tx, &body.email, body.code.trim(), &ip))
        .await
        .map_err(ApiError::from)?;
    let Some((token, csrf)) = result else {
        return Err(ApiError::Invalid("invalid_code"));
    };
    let cookie = session::set_cookie(&token, state.config.cookie_secure);
    let mut res = Json(json!({ "csrf": csrf })).into_response();
    res.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|_| ApiError::Internal)?,
    );
    Ok(res)
}

/// Allowed in view-as mode too: leaving the app must always work.
async fn logout(State(state): State<AppState>, w: ViewAsExit) -> Result<Response, ApiError> {
    let actor = w.actor().clone();
    state
        .db
        .write(move |tx| {
            tx.execute("DELETE FROM sessions WHERE id = ?1", [&actor.session_id])?;
            crate::audit::record(tx, &actor, "auth.logout", "user", &actor.user_id)?;
            Ok::<_, DbError>(())
        })
        .await?;
    let mut res = Json(json!({})).into_response();
    res.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&session::clear_cookie(state.config.cookie_secure))
            .map_err(|_| ApiError::Internal)?,
    );
    Ok(res)
}

/// Rate-limit key for a client IP: IPv4 as is, IPv6 reduced to its /64
/// (one subscriber usually owns a whole /64).
pub fn rate_key(ip: &str) -> String {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        _ => ip.to_owned(),
    }
}
