//! Admin settings (spec §7): the auto-approval window.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::domain::visibility::require_admin;
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::routes::requests::auto_approve_days;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/settings", get(read).patch(update))
}

/// Settings are hidden from non-admins.
fn admin_only(actor: &Actor) -> Result<(), ApiError> {
    require_admin(actor).map_err(|_| ApiError::NotFound)
}

async fn read(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, ApiError> {
    admin_only(&actor)?;
    let days = state.db.read(auto_approve_days).await?;
    Ok(Json(json!({"auto_approve_days": days})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateBody {
    request_id: Uuid,
    auto_approve_days: i64,
}

async fn update(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    let actor = w.actor().clone();
    admin_only(&actor)?;
    if !(1..=90).contains(&body.auto_approve_days) {
        return Err(ApiError::Invalid("days_invalid"));
    }
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, body.request_id, |tx| {
                tx.execute(
                    "INSERT INTO settings(key, value) VALUES ('auto_approve_days', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [body.auto_approve_days.to_string()],
                )
                .map_err(DbError::from)?;
                audit::record(
                    tx,
                    &actor,
                    "settings.updated",
                    "settings",
                    "auto_approve_days",
                )?;
                Ok(json!({"auto_approve_days": body.auto_approve_days}))
            })
        })
        .await?;
    Ok(Json(out))
}
