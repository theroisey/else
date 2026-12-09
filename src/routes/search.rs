//! Global search (⌘K, spec §9) over clients, requests and tasks. Only rows the caller sees are
//! read (the `*_where` helpers); matching runs in Rust so Turkish letters fold correctly.

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::named_params;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::AppState;
use crate::auth::Actor;
use crate::db::DbError;
use crate::domain::visibility::{clients_where, requests_where, scope, tasks_where};
use crate::error::ApiError;

const MAX_RESULTS: usize = 8;
const MAX_QUERY: usize = 100;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/search", get(search))
}

/// Case- and dot-insensitive form: Turkish `İ`/`I` lower to `i`/`ı`, then `ı` folds to `i`,
/// so "KOZMETİK", "kozmetik" and "Işık"/"isik" meet.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'İ' | 'I' | 'ı' => vec!['i'],
            _ => c.to_lowercase().collect(),
        })
        .map(|c| match c {
            'ş' => 's',
            'ğ' => 'g',
            'ç' => 'c',
            'ö' => 'o',
            'ü' => 'u',
            other => other,
        })
        .collect()
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
}

async fn search(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Value>, ApiError> {
    let raw = q.q.unwrap_or_default();
    let raw = raw.trim();
    if raw.is_empty() || raw.chars().count() > MAX_QUERY {
        return Ok(Json(json!([])));
    }
    let needle = fold(raw);
    // "1004" or "#1004" also matches that request number exactly.
    let number: Option<i64> = raw.strip_prefix('#').unwrap_or(raw).parse().ok();
    let sc = scope(&actor);
    let out = state
        .db
        .read(move |c| {
            let p = named_params! {":scope": sc.param()};
            let mut out: Vec<Value> = Vec::new();
            if !sc.is_client() {
                let mut st = c.prepare(&format!(
                    "SELECT c.id, c.name FROM clients c WHERE {} ORDER BY c.name COLLATE NOCASE, c.id",
                    clients_where(&sc)
                ))?;
                let rows = st.query_map(p, |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                for row in rows {
                    let (id, name) = row?;
                    if fold(&name).contains(&needle) {
                        out.push(json!({"kind": "client", "id": id, "title": name, "sub": "Müşteri"}));
                    }
                }
            }
            let mut st = c.prepare(&format!(
                "SELECT r.id, r.number, r.title, cl.name, r.status
                 FROM requests r JOIN clients cl ON cl.id = r.client_id
                 WHERE {} ORDER BY r.number",
                requests_where(&sc)
            ))?;
            let rows = st.query_map(p, |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?;
            for row in rows {
                let (id, n, title, client, status) = row?;
                let hay = fold(&format!("#{n} {title} {client}"));
                if number == Some(n) || hay.contains(&needle) {
                    out.push(json!({"kind": "request", "id": id, "title": title,
                                    "sub": format!("#{n} · {client} · {status}")}));
                }
            }
            if !sc.is_client() {
                let mut st = c.prepare(&format!(
                    "SELECT t.id, t.title, u.name FROM tasks t JOIN users u ON u.id = t.assignee_id
                     WHERE {} ORDER BY t.title COLLATE NOCASE, t.id",
                    tasks_where(&sc)
                ))?;
                let rows = st.query_map(p, |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
                })?;
                for row in rows {
                    let (id, title, who) = row?;
                    if fold(&format!("{title} {who}")).contains(&needle) {
                        out.push(json!({"kind": "task", "id": id, "title": title, "sub": who}));
                    }
                }
            }
            out.truncate(MAX_RESULTS);
            Ok::<_, DbError>(Value::Array(out))
        })
        .await?;
    Ok(Json(out))
}
