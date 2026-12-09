//! Double-submit protection: a repeated client `request_id` returns the first response.

use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::Value;
use uuid::Uuid;

use crate::auth::Actor;
use crate::db::DbError;
use crate::error::ApiError;

/// Runs `f` once per `request_id`. Must be called inside the write transaction of the change,
/// so the stored response commits or rolls back together with it. The id answers only for the
/// same user and the same write (`actor.write_scope`); anything else is 409 `request_id_reused`.
pub fn run<F>(tx: &Transaction, actor: &Actor, request_id: Uuid, f: F) -> Result<Value, ApiError>
where
    F: FnOnce(&Transaction) -> Result<Value, ApiError>,
{
    let key = request_id.to_string();
    let (user_id, scope) = (actor.user_id.as_str(), actor.write_scope.as_str());
    let hit: Option<(String, String, String)> = tx
        .query_row(
            "SELECT user_id, scope, response FROM idempotency WHERE request_id = ?1",
            [&key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(DbError::from)?;
    if let Some((owner, stored, response)) = hit {
        if owner != user_id || (!stored.is_empty() && stored != scope) {
            return Err(ApiError::Conflict("request_id_reused"));
        }
        return serde_json::from_str(&response).map_err(|_| ApiError::Internal);
    }
    let out = f(tx)?;
    tx.execute(
        "INSERT INTO idempotency(request_id, user_id, scope, response) VALUES (?1, ?2, ?3, ?4)",
        params![key, user_id, scope, out.to_string()],
    )
    .map_err(DbError::from)?;
    Ok(out)
}
