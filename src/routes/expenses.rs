//! Company expenses. Admin only; every other role gets 404 (spec §4).

use axum::extract::{Path, Query, State};
use axum::routing::post;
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
use crate::domain::money::{totals, valid_amount};
use crate::domain::visibility::{Scope, scope};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::routes::currencies::require_selectable;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/expenses", post(create).get(list))
        .route("/api/expenses/{id}/paid", post(mark_paid))
}

fn admin_only(actor: &Actor) -> Result<(), ApiError> {
    match scope(actor) {
        Scope::All if actor.role == crate::auth::Role::Admin => Ok(()),
        _ => Err(ApiError::NotFound),
    }
}

const SELECT: &str = "SELECT e.id, e.title, e.category, e.client_id, c.name, e.amount, e.currency,
                             e.expense_date, e.paid, e.note
                      FROM expenses e LEFT JOIN clients c ON c.id = e.client_id";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?,
        "title": r.get::<_, String>(1)?,
        "category": r.get::<_, String>(2)?,
        "client_id": r.get::<_, Option<String>>(3)?,
        "client_name": r.get::<_, Option<String>>(4)?,
        "amount": r.get::<_, i64>(5)?,
        "currency": r.get::<_, String>(6)?,
        "expense_date": r.get::<_, String>(7)?,
        "paid": r.get::<_, bool>(8)?,
        "note": r.get::<_, Option<String>>(9)?,
    }))
}

fn load_one(c: &Connection, id: &str) -> Result<Value, ApiError> {
    c.query_row(&format!("{SELECT} WHERE e.id = ?1"), [id], row)
        .optional()
        .map_err(DbError::from)?
        .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
struct ListQuery {
    month: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    admin_only(&actor)?;
    let month = q
        .month
        .unwrap_or_else(|| today(&state.config).format("%Y-%m").to_string());
    let rows = state
        .db
        .read(|c| {
            let mut st = c.prepare(&format!(
                "{SELECT} ORDER BY e.expense_date DESC, e.created_at DESC"
            ))?;
            let v = st
                .query_map([], row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(v)
        })
        .await?;
    let pick = |v: &Value| {
        (
            v["currency"].as_str().unwrap_or_default().to_owned(),
            v["amount"].as_i64().unwrap_or(0),
        )
    };
    let month_total = totals(
        rows.iter()
            .filter(|v| {
                v["expense_date"]
                    .as_str()
                    .is_some_and(|d| d.starts_with(&month))
            })
            .map(pick),
    )?;
    let unpaid_total = totals(rows.iter().filter(|v| v["paid"] == false).map(pick))?;
    Ok(Json(
        json!({"rows": rows, "month_total": month_total, "unpaid_total": unpaid_total}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    request_id: Uuid,
    title: String,
    category: String,
    client_id: Option<String>,
    amount: i64,
    currency: String,
    expense_date: NaiveDate,
    paid: bool,
    note: Option<String>,
}

async fn create(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    admin_only(w.actor())?;
    let actor = w.actor().clone();
    let title = body.title.trim().to_owned();
    let category = body.category.trim().to_owned();
    if title.is_empty() {
        return Err(ApiError::Invalid("title_required"));
    }
    if category.is_empty() {
        return Err(ApiError::Invalid("category_required"));
    }
    if !valid_amount(body.amount) {
        return Err(ApiError::Invalid("amount_invalid"));
    }
    require_selectable(&body.currency)?;
    let client_id = body.client_id.filter(|c| !c.is_empty());
    let note = body
        .note
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty());
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, body.request_id, |tx| {
                if let Some(cid) = &client_id {
                    let n: i64 = tx
                        .query_row("SELECT COUNT(*) FROM clients WHERE id = ?1", [cid], |r| r.get(0))
                        .map_err(DbError::from)?;
                    if n == 0 {
                        return Err(ApiError::Invalid("client_required"));
                    }
                }
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO expenses(id, title, category, client_id, amount, currency, expense_date, paid, note)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![id, title, category, client_id, body.amount, body.currency,
                            body.expense_date.to_string(), body.paid, note],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "expense.created", "expense", &id)?;
                load_one(tx, &id)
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

async fn mark_paid(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<RequestOnly>,
) -> Result<Json<Value>, ApiError> {
    admin_only(w.actor())?;
    let actor = w.actor().clone();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, body.request_id, |tx| {
                let changed = tx
                    .execute(
                        "UPDATE expenses SET paid = 1 WHERE id = ?1 AND paid = 0",
                        [&id],
                    )
                    .map_err(DbError::from)?;
                if changed > 0 {
                    audit::record(tx, &actor, "expense.paid", "expense", &id)?;
                }
                load_one(tx, &id)
            })
        })
        .await?;
    Ok(Json(out))
}
