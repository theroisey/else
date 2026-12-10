//! Technical requests, their thread and evidence files (spec §12.2).
//!
//! Each request becomes a `dev` request numbered from 1000 in `created_at` order. Its
//! thread starts with the description as a message; events, deliveries and review
//! reasons follow in time order, with strictly increasing millisecond timestamps so the
//! order survives equal legacy times. Evidence bytes are stored by content and their
//! sha256 must equal the legacy value.

use chrono::{DateTime, Duration, Utc};
use rusqlite::params;
use serde_json::{Value, json};

use super::{Ctx, ImportError, instant};
use crate::files;

fn status(legacy: &str) -> &'static str {
    match legacy {
        "new" => "new",
        "accepted" => "review",
        "in_progress" | "revision_requested" => "working",
        "delivered" => "approval",
        "approved" => "done",
        _ => "cancelled", // rejected, cancelled
    }
}

fn kind(category: &str) -> &'static str {
    match category {
        "bug" => "bug",
        "design" | "content" | "performance" => "change",
        "feature" | "integration" => "new",
        _ => "question", // support, other
    }
}

fn priority(legacy: &str) -> &'static str {
    if legacy == "normal" {
        "normal"
    } else {
        "urgent"
    }
}

fn parse(at: &str) -> Result<DateTime<Utc>, ImportError> {
    DateTime::parse_from_rfc3339(at)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|_| ImportError::Invariant(format!("bad instant {at}")))
}

/// Lines joined with newlines, empty ones dropped.
fn lines(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

enum Body {
    Message(String),
    System(Value),
    Delivery {
        id: String,
        text: String,
        result: Option<&'static str>,
    },
}

struct Item {
    at: DateTime<Utc>,
    author: Option<String>,
    body: Body,
}

struct Request {
    id: String,
    client: String,
    by: String,
    title: String,
    description: String,
    category: String,
    priority: String,
    url: String,
    status: String,
    assignee: Option<String>,
    created: String,
    updated: String,
}

fn name_of(ctx: &Ctx, user: &str) -> Result<String, ImportError> {
    Ok(ctx
        .tx
        .query_row("SELECT name FROM users WHERE id = ?1", [user], |r| r.get(0))?)
}

/// The thread of one request, before timestamps are made strictly increasing.
fn thread(ctx: &Ctx, r: &Request) -> Result<Vec<Item>, ImportError> {
    let mut items = vec![Item {
        at: parse(&r.created)?,
        author: Some(r.by.clone()),
        body: Body::Message(lines(&[&r.description, &r.url])),
    }];
    let events = ctx
        .src
        .prepare(
            "SELECT e.actor_id, e.action, e.status, e.text, e.created_at, d.id, d.summary, d.test_notes,
                    d.implementation_url, v.decision
             FROM request_events e
             LEFT JOIN request_deliveries d ON d.id = e.delivery_id
             LEFT JOIN delivery_reviews v ON v.delivery_id = d.id
             WHERE e.request_id = ?1 ORDER BY e.sequence",
        )?
        .query_map([&r.id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (actor, action, st, text, at, delivery, summary, notes, url, decision) in events {
        let at = parse(&at)?;
        let author = Some(actor.clone());
        let system = |v: Value| Body::System(v);
        let body = match action.as_str() {
            "created" => None,
            "commented" => Some(Body::Message(text.trim().to_owned())),
            "delivered" if delivery.is_some() => Some(Body::Delivery {
                id: delivery.clone().unwrap_or_default(),
                text: lines(&[
                    summary.as_deref().unwrap_or(""),
                    notes.as_deref().unwrap_or(""),
                    url.as_deref().unwrap_or(""),
                ]),
                result: match decision.as_deref() {
                    Some("approved") => Some("approved"),
                    Some("revision_requested") => Some("revision"),
                    _ => None,
                },
            }),
            "accepted" => Some(system(json!({"e": "status", "s": "review"}))),
            "rejected" => Some(system(json!({"e": "status", "s": "cancelled"}))),
            "assigned" => {
                let who = r.assignee.clone().unwrap_or(actor.clone());
                Some(system(json!({"e": "assigned", "u": name_of(ctx, &who)?})))
            }
            "approved" => Some(system(json!({"e": "approved", "u": name_of(ctx, &actor)?}))),
            "revision_requested" => Some(system(json!({"e": "revision"}))),
            "cancelled" => Some(system(
                json!({"e": "cancelled", "u": name_of(ctx, &actor)?}),
            )),
            _ => Some(system(json!({"e": "status", "s": status(&st)}))), // started, reopened, delivered without delivery
        };
        let commented = matches!(body, Some(Body::Message(_)));
        if let Some(body) = body {
            let actor_line = if matches!(body, Body::System(_)) {
                None
            } else {
                author.clone()
            };
            items.push(Item {
                at,
                author: actor_line,
                body,
            });
        }
        if !commented && action != "created" && !text.trim().is_empty() {
            items.push(Item {
                at,
                author,
                body: Body::Message(text.trim().to_owned()),
            });
        }
    }
    let reasons = ctx
        .src
        .prepare(
            "SELECT v.reviewed_by, v.reason, v.created_at FROM delivery_reviews v
             JOIN request_deliveries d ON d.id = v.delivery_id
             WHERE d.request_id = ?1 AND trim(v.reason) <> '' ORDER BY v.created_at, v.id",
        )?
        .query_map([&r.id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (by, reason, at) in reasons {
        items.push(Item {
            at: parse(&at)?,
            author: Some(by),
            body: Body::Message(reason.trim().to_owned()),
        });
    }
    // Stable: at equal times, events stay before the review reasons pushed after them.
    items.sort_by_key(|i| i.at);
    Ok(items)
}

pub(crate) fn import_requests(ctx: &mut Ctx) -> Result<(), ImportError> {
    let requests = ctx
        .src
        .prepare(
            "SELECT id, client_id, created_by, title, description, category, priority, reference_url, status, assignee_id,
                    created_at, updated_at
             FROM technical_requests ORDER BY created_at, id",
        )?
        .query_map([], |r| {
            Ok(Request {
                id: r.get(0)?,
                client: r.get(1)?,
                by: r.get(2)?,
                title: r.get(3)?,
                description: r.get(4)?,
                category: r.get(5)?,
                priority: r.get(6)?,
                url: r.get(7)?,
                status: r.get(8)?,
                assignee: r.get(9)?,
                created: r.get(10)?,
                updated: r.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut n_items = 0;
    for (i, r) in requests.iter().enumerate() {
        ctx.tx.execute(
            "INSERT INTO requests(id, number, client_id, opened_by, target, partner_id, assignee_id, title, type, priority,
                                  status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'dev', NULL, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                r.id,
                1000 + i as i64,
                r.client,
                r.by,
                r.assignee,
                r.title.trim(),
                kind(&r.category),
                priority(&r.priority),
                status(&r.status),
                instant(&r.created),
                instant(&r.updated)
            ],
        )?;
        let mut last: Option<DateTime<Utc>> = None;
        for (n, item) in thread(ctx, r)?.into_iter().enumerate() {
            let at = match last {
                Some(l) if item.at <= l => l + Duration::milliseconds(1),
                _ => item.at,
            };
            last = Some(at);
            let id = format!("{}-i{:03}", r.id, n + 1);
            let (kind, body, result, delivery) = match item.body {
                Body::Message(text) => ("message", text, None, None),
                Body::System(v) => ("system", v.to_string(), None, None),
                Body::Delivery { id, text, result } => ("delivery", text, result, Some(id)),
            };
            ctx.tx.execute(
                "INSERT INTO request_items(id, request_id, kind, author_id, body, delivery_result, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, r.id, kind, item.author, body, result, at.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()],
            )?;
            if n == 0 {
                evidence(
                    ctx,
                    "request_id = ?1 AND delivery_id IS NULL",
                    Some(&r.id),
                    Some(&id),
                )?;
            }
            if let Some(d) = delivery {
                evidence(ctx, "delivery_id = ?1", Some(&d), Some(&id))?;
            }
            n_items += 1;
        }
    }
    evidence(ctx, "request_id IS NULL", None, None)?;
    ctx.counts.push(("requests", requests.len()));
    ctx.counts.push(("request items", n_items));
    let files: i64 = ctx
        .tx
        .query_row("SELECT count(*) FROM files", [], |r| r.get(0))?;
    ctx.counts.push(("files", files as usize));
    Ok(())
}

/// Stores the evidence matching `filter` (`?1` bound to `key`, if any) and links it to `item`.
fn evidence(
    ctx: &mut Ctx,
    filter: &str,
    key: Option<&str>,
    item: Option<&str>,
) -> Result<(), ImportError> {
    let rows = ctx
        .src
        .prepare(&format!(
            "SELECT id, client_id, uploaded_by, filename, mime, size, sha256, content, created_at
             FROM request_evidence WHERE {filter} ORDER BY created_at, id"
        ))?
        .query_map(rusqlite::params_from_iter(key), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Vec<u8>>(7)?,
                r.get::<_, String>(8)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, client, by, name, mime, size, legacy_sha, bytes, created) in rows {
        if crate::db::migrate::sha256_hex(&bytes) != legacy_sha {
            return Err(ImportError::Invariant(format!(
                "evidence {id}: sha256 does not match its content"
            )));
        }
        let path = files::path_of(ctx.data_dir, &legacy_sha);
        if !path.exists() {
            files::store(ctx.data_dir, &bytes)?;
            ctx.written.push(path);
        }
        ctx.tx.execute(
            "INSERT INTO files(id, sha256, name, mime, size, client_id, request_item_id, uploaded_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, legacy_sha, name, mime, size, client, item, by, instant(&created)],
        )?;
    }
    Ok(())
}
