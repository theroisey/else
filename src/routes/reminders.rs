//! Reminders (spec §8). Admins and partners only; clients get 404 everywhere.

use axum::extract::{Path, Query, State};
use axum::routing::post;
use axum::{Json, Router};
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use rusqlite::{Connection, OptionalExtension, Transaction, named_params, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Role, Writer};
use crate::db::DbError;
use crate::domain::visibility::{Scope, reminders_where};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::work::{check_client, clean_title, work_scope};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/reminders", post(create).get(list))
        .route("/api/reminders/{id}/done", post(mark_done))
}

const SELECT: &str = "SELECT m.id, m.text, m.at, m.owner_id, u.name, m.client_id, c.name,
                             m.fired_at IS NOT NULL, m.done_at IS NOT NULL
                      FROM reminders m
                      JOIN users u ON u.id = m.owner_id
                      LEFT JOIN clients c ON c.id = m.client_id";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?,
        "text": r.get::<_, String>(1)?,
        "at": r.get::<_, String>(2)?,
        "owner_id": r.get::<_, String>(3)?,
        "owner_name": r.get::<_, String>(4)?,
        "client_id": r.get::<_, Option<String>>(5)?,
        "client_name": r.get::<_, Option<String>>(6)?,
        "fired": r.get::<_, bool>(7)?,
        "done": r.get::<_, bool>(8)?,
    }))
}

fn load_one(c: &Connection, sc: &Scope, id: &str) -> Result<Value, ApiError> {
    c.query_row(
        &format!("{SELECT} WHERE m.id = :id AND {}", reminders_where(sc)),
        named_params! {":id": id, ":scope": sc.param()},
        row,
    )
    .optional()
    .map_err(DbError::from)?
    .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
struct ListQuery {
    state: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let sc = work_scope(&actor)?;
    let open_only = match q.state.as_deref() {
        None | Some("open") => true,
        Some("all") => false,
        Some(_) => return Err(ApiError::Invalid("state_invalid")),
    };
    let out = state
        .db
        .read(move |c| {
            let mut st = c.prepare(&format!(
                "{SELECT} WHERE {} AND (:open = 0 OR m.done_at IS NULL) ORDER BY m.at, m.rowid",
                reminders_where(&sc)
            ))?;
            let items = st
                .query_map(
                    named_params! {":scope": sc.param(), ":open": open_only},
                    row,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(json!({"items": items}))
        })
        .await?;
    Ok(Json(out))
}

/// Local `YYYY-MM-DDTHH:MM` in the configured timezone, as UTC. An ambiguous local time takes
/// the earliest instant; a time that does not exist is 422 `at_invalid`.
pub fn parse_local(s: &str, tz: chrono_tz::Tz) -> Result<DateTime<Utc>, ApiError> {
    let invalid = ApiError::Invalid("at_invalid");
    if s.len() != 16 {
        return Err(invalid);
    }
    let naive = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").map_err(|_| invalid)?;
    tz.from_local_datetime(&naive)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
        .ok_or(ApiError::Invalid("at_invalid"))
}

fn utc_text(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    request_id: Uuid,
    text: String,
    at: String,
    client_id: Option<String>,
}

async fn create(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    let sc = work_scope(w.actor())?;
    let actor = w.actor().clone();
    let text = clean_title(&body.text)?;
    let at = utc_text(parse_local(&body.at, state.config.timezone)?);
    let client_id = body.client_id.filter(|c| !c.is_empty());
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                check_client(tx, &sc, client_id.as_deref())?;
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO reminders(id, text, at, owner_id, client_id) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, text, at, actor.user_id, client_id],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "reminder.created", "reminder", &id)?;
                load_one(tx, &sc, &id)
            })
        })
        .await?;
    // A reminder set in the past fires on the next minute tick.
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoneBody {
    request_id: Uuid,
}

/// The owner or an admin closes a reminder; its notification is marked read.
async fn mark_done(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<DoneBody>,
) -> Result<Json<Value>, ApiError> {
    let sc = work_scope(w.actor())?;
    let actor = w.actor().clone();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let cur = load_one(tx, &sc, &id)?;
                if actor.role != Role::Admin && cur["owner_id"] != actor.user_id.as_str() {
                    return Err(ApiError::Forbidden);
                }
                if cur["done"] == true {
                    return Ok(cur);
                }
                tx.execute(
                    "UPDATE reminders SET done_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
                    [&id],
                )
                .map_err(DbError::from)?;
                tx.execute(
                    "UPDATE notifications SET read_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                     WHERE kind = 'reminder' AND ref = ?1 AND read_at IS NULL",
                    [&id],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "reminder.done", "reminder", &id)?;
                load_one(tx, &sc, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

/// Fires every due reminder once: marks it fired and notifies its owner unless disabled.
/// Returns how many fired.
pub fn fire_due(tx: &Transaction, now: DateTime<Utc>) -> Result<usize, DbError> {
    let due: Vec<(String, String, bool)> = {
        let mut st = tx.prepare(
            "SELECT m.id, m.owner_id, u.status = 'disabled'
             FROM reminders m INDEXED BY reminders_due JOIN users u ON u.id = m.owner_id
             WHERE m.fired_at IS NULL AND m.done_at IS NULL AND m.at <= ?1
             ORDER BY m.at",
        )?;
        st.query_map([utc_text(now)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (id, owner, disabled) in &due {
        tx.execute(
            "UPDATE reminders SET fired_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
            [id],
        )?;
        if !disabled {
            tx.execute(
                "INSERT INTO notifications(id, user_id, kind, ref, created_at)
                 VALUES (?1, ?2, 'reminder', ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                params![Uuid::new_v4().to_string(), owner, id],
            )?;
        }
        audit::record_system(tx, "reminder.fired", "reminder", id)?;
    }
    Ok(due.len())
}
