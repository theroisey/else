//! Recurring tasks (spec §8). Admins and partners only; clients get 404 everywhere.

use axum::extract::{Path, State};
use axum::routing::post;
use axum::{Json, Router};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction, named_params, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Role, Writer};
use crate::db::DbError;
use crate::domain::clock;
use crate::domain::visibility::{Scope, recurring_where};
use crate::domain::work::{Freq, Rule, advance, first_on_or_after};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::routes::tasks::parse_date;
use crate::work::{check_assignee, check_client, clean_title, work_scope};

/// Most occurrences one rule may create in one job run.
const MAX_PER_RUN: usize = 366;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/recurring", post(create).get(list))
        .route("/api/recurring/{id}/active", post(set_active))
}

const SELECT: &str = "SELECT g.id, g.title, g.assignee_id, u.name, g.client_id, c.name, g.freq,
                             g.interval, g.weekday, g.monthday, g.next_date, g.active
                      FROM recurring_tasks g
                      JOIN users u ON u.id = g.assignee_id
                      LEFT JOIN clients c ON c.id = g.client_id";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?,
        "title": r.get::<_, String>(1)?,
        "assignee_id": r.get::<_, String>(2)?,
        "assignee_name": r.get::<_, String>(3)?,
        "client_id": r.get::<_, Option<String>>(4)?,
        "client_name": r.get::<_, Option<String>>(5)?,
        "freq": r.get::<_, String>(6)?,
        "interval": r.get::<_, i64>(7)?,
        "weekday": r.get::<_, Option<i64>>(8)?,
        "monthday": r.get::<_, Option<i64>>(9)?,
        "next_date": r.get::<_, String>(10)?,
        "active": r.get::<_, bool>(11)?,
    }))
}

fn load_one(c: &Connection, sc: &Scope, id: &str) -> Result<Value, ApiError> {
    c.query_row(
        &format!("{SELECT} WHERE g.id = :id AND {}", recurring_where(sc)),
        named_params! {":id": id, ":scope": sc.param()},
        row,
    )
    .optional()
    .map_err(DbError::from)?
    .ok_or(ApiError::NotFound)
}

async fn list(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, ApiError> {
    let sc = work_scope(&actor)?;
    let out = state
        .db
        .read(move |c| {
            let mut st = c.prepare(&format!(
                "{SELECT} WHERE {} ORDER BY g.active DESC, g.next_date, g.rowid",
                recurring_where(&sc)
            ))?;
            let items = st
                .query_map(named_params! {":scope": sc.param()}, row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(json!({"items": items}))
        })
        .await?;
    Ok(Json(out))
}

/// Builds and validates a rule from request or stored values.
fn rule_of(
    freq: &str,
    interval: i64,
    weekday: Option<i64>,
    monthday: Option<i64>,
) -> Result<Rule, ApiError> {
    let invalid = ApiError::Invalid("rule_invalid");
    let small = |v: Option<i64>| -> Result<Option<u8>, ApiError> {
        v.map(|n| u8::try_from(n).map_err(|_| ApiError::Invalid("rule_invalid")))
            .transpose()
    };
    let rule = Rule {
        freq: Freq::parse(freq).ok_or(ApiError::Invalid("rule_invalid"))?,
        interval: u16::try_from(interval).map_err(|_| ApiError::Invalid("rule_invalid"))?,
        weekday: small(weekday)?,
        monthday: small(monthday)?,
    };
    rule.validate().map_err(|_| invalid)?;
    Ok(rule)
}

fn stored_rule(c: &Connection, id: &str) -> Result<Rule, ApiError> {
    let (f, i, w, m): (String, i64, Option<i64>, Option<i64>) = c
        .query_row(
            "SELECT freq, interval, weekday, monthday FROM recurring_tasks WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(DbError::from)?;
    rule_of(&f, i, w, m)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    request_id: Uuid,
    title: String,
    assignee_id: String,
    client_id: Option<String>,
    freq: String,
    interval: i64,
    weekday: Option<i64>,
    monthday: Option<i64>,
    start_date: Option<String>,
}

async fn create(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    let sc = work_scope(w.actor())?;
    let actor = w.actor().clone();
    let title = clean_title(&body.title)?;
    let rule = rule_of(&body.freq, body.interval, body.weekday, body.monthday)?;
    let today = clock::today(&state.config);
    let start = match body.start_date.as_deref().filter(|d| !d.is_empty()) {
        Some(d) => parse_date(d)?,
        None => today,
    };
    if start < today {
        return Err(ApiError::Invalid("date_invalid"));
    }
    let next = first_on_or_after(&rule, start).to_string();
    let client_id = body.client_id.filter(|c| !c.is_empty());
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                check_assignee(tx, &actor, &body.assignee_id)?;
                check_client(tx, &sc, client_id.as_deref())?;
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO recurring_tasks(id, title, assignee_id, client_id, freq, interval,
                                                 weekday, monthday, next_date)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        id,
                        title,
                        body.assignee_id,
                        client_id,
                        rule.freq.as_str(),
                        rule.interval,
                        rule.weekday,
                        rule.monthday,
                        next
                    ],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "recurring.created", "recurring_task", &id)?;
                // A rule due today creates today's task now, not at the next hourly run.
                generate_rules(tx, today, Some(&id)).map_err(ApiError::from)?;
                load_one(tx, &sc, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActiveBody {
    request_id: Uuid,
    active: bool,
}

/// Pauses or resumes a rule (an admin or its assignee). Resuming restarts from today, so a
/// paused rule never back-fills.
async fn set_active(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<ActiveBody>,
) -> Result<Json<Value>, ApiError> {
    let sc = work_scope(w.actor())?;
    let actor = w.actor().clone();
    let today = clock::today(&state.config);
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let cur = load_one(tx, &sc, &id)?;
                if actor.role != Role::Admin && cur["assignee_id"] != actor.user_id.as_str() {
                    return Err(ApiError::Forbidden);
                }
                if cur["active"] == body.active {
                    return Ok(cur);
                }
                let next = if body.active {
                    // Keep the rule's rhythm: step from the stored date past the pause, so an
                    // every-2-weeks rule stays on its weeks. Occurrences in the pause are skipped.
                    let rule = stored_rule(tx, &id)?;
                    let stored = cur["next_date"].as_str().unwrap_or_default();
                    let mut d = stored
                        .parse::<NaiveDate>()
                        .unwrap_or_else(|_| first_on_or_after(&rule, today));
                    while d < today {
                        d = advance(&rule, d);
                    }
                    d.to_string()
                } else {
                    cur["next_date"].as_str().unwrap_or_default().to_owned()
                };
                tx.execute(
                    "UPDATE recurring_tasks SET active = ?2, next_date = ?3 WHERE id = ?1",
                    params![id, body.active, next],
                )
                .map_err(DbError::from)?;
                let action = if body.active {
                    "recurring.resumed"
                } else {
                    "recurring.paused"
                };
                audit::record(tx, &actor, action, "recurring_task", &id)?;
                load_one(tx, &sc, &id)
            })
        })
        .await?;
    Ok(Json(out))
}

/// Creates every due occurrence of the active rules, at most `MAX_PER_RUN` per rule, and moves
/// each rule's `next_date` past today. The unique index on `(recurring_id, due_date)` makes a
/// repeated or racing run create nothing twice. Returns how many tasks it created.
pub fn generate(tx: &Transaction, today: NaiveDate) -> Result<usize, DbError> {
    generate_rules(tx, today, None)
}

/// `generate` for every due rule, or only for `only`. A rule whose client is archived creates
/// nothing and moves past today, so it does not back-fill if the client returns.
fn generate_rules(
    tx: &Transaction,
    today: NaiveDate,
    only: Option<&str>,
) -> Result<usize, DbError> {
    type Due = (
        String,
        String,
        String,
        Option<String>,
        String,
        i64,
        Option<i64>,
        Option<i64>,
        String,
        bool,
    );
    let due: Vec<Due> = {
        let mut st = tx.prepare(
            "SELECT g.id, g.title, g.assignee_id, g.client_id, g.freq, g.interval, g.weekday,
                    g.monthday, g.next_date, c.archived_at IS NOT NULL
             FROM recurring_tasks g INDEXED BY recurring_due
             LEFT JOIN clients c ON c.id = g.client_id
             WHERE g.active = 1 AND g.next_date <= ?1 AND (?2 IS NULL OR g.id = ?2)",
        )?;
        st.query_map(params![today.to_string(), only], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    let mut created = 0;
    for (id, title, assignee, client, f, i, w, m, next, archived) in due {
        let (Ok(rule), Ok(mut day)) = (rule_of(&f, i, w, m), next.parse::<NaiveDate>()) else {
            tracing::error!(recurring = %id, "invalid stored rule skipped");
            continue;
        };
        if archived {
            while day <= today {
                day = advance(&rule, day);
            }
        }
        let mut runs = 0;
        while day <= today && runs < MAX_PER_RUN {
            let task = Uuid::new_v4().to_string();
            let n = tx.execute(
                "INSERT OR IGNORE INTO tasks(id, title, client_id, assignee_id, due_date, group_name, recurring_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'Tekrarlayan', ?6)",
                params![task, title, client, assignee, day.to_string(), id],
            )?;
            if n == 1 {
                audit::record_system(tx, "task.generated", "task", &task)?;
                created += 1;
            }
            day = advance(&rule, day);
            runs += 1;
        }
        tx.execute(
            "UPDATE recurring_tasks SET next_date = ?2 WHERE id = ?1",
            params![id, day.to_string()],
        )?;
    }
    Ok(created)
}
