//! Charges, payments and refunds (spec §6.3, §6.4). Status is computed, never stored.

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction, named_params, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::domain::clock::today;
use crate::domain::money::{ChargeStatus, charge_status, totals, valid_amount};
use crate::domain::visibility::{Scope, charges_where, require_admin, scope};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::routes::currencies::require_selectable;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/charges", post(create).get(list))
        .route("/api/charges/{id}", get(detail))
        .route("/api/charges/{id}/cancel", post(cancel))
        .route("/api/charges/{id}/payments", post(pay))
        .route("/api/payments", get(client_payments))
        .route("/api/payments/{id}/refunds", post(refund))
}

struct Filter<'a> {
    id: Option<&'a str>,
    client_id: Option<&'a str>,
    currency: Option<&'a str>,
}

/// Visible charges as JSON, with computed `net_paid`, `remaining` and `status`.
fn load(
    c: &Connection,
    scope: &Scope,
    today: NaiveDate,
    f: Filter,
) -> Result<Vec<(ChargeStatus, Value)>, DbError> {
    let sql = format!(
        "SELECT ch.id, ch.client_id, cl.name, ch.service_id, ch.period, ch.description, ch.due_date,
                ch.amount, ch.currency, ch.partner_id, u.name, ch.partner_share,
                ch.cancelled_at IS NOT NULL, t.net_paid
         FROM charges ch
         JOIN clients cl ON cl.id = ch.client_id
         JOIN charge_totals t ON t.charge_id = ch.id
         LEFT JOIN users u ON u.id = ch.partner_id
         WHERE {} AND (:id IS NULL OR ch.id = :id) AND (:client IS NULL OR ch.client_id = :client)
           AND (:currency IS NULL OR ch.currency = :currency)
         ORDER BY ch.due_date DESC, ch.created_at DESC, ch.id",
        charges_where(scope)
    );
    let mut st = c.prepare(&sql)?;
    let rows = st
        .query_map(
            named_params! {":scope": scope.param(), ":id": f.id, ":client": f.client_id, ":currency": f.currency},
            |r| {
                let amount: i64 = r.get(7)?;
                let cancelled: bool = r.get(12)?;
                let net: i64 = r.get(13)?;
                let due: String = r.get(6)?;
                let status = NaiveDate::parse_from_str(&due, "%Y-%m-%d")
                    .map(|d| charge_status(cancelled, amount, net, d, today))
                    .unwrap_or(ChargeStatus::Pending);
                let mut v = json!({
                    "id": r.get::<_, String>(0)?,
                    "client_id": r.get::<_, String>(1)?,
                    "client_name": r.get::<_, String>(2)?,
                    "service_id": r.get::<_, Option<String>>(3)?,
                    "period": r.get::<_, Option<String>>(4)?,
                    "description": r.get::<_, String>(5)?,
                    "due_date": due,
                    "amount": amount,
                    "currency": r.get::<_, String>(8)?,
                    "net_paid": net,
                    "remaining": if cancelled { 0 } else { (amount - net).max(0) },
                    "status": status,
                });
                if !scope.is_client() {
                    v["partner_id"] = json!(r.get::<_, Option<String>>(9)?);
                    v["partner_name"] = json!(r.get::<_, Option<String>>(10)?);
                    v["partner_share"] = json!(r.get::<_, i64>(11)?);
                }
                Ok((status, v))
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn entries(c: &Connection, charge_id: &str, with_reason: bool) -> Result<Vec<Value>, DbError> {
    let mut st = c.prepare(
        "SELECT 'payment', p.id, NULL, p.paid_on, p.amount, NULL, p.created_at
         FROM payments p WHERE p.charge_id = ?1
         UNION ALL
         SELECT 'refund', r.id, r.payment_id, r.refunded_on, r.amount, r.reason, r.created_at
         FROM refunds r JOIN payments p ON p.id = r.payment_id WHERE p.charge_id = ?1
         ORDER BY 4, 7",
    )?;
    let rows = st
        .query_map([charge_id], |r| {
            let mut v = json!({
                "kind": r.get::<_, String>(0)?,
                "id": r.get::<_, String>(1)?,
                "payment_id": r.get::<_, Option<String>>(2)?,
                "date": r.get::<_, String>(3)?,
                "amount": r.get::<_, i64>(4)?,
            });
            if with_reason && let Some(reason) = r.get::<_, Option<String>>(5)? {
                v["reason"] = json!(reason);
            }
            Ok(v)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn load_one(c: &Connection, scope: &Scope, today: NaiveDate, id: &str) -> Result<Value, ApiError> {
    let filter = Filter {
        id: Some(id),
        client_id: None,
        currency: None,
    };
    let (_, mut v) = load(c, scope, today, filter)?
        .pop()
        .ok_or(ApiError::NotFound)?;
    v["entries"] = Value::Array(entries(c, id, !scope.is_client())?);
    Ok(v)
}

#[derive(Deserialize)]
struct ListQuery {
    status: Option<String>,
    currency: Option<String>,
    client_id: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let wanted = q.status.unwrap_or_else(|| "open".into());
    if ![
        "open",
        "overdue",
        "partial",
        "pending",
        "paid",
        "cancelled",
        "all",
    ]
    .contains(&wanted.as_str())
    {
        return Err(ApiError::Invalid("status_invalid"));
    }
    let scope = scope(&actor);
    let today = today(&state.config);
    let rows = state
        .db
        .read(move |c| {
            let filter = Filter {
                id: None,
                client_id: q.client_id.as_deref().filter(|s| !s.is_empty()),
                currency: q.currency.as_deref().filter(|s| !s.is_empty()),
            };
            load(c, &scope, today, filter)
        })
        .await?;
    let rows: Vec<Value> = rows
        .into_iter()
        .filter(|(status, v)| match wanted.as_str() {
            "all" => true,
            "open" => *status != ChargeStatus::Cancelled && v["remaining"].as_i64() > Some(0),
            s => status.as_str() == s,
        })
        .map(|(_, v)| v)
        .collect();
    let remaining = totals(rows.iter().map(|v| {
        (
            v["currency"].as_str().unwrap_or_default().to_owned(),
            v["remaining"].as_i64().unwrap_or(0),
        )
    }))?;
    Ok(Json(json!({ "rows": rows, "remaining": remaining })))
}

async fn detail(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope(&actor);
    let today = today(&state.config);
    let v = state
        .db
        .read(move |c| load_one(c, &scope, today, &id))
        .await?;
    Ok(Json(v))
}

fn not_future(d: NaiveDate, today: NaiveDate) -> Result<(), ApiError> {
    if d > today {
        Err(ApiError::Invalid("date_in_future"))
    } else {
        Ok(())
    }
}

fn positive(amount: i64) -> Result<(), ApiError> {
    if valid_amount(amount) {
        Ok(())
    } else {
        Err(ApiError::Invalid("amount_invalid"))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    request_id: Uuid,
    client_id: String,
    description: String,
    amount: i64,
    currency: String,
    due_date: NaiveDate,
}

async fn create(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let description = body.description.trim().to_owned();
    if description.is_empty() {
        return Err(ApiError::Invalid("description_required"));
    }
    positive(body.amount)?;
    require_selectable(&body.currency)?;
    let today = today(&state.config);
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let archived: Option<bool> = tx
                    .query_row(
                        "SELECT archived_at IS NOT NULL FROM clients WHERE id = ?1",
                        [&body.client_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(DbError::from)?;
                match archived {
                    None => return Err(ApiError::Invalid("client_required")),
                    Some(true) => return Err(ApiError::Invalid("client_archived")),
                    Some(false) => {}
                }
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO charges(id, client_id, description, due_date, amount, currency)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        id,
                        body.client_id,
                        description,
                        body.due_date.to_string(),
                        body.amount,
                        body.currency
                    ],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "charge.created", "charge", &id)?;
                load_one(tx, &Scope::All, today, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestOnly {
    request_id: Uuid,
}

/// (cancelled, amount, net_paid) of a charge, or 404.
fn charge_state(tx: &Transaction, id: &str) -> Result<(bool, i64, i64), ApiError> {
    tx.query_row(
        "SELECT ch.cancelled_at IS NOT NULL, ch.amount, t.net_paid
         FROM charges ch JOIN charge_totals t ON t.charge_id = ch.id WHERE ch.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
    .map_err(DbError::from)?
    .ok_or(ApiError::NotFound)
}

async fn cancel(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<RequestOnly>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let today = today(&state.config);
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let (cancelled, _, net) = charge_state(tx, &id)?;
                if cancelled {
                    return Err(ApiError::Conflict("charge_cancelled"));
                }
                if net > 0 {
                    return Err(ApiError::Conflict("charge_has_payments"));
                }
                tx.execute(
                    "UPDATE charges SET cancelled_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
                    [&id],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "charge.cancelled", "charge", &id)?;
                load_one(tx, &Scope::All, today, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

/// Inserts a payment after the route's checks. The database triggers still guard the
/// remainder, so a concurrent overpayment becomes 409 `exceeds_remaining`.
pub fn insert_payment(
    tx: &Transaction,
    created_by: &str,
    charge_id: &str,
    paid_on: NaiveDate,
    amount: i64,
) -> Result<String, ApiError> {
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO payments(id, charge_id, paid_on, amount, created_by, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        params![id, charge_id, paid_on.to_string(), amount, created_by],
    )
    .map_err(DbError::from)?;
    Ok(id)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PayBody {
    request_id: Uuid,
    paid_on: NaiveDate,
    amount: i64,
}

async fn pay(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<PayBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let today = today(&state.config);
    positive(body.amount)?;
    not_future(body.paid_on, today)?;
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let (cancelled, amount, net) = charge_state(tx, &id)?;
                if cancelled {
                    return Err(ApiError::Conflict("charge_cancelled"));
                }
                if body.amount > amount - net {
                    return Err(ApiError::Conflict("exceeds_remaining"));
                }
                let pid = insert_payment(tx, &actor.user_id, &id, body.paid_on, body.amount)?;
                audit::record(tx, &actor, "payment.created", "payment", &pid)?;
                load_one(tx, &Scope::All, today, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefundBody {
    request_id: Uuid,
    refunded_on: NaiveDate,
    amount: i64,
    reason: String,
}

async fn refund(
    State(state): State<AppState>,
    w: Writer,
    Path(payment_id): Path<String>,
    ApiJson(body): ApiJson<RefundBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let today = today(&state.config);
    positive(body.amount)?;
    not_future(body.refunded_on, today)?;
    let reason = body.reason.trim().to_owned();
    if reason.is_empty() {
        return Err(ApiError::Invalid("reason_required"));
    }
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let (charge_id, unrefunded, paid_on): (String, i64, String) = tx
                    .query_row(
                        "SELECT p.charge_id, p.amount - COALESCE((SELECT SUM(r.amount) FROM refunds r
                                                                  WHERE r.payment_id = p.id), 0),
                                p.paid_on
                         FROM payments p WHERE p.id = ?1",
                        [&payment_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?
                    .ok_or(ApiError::NotFound)?;
                if body.refunded_on.to_string() < paid_on {
                    return Err(ApiError::Invalid("refund_before_payment"));
                }
                if body.amount > unrefunded {
                    return Err(ApiError::Conflict("exceeds_payment"));
                }
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO refunds(id, payment_id, refunded_on, amount, reason, created_by, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                    params![id, payment_id, body.refunded_on.to_string(), body.amount, reason, actor.user_id],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "refund.created", "refund", &id)?;
                load_one(tx, &Scope::All, today, &charge_id)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
struct HistoryQuery {
    year: Option<i32>,
    /// `YYYY-MM`: only that month (the admin's Today screen).
    month: Option<String>,
}

/// Payment history: payments and refunds, newest first. A client sees its own; an admin all.
async fn client_payments(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope(&actor);
    // Clients read their own history; admins read every client's. Partners have no history here.
    if matches!(scope, Scope::Partner(_)) {
        return Err(ApiError::NotFound);
    }
    // Decided by the scope's kind, never by an empty id: a client always gets its own filter.
    let only = match scope {
        Scope::All => ":scope = :scope",
        _ => "ch.client_id = :scope",
    };
    let year = q.year.map(|y| format!("{y:04}"));
    let month = q.month.filter(|m| m.len() == 7);
    let rows = state
        .db
        .read(move |c| {
            let mut st = c.prepare(&format!(
                "SELECT kind, date, amount, currency, description, charge_id FROM (
                   SELECT 'payment' AS kind, p.paid_on AS date, p.amount, ch.currency, ch.description,
                          ch.id AS charge_id, p.created_at AS at
                   FROM payments p JOIN charges ch ON ch.id = p.charge_id
                   WHERE {only}
                   UNION ALL
                   SELECT 'refund', r.refunded_on, r.amount, ch.currency, ch.description, ch.id, r.created_at
                   FROM refunds r JOIN payments p ON p.id = r.payment_id
                   JOIN charges ch ON ch.id = p.charge_id WHERE {only})
                 WHERE (:year IS NULL OR substr(date, 1, 4) = :year)
                   AND (:month IS NULL OR substr(date, 1, 7) = :month)
                 ORDER BY date DESC, at DESC"
            ))?;
            let rows = st
                .query_map(named_params! {":scope": scope.param(), ":year": year, ":month": month}, |r| {
                    Ok(json!({
                        "kind": r.get::<_, String>(0)?,
                        "date": r.get::<_, String>(1)?,
                        "amount": r.get::<_, i64>(2)?,
                        "currency": r.get::<_, String>(3)?,
                        "description": r.get::<_, String>(4)?,
                        "charge_id": r.get::<_, String>(5)?,
                    }))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(rows)
        })
        .await?;
    Ok(Json(Value::Array(rows)))
}
