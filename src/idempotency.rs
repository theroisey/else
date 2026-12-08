//! Double-submit protection: a repeated client `request_id` returns the first response.

use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::Value;
use uuid::Uuid;

use crate::db::DbError;
use crate::error::ApiError;

/// Runs `f` once per `request_id`. Must be called inside the write transaction of the change,
/// so the stored response commits or rolls back together with it.
pub fn run<F>(tx: &Transaction, user_id: &str, request_id: Uuid, f: F) -> Result<Value, ApiError>
where
    F: FnOnce(&Transaction) -> Result<Value, ApiError>,
{
    let key = request_id.to_string();
    let hit: Option<(String, String)> = tx
        .query_row(
            "SELECT user_id, response FROM idempotency WHERE request_id = ?1",
            [&key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(DbError::from)?;
    if let Some((owner, response)) = hit {
        if owner != user_id {
            return Err(ApiError::Conflict("request_id_reused"));
        }
        return serde_json::from_str(&response).map_err(|_| ApiError::Internal);
    }
    let out = f(tx)?;
    tx.execute(
        "INSERT INTO idempotency(request_id, user_id, response) VALUES (?1, ?2, ?3)",
        params![key, user_id, out.to_string()],
    )
    .map_err(DbError::from)?;
    Ok(out)
}
