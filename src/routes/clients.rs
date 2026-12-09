//! Clients (spec §4, §6). Admins manage; partners and clients see their scope.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{Connection, named_params, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::domain::charges::period;
use crate::domain::clock::today;
use crate::domain::money::totals;
use crate::domain::visibility::{Scope, charges_where, clients_where, require_admin, scope};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/clients", post(create).get(list))
        .route("/api/clients/{id}", get(detail).patch(update))
}

/// Loads visible clients (optionally one) with open and overdue totals per currency.
fn load(
    c: &Connection,
    scope: &Scope,
    today: &str,
    id: Option<&str>,
) -> Result<Vec<Value>, DbError> {
    let sql = format!(
        "SELECT c.id, c.name, c.archived_at IS NOT NULL,
                (SELECT COUNT(*) FROM requests rq WHERE rq.client_id = c.id
                  AND rq.status NOT IN ('done', 'cancelled'))
         FROM clients c
         WHERE {} AND (:id IS NULL OR c.id = :id)
         ORDER BY c.archived_at IS NOT NULL, c.name COLLATE NOCASE, c.id",
        clients_where(scope)
    );
    let mut st = c.prepare(&sql)?;
    let clients = st
        .query_map(named_params! {":scope": scope.param(), ":id": id}, |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let sums_sql = format!(
        "SELECT ch.currency, ch.amount - t.net_paid, ch.due_date < :today
         FROM charges ch JOIN charge_totals t ON t.charge_id = ch.id
         WHERE ch.client_id = :client AND ch.cancelled_at IS NULL AND ch.amount > t.net_paid AND {}",
        charges_where(scope)
    );
    let mut sums = c.prepare(&sums_sql)?;
    let mut out = Vec::with_capacity(clients.len());
    for (cid, name, archived, open_requests) in clients {
        let rows = sums
            .query_map(
                named_params! {":today": today, ":client": cid, ":scope": scope.param()},
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, bool>(2)?,
                    ))
                },
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let open = totals(rows.iter().map(|(cur, a, _)| (cur.clone(), *a)))?;
        let overdue = totals(
            rows.iter()
                .filter(|r| r.2)
                .map(|(cur, a, _)| (cur.clone(), *a)),
        )?;
        out.push(json!({
            "id": cid, "name": name, "archived": archived,
            "open": open, "overdue": overdue, "open_requests": open_requests,
        }));
    }
    Ok(out)
}

async fn list(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, ApiError> {
    let scope = scope(&actor);
    let today = today(&state.config).to_string();
    let rows = state
        .db
        .read(move |c| load(c, &scope, &today, None))
        .await?;
    Ok(Json(Value::Array(rows)))
}

async fn detail(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope(&actor);
    let today = today(&state.config).to_string();
    let mut rows = state
        .db
        .read(move |c| load(c, &scope, &today, Some(&id)))
        .await?;
    rows.pop().map(Json).ok_or(ApiError::NotFound)
}

fn clean_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() {
        Err(ApiError::Invalid("name_required"))
    } else {
        Ok(name.to_owned())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    request_id: Uuid,
    name: String,
}

async fn create(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let name = clean_name(&body.name)?;
    let today = today(&state.config).to_string();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, body.request_id, |tx| {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO clients(id, name) VALUES (?1, ?2)",
                    [&id, &name],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "client.created", "client", &id)?;
                load(tx, &Scope::All, &today, Some(&id))?
                    .pop()
                    .ok_or(ApiError::Internal)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateBody {
    request_id: Uuid,
    name: Option<String>,
    archived: Option<bool>,
}

async fn update(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let name = body.name.as_deref().map(clean_name).transpose()?;
    let today_date = today(&state.config);
    let today = today_date.to_string();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, body.request_id, |tx| {
                let found: i64 = tx
                    .query_row("SELECT COUNT(*) FROM clients WHERE id = ?1", [&id], |r| {
                        r.get(0)
                    })
                    .map_err(DbError::from)?;
                if found == 0 {
                    return Err(ApiError::NotFound);
                }
                if let Some(n) = &name {
                    tx.execute("UPDATE clients SET name = ?1 WHERE id = ?2", [n, &id])
                        .map_err(DbError::from)?;
                    audit::record(tx, &actor, "client.updated", "client", &id)?;
                }
                match body.archived {
                    Some(true) => {
                        let changed = tx
                            .execute(
                                "UPDATE clients SET archived_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                                 WHERE id = ?1 AND archived_at IS NULL",
                                [&id],
                            )
                            .map_err(DbError::from)?;
                        if changed > 0 {
                            audit::record(tx, &actor, "client.archived", "client", &id)?;
                        }
                    }
                    Some(false) => {
                        let changed = tx
                            .execute(
                                "UPDATE clients SET archived_at = NULL
                                 WHERE id = ?1 AND archived_at IS NOT NULL",
                                [&id],
                            )
                            .map_err(DbError::from)?;
                        if changed > 0 {
                            // Archived months are never billed afterwards, like a paused service.
                            tx.execute(
                                "UPDATE services SET generated_through =
                                     MAX(COALESCE(generated_through, ''), ?2)
                                 WHERE client_id = ?1 AND frequency = 'monthly' AND status = 'active'",
                                params![id, period(today_date)],
                            )
                            .map_err(DbError::from)?;
                            audit::record(tx, &actor, "client.restored", "client", &id)?;
                        }
                    }
                    None => {}
                }
                load(tx, &Scope::All, &today, Some(&id))?
                    .pop()
                    .ok_or(ApiError::Internal)
            })
        })
        .await?;
    Ok(Json(out))
}
