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
/// so "KOZMETİK", "kozmetik" and "Işık"/"isik" meet. Circumflex vowels and combining marks
/// fold too, so "kagit" finds "Kâğıt" and pasted decomposed text still matches.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'İ' | 'I' | 'ı' => vec!['i'],
            _ => c.to_lowercase().collect(),
        })
        // A decomposed letter (s + U+0327) loses its mark and meets the folded precomposed one.
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'â' => 'a',
            'î' => 'i',
            'û' => 'u',
            'ş' => 's',
            'ğ' => 'g',
            'ç' => 'c',
            'ö' => 'o',
            'ü' => 'u',
            other => other,
        })
        .collect()
}

/// Up to `room` hits, shared round-robin so every kind with hits gets a place; the result keeps
/// the kinds in order (clients, then requests, then tasks).
fn share(room: usize, groups: [&mut Vec<Value>; 3]) -> Vec<Value> {
    let mut take = [0usize; 3];
    let mut left = room;
    while left > 0 {
        let before = left;
        for (i, g) in groups.iter().enumerate() {
            if left > 0 && take[i] < g.len() {
                take[i] += 1;
                left -= 1;
            }
        }
        if left == before {
            break;
        }
    }
    groups
        .into_iter()
        .zip(take)
        .flat_map(|(g, n)| g.drain(..n).collect::<Vec<_>>())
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
            let (mut exact, mut clients, mut requests, mut tasks) = (vec![], vec![], vec![], vec![]);
            if !sc.is_client() {
                let mut st = c.prepare(&format!(
                    "SELECT c.id, c.name FROM clients c WHERE {} ORDER BY c.name COLLATE NOCASE, c.id",
                    clients_where(&sc)
                ))?;
                let rows = st.query_map(p, |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                for row in rows {
                    let (id, name) = row?;
                    if fold(&name).contains(&needle) {
                        clients.push(json!({"kind": "client", "id": id, "title": name, "sub": "Müşteri"}));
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
                let hit = json!({"kind": "request", "id": id, "title": title,
                                 "sub": format!("#{n} · {client} · {status}")});
                if number == Some(n) {
                    exact.push(hit);
                } else if hay.contains(&needle) {
                    requests.push(hit);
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
                        tasks.push(json!({"kind": "task", "id": id, "title": title, "sub": who}));
                    }
                }
            }
            exact.truncate(MAX_RESULTS);
            let room = MAX_RESULTS - exact.len();
            exact.extend(share(room, [&mut clients, &mut requests, &mut tasks]));
            Ok::<_, DbError>(Value::Array(exact))
        })
        .await?;
    Ok(Json(out))
}
