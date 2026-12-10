//! Services and their append-only price history (spec §6.2).

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{Datelike, Months, NaiveDate};
use rusqlite::{Connection, OptionalExtension, Transaction, named_params, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::domain::charges::{generate_service, period};
use crate::domain::clock::today;
use crate::domain::money::valid_amount;
use crate::domain::visibility::{Scope, require_admin, scope, services_where};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::routes::currencies::require_selectable;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/services", post(create).get(list))
        .route("/api/services/{id}", get(detail))
        .route("/api/services/{id}/terms", post(add_term))
        .route("/api/services/{id}/status", post(set_status))
        .route("/api/services/{id}/name", post(rename))
}

/// Longest service name accepted.
const NAME_MAX: usize = 100;

#[derive(Deserialize)]
struct NameBody {
    request_id: Uuid,
    name: String,
}

/// Renames a service. Charges already issued keep the description they were issued
/// with; charges generated from now on carry the new name.
async fn rename(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<NameBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let name = body.name.trim().to_owned();
    if name.is_empty() {
        return Err(ApiError::Invalid("name_required"));
    }
    if name.chars().count() > NAME_MAX {
        return Err(ApiError::Invalid("name_too_long"));
    }
    let actor = w.actor().clone();
    let today = today(&state.config);
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let n = tx
                    .execute(
                        "UPDATE services SET name = ?2 WHERE id = ?1",
                        params![id, name],
                    )
                    .map_err(DbError::from)?;
                if n == 0 {
                    return Err(ApiError::NotFound);
                }
                audit::record(tx, &actor, "service.renamed", "service", &id)?;
                load_one(tx, &Scope::All, today, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn term_json(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "effective_from": r.get::<_, String>(0)?,
        "amount": r.get::<_, i64>(1)?,
        "currency": r.get::<_, String>(2)?,
        "partner_id": r.get::<_, Option<String>>(3)?,
        "partner_name": r.get::<_, Option<String>>(4)?,
        "partner_share": r.get::<_, i64>(5)?,
    }))
}

/// Visible services, optionally filtered by client or by id. Clients never get partner
/// fields or the price history.
fn load(
    c: &Connection,
    scope: &Scope,
    today: NaiveDate,
    client_id: Option<&str>,
    id: Option<&str>,
) -> Result<Vec<Value>, DbError> {
    let sql = format!(
        "SELECT s.id, s.client_id, c.name, s.name, s.frequency, s.start_date, s.end_date, s.status,
                s.generated_through
         FROM services s JOIN clients c ON c.id = s.client_id
         WHERE {} AND (:client IS NULL OR s.client_id = :client) AND (:id IS NULL OR s.id = :id)
         ORDER BY c.name COLLATE NOCASE, s.name COLLATE NOCASE, s.id",
        services_where(scope)
    );
    let mut st = c.prepare(&sql)?;
    let rows = st
        .query_map(
            named_params! {":scope": scope.param(), ":client": client_id, ":id": id},
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, Option<String>>(8)?,
                ))
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut terms_st = c.prepare(
        "SELECT t.effective_from, t.amount, t.currency, t.partner_id, u.name, t.partner_share
         FROM service_terms t LEFT JOIN users u ON u.id = t.partner_id
         WHERE t.service_id = ?1 ORDER BY t.effective_from",
    )?;
    let mut out = Vec::with_capacity(rows.len());
    for (sid, cid, cname, name, freq, start, end, status, through) in rows {
        let terms = terms_st
            .query_map([&sid], term_json)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let today_s = today.to_string();
        let current = terms
            .iter()
            .rev()
            .find(|t| {
                t["effective_from"]
                    .as_str()
                    .is_some_and(|f| f <= today_s.as_str())
            })
            .or(terms.first())
            .cloned()
            .unwrap_or(Value::Null);
        let next = next_charge_date(&freq, &status, &start, end.as_deref(), through.as_deref());
        let mut v = json!({
            "id": sid, "client_id": cid, "client_name": cname, "name": name,
            "frequency": freq, "start_date": start, "end_date": end, "status": status,
            "current": current, "next_charge_date": next,
        });
        if scope.is_client() {
            for k in ["partner_id", "partner_name", "partner_share"] {
                v["current"].as_object_mut().map(|o| o.remove(k));
            }
        } else {
            let mut terms = terms;
            if let Scope::Partner(me) = scope {
                // A partner sees only their own terms; another partner's name and share stay hidden.
                let mine = |t: &Value| t["partner_id"].as_str() == Some(me.as_str());
                if !mine(&v["current"]) {
                    for k in ["partner_id", "partner_name", "partner_share"] {
                        v["current"][k] = Value::Null;
                    }
                }
                terms.retain(mine);
            }
            if id.is_some() {
                v["terms"] = Value::Array(terms);
            }
        }
        out.push(v);
    }
    Ok(out)
}

fn next_charge_date(
    freq: &str,
    status: &str,
    start: &str,
    end: Option<&str>,
    through: Option<&str>,
) -> Option<String> {
    if status != "active" {
        return None;
    }
    if freq == "once" {
        return through.is_none().then(|| start.to_owned());
    }
    let next = match through {
        Some(p) => parse_date(&format!("{p}-01"))?.checked_add_months(Months::new(1))?,
        None => parse_date(start)?,
    };
    match end.and_then(parse_date) {
        Some(e) if next > e => None,
        _ => Some(next.to_string()),
    }
}

fn load_one(c: &Connection, scope: &Scope, today: NaiveDate, id: &str) -> Result<Value, ApiError> {
    load(c, scope, today, None, Some(id))?
        .pop()
        .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
struct ListQuery {
    client_id: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope(&actor);
    let today = today(&state.config);
    let rows = state
        .db
        .read(move |c| load(c, &scope, today, q.client_id.as_deref(), None))
        .await?;
    Ok(Json(Value::Array(rows)))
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

/// Checks a partner and share pair; returns the partner id to store.
fn check_partner(
    tx: &Transaction,
    partner_id: Option<String>,
    share: i64,
    amount: i64,
    keep: Option<&str>,
) -> Result<Option<String>, ApiError> {
    if !valid_amount(amount) {
        return Err(ApiError::Invalid("amount_invalid"));
    }
    if share < 0 {
        return Err(ApiError::Invalid("amount_invalid"));
    }
    let partner_id = partner_id.filter(|p| !p.is_empty());
    match &partner_id {
        None if share > 0 => return Err(ApiError::Invalid("partner_required_for_share")),
        None => {}
        // A partner already on the service stays allowed even if disabled since.
        Some(p) if keep == Some(p.as_str()) => {}
        Some(p) => {
            let ok: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM users WHERE id = ?1 AND role = 'partner'
                     AND status IN ('invited', 'active')",
                    [p],
                    |r| r.get(0),
                )
                .map_err(DbError::from)?;
            if ok == 0 {
                return Err(ApiError::Invalid("partner_invalid"));
            }
        }
    }
    if share > amount {
        return Err(ApiError::Invalid("share_exceeds_amount"));
    }
    Ok(partner_id)
}

fn insert_term(
    tx: &Transaction,
    service_id: &str,
    from: &str,
    amount: i64,
    currency: &str,
    partner_id: Option<&str>,
    share: i64,
) -> Result<(), ApiError> {
    tx.execute(
        "INSERT INTO service_terms(id, service_id, effective_from, amount, currency, partner_id, partner_share)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![Uuid::new_v4().to_string(), service_id, from, amount, currency, partner_id, share],
    )
    .map_err(DbError::from)?;
    Ok(())
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Frequency {
    Once,
    Monthly,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    request_id: Uuid,
    client_id: String,
    name: String,
    frequency: Frequency,
    start_date: NaiveDate,
    amount: i64,
    currency: String,
    partner_id: Option<String>,
    partner_share: Option<i64>,
}

async fn create(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let name = body.name.trim().to_owned();
    if name.is_empty() {
        return Err(ApiError::Invalid("name_required"));
    }
    require_selectable(&body.currency)?;
    if !valid_amount(body.amount) {
        return Err(ApiError::Invalid("amount_invalid"));
    }
    if body.frequency == Frequency::Monthly && body.start_date.day() != 1 {
        return Err(ApiError::Invalid("start_must_be_month_start"));
    }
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
                let share = body.partner_share.unwrap_or(0);
                let partner = check_partner(tx, body.partner_id, share, body.amount, None)?;
                let id = Uuid::new_v4().to_string();
                let freq = match body.frequency {
                    Frequency::Once => "once",
                    Frequency::Monthly => "monthly",
                };
                let start = body.start_date.to_string();
                tx.execute(
                    "INSERT INTO services(id, client_id, name, frequency, start_date) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, body.client_id, name, freq, start],
                )
                .map_err(DbError::from)?;
                insert_term(tx, &id, &start, body.amount, &body.currency, partner.as_deref(), share)?;
                audit::record(tx, &actor, "service.created", "service", &id)?;
                generate_service(tx, &id, today)?;
                load_one(tx, &Scope::All, today, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TermBody {
    request_id: Uuid,
    effective_from: NaiveDate,
    amount: i64,
    /// Absent keeps the current partner; an empty string removes the partner.
    partner_id: Option<String>,
    /// Absent keeps the current share.
    partner_share: Option<i64>,
}

async fn add_term(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<TermBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let today = today(&state.config);
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let svc: Option<(String, String, String)> = tx
                    .query_row(
                        "SELECT frequency, start_date, status FROM services WHERE id = ?1",
                        [&id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;
                let Some((freq, start, status)) = svc else {
                    return Err(ApiError::NotFound);
                };
                if status == "ended" {
                    return Err(ApiError::Conflict("service_ended"));
                }
                let from = body.effective_from.to_string();
                if freq == "monthly" && body.effective_from.day() != 1 {
                    return Err(ApiError::Invalid("effective_from_must_be_month_start"));
                }
                if from < start {
                    return Err(ApiError::Invalid("effective_from_before_start"));
                }
                let (currency, cur_partner, cur_share): (String, Option<String>, i64) = tx
                    .query_row(
                        "SELECT currency, partner_id, partner_share FROM service_terms
                         WHERE service_id = ?1 ORDER BY effective_from DESC LIMIT 1",
                        [&id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .map_err(DbError::from)?;
                let exists: i64 = tx
                    .query_row(
                        "SELECT COUNT(*) FROM service_terms WHERE service_id = ?1 AND effective_from = ?2",
                        params![id, from],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                if exists > 0 {
                    return Err(ApiError::Invalid("effective_from_exists"));
                }
                let partner_id = body.partner_id.or(cur_partner.clone());
                let share = match (&partner_id, body.partner_share) {
                    (Some(p), None) if !p.is_empty() => cur_share,
                    (_, s) => s.unwrap_or(0),
                };
                let partner = check_partner(tx, partner_id, share, body.amount, cur_partner.as_deref())?;
                insert_term(tx, &id, &from, body.amount, &currency, partner.as_deref(), share)?;
                audit::record(tx, &actor, "service.price_changed", "service", &id)?;
                load_one(tx, &Scope::All, today, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum StatusIn {
    Active,
    Paused,
    Ended,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusBody {
    request_id: Uuid,
    status: StatusIn,
}

async fn set_status(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<StatusBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let today = today(&state.config);
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let status: Option<String> = tx
                    .query_row("SELECT status FROM services WHERE id = ?1", [&id], |r| {
                        r.get(0)
                    })
                    .optional()
                    .map_err(DbError::from)?;
                let Some(status) = status else {
                    return Err(ApiError::NotFound);
                };
                if status == "ended" {
                    return Err(ApiError::Conflict("service_ended"));
                }
                let today_s = today.to_string();
                match (body.status, status.as_str()) {
                    (StatusIn::Paused, "active") => {
                        generate_service(tx, &id, today)?;
                        tx.execute("UPDATE services SET status = 'paused' WHERE id = ?1", [&id])
                            .map_err(DbError::from)?;
                        audit::record(tx, &actor, "service.paused", "service", &id)?;
                    }
                    (StatusIn::Active, "paused") => {
                        // Paused months are never backfilled: the next charge is the next 1st.
                        // A one-time service keeps its single charge pending until its start date.
                        tx.execute(
                            "UPDATE services SET status = 'active',
                                 generated_through = CASE frequency
                                     WHEN 'monthly' THEN MAX(COALESCE(generated_through, ''), ?2)
                                     ELSE generated_through END
                             WHERE id = ?1",
                            params![id, period(today)],
                        )
                        .map_err(DbError::from)?;
                        audit::record(tx, &actor, "service.resumed", "service", &id)?;
                    }
                    (StatusIn::Ended, _) => {
                        if status == "active" {
                            generate_service(tx, &id, today)?;
                        }
                        tx.execute(
                            "UPDATE services SET status = 'ended', end_date = MAX(start_date, ?2)
                             WHERE id = ?1",
                            params![id, today_s],
                        )
                        .map_err(DbError::from)?;
                        audit::record(tx, &actor, "service.ended", "service", &id)?;
                    }
                    _ => {}
                }
                load_one(tx, &Scope::All, today, &id)
            })
        })
        .await?;
    Ok(Json(out))
}
