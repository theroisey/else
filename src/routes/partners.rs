//! Partner accounts (spec §6.5). Admins see every partner; a partner sees only itself.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::domain::clock::today;
use crate::domain::money::valid_amount;
use crate::domain::partner::{balances, ledger};
use crate::domain::visibility::{Scope, require_admin, scope};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::routes::currencies::require_selectable;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/partners", get(list))
        .route("/api/partners/{id}", get(detail))
        .route("/api/partner-moves", post(create_move))
}

fn client_names(c: &Connection, partner: &str) -> Result<Vec<String>, DbError> {
    let mut st = c.prepare(
        "SELECT name FROM clients WHERE id IN (
             SELECT s.client_id FROM services s JOIN service_terms t ON t.service_id = s.id
             WHERE t.partner_id = ?1
             UNION SELECT client_id FROM charges WHERE partner_id = ?1)
         ORDER BY name COLLATE NOCASE",
    )?;
    let v = st
        .query_map([partner], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(v)
}

async fn list(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, ApiError> {
    if !matches!(scope(&actor), Scope::All) {
        return Err(ApiError::NotFound);
    }
    let rows = state
        .db
        .read(|c| {
            let mut st = c.prepare(
                "SELECT id, name, email, status FROM users WHERE role = 'partner'
                 ORDER BY status = 'disabled', name COLLATE NOCASE, id",
            )?;
            let partners = st
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut out = Vec::new();
            for (id, name, email, status) in partners {
                let lines = ledger(c, &id)?;
                out.push(json!({
                    "id": id, "name": name, "email": email, "status": status,
                    "clients": client_names(c, &id)?,
                    "balances": balances(&lines)?,
                }));
            }
            Ok::<_, DbError>(out)
        })
        .await?;
    Ok(Json(Value::Array(rows)))
}

fn load_detail(c: &Connection, id: &str, today: NaiveDate) -> Result<Value, ApiError> {
    let row: Option<(String, String)> = c
        .query_row(
            "SELECT name, email FROM users WHERE id = ?1 AND role = 'partner'",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(DbError::from)?;
    let (name, email) = row.ok_or(ApiError::NotFound)?;
    let mut st = c
        .prepare(
            "SELECT cl.name, s.name, s.frequency, t.amount, t.currency, t.partner_share, s.status,
                    COALESCE((SELECT c.partner_id FROM service_terms c WHERE c.service_id = s.id
                              AND c.effective_from <= ?2 ORDER BY c.effective_from DESC LIMIT 1),
                             (SELECT c.partner_id FROM service_terms c WHERE c.service_id = s.id
                              ORDER BY c.effective_from LIMIT 1), '') <> ?1 AS former
             FROM services s JOIN clients cl ON cl.id = s.client_id
             JOIN service_terms t ON t.service_id = s.id
             WHERE t.partner_id = ?1
               AND t.effective_from = (SELECT MAX(t2.effective_from) FROM service_terms t2
                                       WHERE t2.service_id = s.id AND t2.partner_id = ?1)
             ORDER BY former, cl.name COLLATE NOCASE, s.name COLLATE NOCASE",
        )
        .map_err(DbError::from)?;
    let services = st
        .query_map(params![id, today.to_string()], |r| {
            Ok(json!({
                "client_name": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "frequency": r.get::<_, String>(2)?,
                "amount": r.get::<_, i64>(3)?,
                "currency": r.get::<_, String>(4)?,
                "partner_share": r.get::<_, i64>(5)?,
                "status": r.get::<_, String>(6)?,
                "former": r.get::<_, bool>(7)?,
            }))
        })
        .map_err(DbError::from)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(DbError::from)?;
    let lines = ledger(c, id)?;
    Ok(json!({
        "id": id, "name": name, "email": email,
        "balances": balances(&lines)?, "services": services, "lines": lines,
    }))
}

async fn detail(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    match scope(&actor) {
        Scope::All => {}
        Scope::Partner(me) if me == id => {}
        _ => return Err(ApiError::NotFound),
    }
    let today = today(&state.config);
    let v = state.db.read(move |c| load_detail(c, &id, today)).await?;
    Ok(Json(v))
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Direction {
    RoiseyToPartner,
    PartnerToRoisey,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveBody {
    request_id: Uuid,
    partner_id: String,
    direction: Direction,
    moved_on: NaiveDate,
    amount: i64,
    currency: String,
    note: Option<String>,
}

async fn create_move(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<MoveBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    require_selectable(&body.currency)?;
    if !valid_amount(body.amount) {
        return Err(ApiError::Invalid("amount_invalid"));
    }
    let today = today(&state.config);
    if body.moved_on > today {
        return Err(ApiError::Invalid("date_in_future"));
    }
    let note = body
        .note
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty());
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, body.request_id, |tx| {
                let ok: i64 = tx
                    .query_row(
                        "SELECT COUNT(*) FROM users WHERE id = ?1 AND role = 'partner'",
                        [&body.partner_id],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                if ok == 0 {
                    return Err(ApiError::Invalid("partner_invalid"));
                }
                let id = Uuid::new_v4().to_string();
                let direction = match body.direction {
                    Direction::RoiseyToPartner => "roisey_to_partner",
                    Direction::PartnerToRoisey => "partner_to_roisey",
                };
                tx.execute(
                    "INSERT INTO partner_moves(id, partner_id, direction, moved_on, amount, currency, note, created_by)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![id, body.partner_id, direction, body.moved_on.to_string(), body.amount,
                            body.currency, note, actor.user_id],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "partner_move.created", "partner_move", &id)?;
                load_detail(tx, &body.partner_id, today)
            })
        })
        .await?;
    Ok(Json(out))
}
