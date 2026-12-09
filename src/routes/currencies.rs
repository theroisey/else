//! Currency list with exponents (spec §6.1).

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::app::AppState;
use crate::auth::Actor;
use crate::db::DbError;
use crate::error::ApiError;

/// Currencies that new services, charges and moves may use.
pub const SELECTABLE: [&str; 4] = ["EUR", "USD", "TRY", "GBP"];

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/currencies", get(list))
}

async fn list(State(state): State<AppState>, _actor: Actor) -> Result<Json<Value>, ApiError> {
    let rows = state
        .db
        .read(|c| {
            let mut st = c.prepare("SELECT code, exponent FROM currencies ORDER BY code")?;
            let rows = st
                .query_map([], |r| {
                    let code: String = r.get(0)?;
                    Ok(json!({
                        "selectable": SELECTABLE.contains(&code.as_str()),
                        "exponent": r.get::<_, i64>(1)?,
                        "code": code,
                    }))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(rows)
        })
        .await?;
    Ok(Json(Value::Array(rows)))
}

/// 422 unless the currency may be chosen for new money records.
pub fn require_selectable(currency: &str) -> Result<(), ApiError> {
    if SELECTABLE.contains(&currency) {
        Ok(())
    } else {
        Err(ApiError::Invalid("currency_not_selectable"))
    }
}
