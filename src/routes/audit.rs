//! The audit view (spec §9). Admin only. Rows are rendered from action, entity and id joined to
//! the live records: the audit table itself never holds free text.

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::named_params;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::AppState;
use crate::auth::Actor;
use crate::db::DbError;
use crate::domain::visibility::require_admin;
use crate::error::ApiError;

const PAGE: usize = 100;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/audit", get(list))
}

/// Charge label: the service name or the charge description, and the period or due date.
const CHARGE_LABEL: &str =
    "COALESCE(s.name, ch.description) || ' · ' || COALESCE(ch.period, ch.due_date)";

fn subject_sql() -> String {
    format!(
        "CASE a.entity
           WHEN 'request' THEN (SELECT '#' || number FROM requests WHERE id = a.entity_id)
           WHEN 'client' THEN (SELECT name FROM clients WHERE id = a.entity_id)
           WHEN 'service' THEN (SELECT name FROM services WHERE id = a.entity_id)
           WHEN 'charge' THEN (SELECT {CHARGE_LABEL} FROM charges ch
                               LEFT JOIN services s ON s.id = ch.service_id WHERE ch.id = a.entity_id)
           WHEN 'payment' THEN (SELECT {CHARGE_LABEL} FROM payments p JOIN charges ch ON ch.id = p.charge_id
                                LEFT JOIN services s ON s.id = ch.service_id WHERE p.id = a.entity_id)
           WHEN 'refund' THEN (SELECT {CHARGE_LABEL} FROM refunds r JOIN payments p ON p.id = r.payment_id
                               JOIN charges ch ON ch.id = p.charge_id
                               LEFT JOIN services s ON s.id = ch.service_id WHERE r.id = a.entity_id)
           WHEN 'task' THEN (SELECT title FROM tasks WHERE id = a.entity_id)
           WHEN 'recurring_task' THEN (SELECT title FROM recurring_tasks WHERE id = a.entity_id)
           WHEN 'reminder' THEN (SELECT text FROM reminders WHERE id = a.entity_id)
           WHEN 'expense' THEN (SELECT title FROM expenses WHERE id = a.entity_id)
           WHEN 'file' THEN (SELECT name FROM files WHERE id = a.entity_id)
           WHEN 'user' THEN (SELECT name FROM users WHERE id = a.entity_id)
           WHEN 'partner_move' THEN (SELECT u.name FROM partner_moves m JOIN users u ON u.id = m.partner_id
                                     WHERE m.id = a.entity_id)
         END"
    )
}

const CLIENT_SQL: &str = "CASE a.entity
       WHEN 'request' THEN (SELECT client_id FROM requests WHERE id = a.entity_id)
       WHEN 'client' THEN (SELECT id FROM clients WHERE id = a.entity_id)
       WHEN 'service' THEN (SELECT client_id FROM services WHERE id = a.entity_id)
       WHEN 'charge' THEN (SELECT client_id FROM charges WHERE id = a.entity_id)
       WHEN 'payment' THEN (SELECT ch.client_id FROM payments p JOIN charges ch ON ch.id = p.charge_id
                            WHERE p.id = a.entity_id)
       WHEN 'refund' THEN (SELECT ch.client_id FROM refunds r JOIN payments p ON p.id = r.payment_id
                           JOIN charges ch ON ch.id = p.charge_id WHERE r.id = a.entity_id)
       WHEN 'task' THEN (SELECT client_id FROM tasks WHERE id = a.entity_id)
       WHEN 'recurring_task' THEN (SELECT client_id FROM recurring_tasks WHERE id = a.entity_id)
       WHEN 'reminder' THEN (SELECT client_id FROM reminders WHERE id = a.entity_id)
       WHEN 'expense' THEN (SELECT client_id FROM expenses WHERE id = a.entity_id)
       WHEN 'file' THEN (SELECT client_id FROM files WHERE id = a.entity_id)
       WHEN 'user' THEN (SELECT client_id FROM users WHERE id = a.entity_id)
     END";

/// Ids of every record that belongs to `:client`, so the client filter is a set lookup
/// instead of a client lookup on each audit row.
const CLIENT_IDS: &str = "SELECT :client
       UNION ALL SELECT id FROM requests WHERE client_id = :client
       UNION ALL SELECT id FROM services WHERE client_id = :client
       UNION ALL SELECT id FROM charges WHERE client_id = :client
       UNION ALL SELECT p.id FROM payments p JOIN charges ch ON ch.id = p.charge_id WHERE ch.client_id = :client
       UNION ALL SELECT r.id FROM refunds r JOIN payments p ON p.id = r.payment_id
                 JOIN charges ch ON ch.id = p.charge_id WHERE ch.client_id = :client
       UNION ALL SELECT id FROM tasks WHERE client_id = :client
       UNION ALL SELECT id FROM recurring_tasks WHERE client_id = :client
       UNION ALL SELECT id FROM reminders WHERE client_id = :client
       UNION ALL SELECT id FROM expenses WHERE client_id = :client
       UNION ALL SELECT id FROM files WHERE client_id = :client
       UNION ALL SELECT id FROM users WHERE client_id = :client";

#[derive(Deserialize)]
struct ListQuery {
    client_id: Option<String>,
    before: Option<i64>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&actor).map_err(|_| ApiError::NotFound)?;
    let client = q.client_id.unwrap_or_default();
    let before = q.before.unwrap_or(0);
    let out = state
        .db
        .read(move |c| {
            let prefilter = if client.is_empty() {
                String::new()
            } else {
                format!("AND a.entity_id IN ({CLIENT_IDS})")
            };
            let sql = format!(
                "SELECT x.id, x.at, x.actor_id, au.name, vu.name, x.action, x.entity, x.entity_id,
                        x.subject, x.cid, cl.name
                 FROM (SELECT a.id, a.at, a.actor_id, a.view_as, a.action, a.entity, a.entity_id,
                              {} AS subject, {CLIENT_SQL} AS cid
                       FROM audit a WHERE (:before = 0 OR a.id < :before) {}) x
                 LEFT JOIN users au ON au.id = x.actor_id
                 LEFT JOIN users vu ON vu.id = x.view_as
                 LEFT JOIN clients cl ON cl.id = x.cid
                 WHERE (:client = '' OR x.cid = :client)
                 ORDER BY x.id DESC LIMIT {}",
                subject_sql(),
                prefilter,
                PAGE + 1
            );
            let mut st = c.prepare(&sql)?;
            let mut items = st
                .query_map(named_params! {":before": before, ":client": client}, |r| {
                    Ok(json!({
                        "id": r.get::<_, i64>(0)?,
                        "at": r.get::<_, String>(1)?,
                        "actor_id": r.get::<_, Option<String>>(2)?,
                        "actor_name": r.get::<_, Option<String>>(3)?,
                        "view_as_name": r.get::<_, Option<String>>(4)?,
                        "action": r.get::<_, String>(5)?,
                        "entity": r.get::<_, String>(6)?,
                        "entity_id": r.get::<_, Option<String>>(7)?,
                        "subject": r.get::<_, Option<String>>(8)?,
                        "client_id": r.get::<_, Option<String>>(9)?,
                        "client_name": r.get::<_, Option<String>>(10)?,
                    }))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let next = if items.len() > PAGE {
                items.truncate(PAGE);
                items.last().map(|v| v["id"].clone())
            } else {
                None
            };
            Ok::<_, DbError>(json!({"items": items, "next": next}))
        })
        .await?;
    Ok(Json(out))
}
