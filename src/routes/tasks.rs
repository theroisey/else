//! Tasks (spec §8). Admins and partners only; clients get 404 everywhere.

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, named_params, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::domain::visibility::{Scope, tasks_where};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::work::{assignees, check_assignee, check_client, clean_title, work_scope};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/tasks", post(create).get(list))
        .route("/api/tasks/assignees", get(list_assignees))
        .route("/api/tasks/{id}/done", post(set_done))
}

const SELECT: &str = "SELECT t.id, t.title, t.client_id, c.name, t.assignee_id, u.name, t.due_date,
                             t.group_name, t.done_at IS NOT NULL, t.request_id, r.number
                      FROM tasks t
                      JOIN users u ON u.id = t.assignee_id
                      LEFT JOIN clients c ON c.id = t.client_id
                      LEFT JOIN requests r ON r.id = t.request_id";
const ORDER: &str = "ORDER BY t.group_name, t.done_at IS NOT NULL, t.due_date IS NULL, t.due_date,
                     t.created_at, t.rowid";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?,
        "title": r.get::<_, String>(1)?,
        "client_id": r.get::<_, Option<String>>(2)?,
        "client_name": r.get::<_, Option<String>>(3)?,
        "assignee_id": r.get::<_, String>(4)?,
        "assignee_name": r.get::<_, String>(5)?,
        "due_date": r.get::<_, Option<String>>(6)?,
        "group": r.get::<_, String>(7)?,
        "done": r.get::<_, bool>(8)?,
        "request_id": r.get::<_, Option<String>>(9)?,
        "request_number": r.get::<_, Option<i64>>(10)?,
    }))
}

/// One task, if the scope sees it.
fn load_one(c: &Connection, sc: &Scope, id: &str) -> Result<Value, ApiError> {
    c.query_row(
        &format!("{SELECT} WHERE t.id = :id AND {}", tasks_where(sc)),
        named_params! {":id": id, ":scope": sc.param()},
        row,
    )
    .optional()
    .map_err(DbError::from)?
    .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
struct ListQuery {
    client_id: Option<String>,
    state: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let sc = work_scope(&actor)?;
    let open_only = match q.state.as_deref() {
        None | Some("all") => false,
        Some("open") => true,
        Some(_) => return Err(ApiError::Invalid("state_invalid")),
    };
    let client = q.client_id.unwrap_or_default();
    let out = state
        .db
        .read(move |c| {
            let mut st = c.prepare(&format!(
                "{SELECT} WHERE {} AND (:client = '' OR t.client_id = :client)
                   AND (:open = 0 OR t.done_at IS NULL) {ORDER}",
                tasks_where(&sc)
            ))?;
            let items = st
                .query_map(
                    named_params! {":scope": sc.param(), ":client": client, ":open": open_only},
                    row,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(json!({"items": items}))
        })
        .await?;
    Ok(Json(out))
}

async fn list_assignees(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<Value>, ApiError> {
    work_scope(&actor)?;
    let rows = state.db.read(move |c| assignees(c, &actor)).await?;
    Ok(Json(json!(
        rows.into_iter()
            .map(|(id, name)| json!({"id": id, "name": name}))
            .collect::<Vec<_>>()
    )))
}

/// `YYYY-MM-DD`, or 422 `date_invalid`.
pub fn parse_date(s: &str) -> Result<NaiveDate, ApiError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| ApiError::Invalid("date_invalid"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    request_id: Uuid,
    title: String,
    assignee_id: String,
    due_date: Option<String>,
    client_id: Option<String>,
    group: Option<String>,
}

async fn create(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    let sc = work_scope(w.actor())?;
    let actor = w.actor().clone();
    let title = clean_title(&body.title)?;
    let due = match body.due_date.as_deref().filter(|d| !d.is_empty()) {
        Some(d) => Some(parse_date(d)?.to_string()),
        None => None,
    };
    let group: String = body
        .group
        .unwrap_or_default()
        .trim()
        .chars()
        .take(80)
        .collect();
    let group = if group.is_empty() {
        "Genel".to_owned()
    } else {
        group
    };
    let client_id = body.client_id.filter(|c| !c.is_empty());
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                check_assignee(tx, &actor, &body.assignee_id)?;
                check_client(tx, &sc, client_id.as_deref())?;
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO tasks(id, title, client_id, assignee_id, due_date, group_name)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![id, title, client_id, body.assignee_id, due, group],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "task.created", "task", &id)?;
                load_one(tx, &sc, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoneBody {
    request_id: Uuid,
    done: bool,
}

/// Completes or reopens a visible task (an admin or the assignee). Sending the current state
/// again changes nothing.
async fn set_done(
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
                // A partner sees their clients' tasks but completes only their own.
                if actor.role != crate::auth::Role::Admin
                    && cur["assignee_id"] != actor.user_id.as_str()
                {
                    return Err(ApiError::Forbidden);
                }
                if cur["done"] == body.done {
                    return Ok(cur);
                }
                tx.execute(
                    "UPDATE tasks SET done_at = CASE WHEN ?2 THEN strftime('%Y-%m-%dT%H:%M:%SZ', 'now') END
                     WHERE id = ?1",
                    params![id, body.done],
                )
                .map_err(DbError::from)?;
                let action = if body.done { "task.done" } else { "task.reopened" };
                audit::record(tx, &actor, action, "task", &id)?;
                load_one(tx, &sc, &id)
            })
        })
        .await?;
    Ok(Json(out))
}
