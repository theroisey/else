//! Push subscriptions of the signed-in user.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::error::{ApiError, ApiJson};
use crate::idempotency;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/push/key", get(key)).route(
        "/api/push/subscriptions",
        post(subscribe).delete(unsubscribe),
    )
}

async fn key(State(state): State<AppState>, _actor: Actor) -> Json<Value> {
    Json(json!({"key": state.push.public_key()}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Keys {
    p256dh: String,
    auth: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubscribeBody {
    request_id: Uuid,
    endpoint: String,
    keys: Keys,
}

/// Browser push services only, so the server never posts to arbitrary hosts.
const PUSH_HOSTS: [&str; 2] = ["fcm.googleapis.com", "updates.push.services.mozilla.com"];
const PUSH_SUFFIXES: [&str; 2] = [".push.apple.com", ".notify.windows.com"];
/// Subscriptions kept per user; the oldest go first.
const MAX_SUBSCRIPTIONS: i64 = 10;

fn push_service(endpoint: &str) -> bool {
    let Ok(uri) = endpoint.parse::<http::Uri>() else {
        return false;
    };
    let Some(auth) = uri.authority() else {
        return false;
    };
    if uri.scheme_str() != Some("https") || auth.as_str().contains('@') || auth.port().is_some() {
        return false;
    }
    let host = auth.host().to_ascii_lowercase();
    PUSH_HOSTS.contains(&host.as_str()) || PUSH_SUFFIXES.iter().any(|s| host.ends_with(s))
}

fn decoded_len(s: &str) -> Option<usize> {
    URL_SAFE_NO_PAD
        .decode(s.trim().trim_end_matches('='))
        .ok()
        .map(|b| b.len())
}

async fn subscribe(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<SubscribeBody>,
) -> Result<Json<Value>, ApiError> {
    let actor = w.actor().clone();
    let endpoint = body.endpoint.trim().to_owned();
    if !push_service(&endpoint) || endpoint.len() > 2048 {
        return Err(ApiError::Invalid("endpoint_invalid"));
    }
    if decoded_len(&body.keys.p256dh) != Some(65) || decoded_len(&body.keys.auth) != Some(16) {
        return Err(ApiError::Invalid("keys_invalid"));
    }
    let keys =
        json!({"p256dh": body.keys.p256dh.trim(), "auth": body.keys.auth.trim()}).to_string();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, body.request_id, |tx| {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO push_subscriptions(id, user_id, endpoint, keys) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(endpoint) DO UPDATE SET user_id = excluded.user_id, keys = excluded.keys",
                    params![id, actor.user_id, endpoint, keys],
                )
                .map_err(DbError::from)?;
                let sid: String = tx
                    .query_row("SELECT id FROM push_subscriptions WHERE endpoint = ?1", [&endpoint], |r| r.get(0))
                    .map_err(DbError::from)?;
                tx.execute(
                    "DELETE FROM push_subscriptions WHERE user_id = ?1 AND id NOT IN (
                         SELECT id FROM push_subscriptions WHERE user_id = ?1
                         ORDER BY created_at DESC, rowid DESC LIMIT ?2)",
                    params![actor.user_id, MAX_SUBSCRIPTIONS],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "push.subscribed", "push_subscription", &sid)?;
                Ok(json!({"ok": true}))
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnsubscribeBody {
    request_id: Uuid,
    endpoint: String,
}

async fn unsubscribe(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<UnsubscribeBody>,
) -> Result<Json<Value>, ApiError> {
    let actor = w.actor().clone();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, body.request_id, |tx| {
                let sid: Option<String> = {
                    use rusqlite::OptionalExtension;
                    tx.query_row(
                        "SELECT id FROM push_subscriptions WHERE endpoint = ?1 AND user_id = ?2",
                        params![body.endpoint.trim(), actor.user_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(DbError::from)?
                };
                if let Some(sid) = sid {
                    tx.execute("DELETE FROM push_subscriptions WHERE id = ?1", [&sid])
                        .map_err(DbError::from)?;
                    audit::record(tx, &actor, "push.unsubscribed", "push_subscription", &sid)?;
                }
                Ok(json!({"ok": true}))
            })
        })
        .await?;
    Ok(Json(out))
}
