//! The signed-in user's in-app notifications.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::named_params;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::domain::visibility::{requests_where, scope};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/notifications", get(list))
        .route("/api/notifications/read", post(mark_read))
}

async fn list(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, ApiError> {
    let sc = scope(&actor);
    let me = actor.effective().user_id;
    let out = state
        .db
        .read(move |c| {
            let from = format!(
                "FROM notifications n JOIN requests r ON r.id = n.ref
                 WHERE n.user_id = :me AND {}",
                requests_where(&sc)
            );
            let p = named_params! {":me": me, ":scope": sc.param()};
            let unread: i64 = c.query_row(
                &format!("SELECT COUNT(*) {from} AND n.read_at IS NULL"),
                p,
                |r| r.get(0),
            )?;
            let mut st = c.prepare(&format!(
                "SELECT n.id, n.kind, r.id, r.number, n.read_at IS NOT NULL, n.created_at, r.title {from}
                 ORDER BY n.created_at DESC, n.rowid DESC LIMIT 50"
            ))?;
            let items = st
                .query_map(p, |r| {
                    Ok(json!({
                        "id": r.get::<_, String>(0)?,
                        "kind": r.get::<_, String>(1)?,
                        "request_id": r.get::<_, String>(2)?,
                        "request_number": r.get::<_, i64>(3)?,
                        "read": r.get::<_, bool>(4)?,
                        "created_at": r.get::<_, String>(5)?,
                        "request_title": r.get::<_, String>(6)?,
                    }))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(json!({"unread": unread, "items": items}))
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadBody {
    request_id: Uuid,
    ids: Option<Vec<String>>,
    request: Option<String>,
}

/// Marks the caller's notifications read. Read state is not a business record: no audit row.
async fn mark_read(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<ReadBody>,
) -> Result<Json<Value>, ApiError> {
    let actor = w.actor().clone();
    let me = actor.user_id.clone();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let now = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')";
                let n = match (&body.ids, &body.request) {
                    (Some(ids), _) => {
                        let mut n = 0;
                        for id in ids {
                            n += tx
                                .execute(
                                    &format!(
                                        "UPDATE notifications SET read_at = {now}
                                              WHERE id = ?1 AND user_id = ?2 AND read_at IS NULL"
                                    ),
                                    [id, &me],
                                )
                                .map_err(DbError::from)?;
                        }
                        n
                    }
                    (None, Some(r)) => tx
                        .execute(
                            &format!(
                                "UPDATE notifications SET read_at = {now}
                                      WHERE ref = ?1 AND user_id = ?2 AND read_at IS NULL"
                            ),
                            [r, &me],
                        )
                        .map_err(DbError::from)?,
                    (None, None) => tx
                        .execute(
                            &format!(
                                "UPDATE notifications SET read_at = {now}
                                      WHERE user_id = ?1 AND read_at IS NULL"
                            ),
                            [&me],
                        )
                        .map_err(DbError::from)?,
                };
                Ok(json!({"marked": n}))
            })
        })
        .await?;
    Ok(Json(out))
}
