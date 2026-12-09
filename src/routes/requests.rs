//! Requests (spec §7): open, list, detail, thread actions and auto-approval.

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
use crate::auth::{Actor, Identity, Role, Writer};
use crate::db::DbError;
use crate::domain::clock::today;
use crate::domain::requests::{
    Event, Priority, ReqType, Status, Target, can_handle, is_closed, requester_side,
    status_change_allowed,
};
use crate::domain::visibility::{Scope, clients_where, requests_where, scope};
use crate::error::{ApiError, ApiJson};
use crate::idempotency;
use crate::notify::{load_facts, notify};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/requests", post(create).get(list))
        .route("/api/requests/{id}", get(detail))
        .route("/api/requests/{id}/{action}", post(act))
        .route("/api/request-targets", get(targets))
}

const TS_MS: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// Partners a request for `client_id` may target: the current partner of each non-ended
/// service of the client, if invited or active.
fn target_partners(
    c: &Connection,
    client_id: &str,
    today: NaiveDate,
) -> Result<Vec<(String, String)>, DbError> {
    let mut st = c.prepare(
        "SELECT DISTINCT u.id, u.name FROM services s
         JOIN service_terms t ON t.id = COALESCE(
             (SELECT t2.id FROM service_terms t2 WHERE t2.service_id = s.id AND t2.effective_from <= ?2
              ORDER BY t2.effective_from DESC LIMIT 1),
             (SELECT t2.id FROM service_terms t2 WHERE t2.service_id = s.id
              ORDER BY t2.effective_from LIMIT 1))
         JOIN users u ON u.id = t.partner_id
         WHERE s.client_id = ?1 AND s.status != 'ended'
           AND u.role = 'partner' AND u.status IN ('invited', 'active')
         ORDER BY u.name COLLATE NOCASE, u.id",
    )?;
    let rows = st
        .query_map(params![client_id, today.to_string()], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// `Some(archived)` when the client is visible to the scope.
pub(crate) fn visible_client(
    c: &Connection,
    sc: &Scope,
    client_id: &str,
) -> Result<Option<bool>, DbError> {
    Ok(c.query_row(
        &format!(
            "SELECT c.archived_at IS NOT NULL FROM clients c WHERE c.id = :id AND {}",
            clients_where(sc)
        ),
        named_params! {":id": client_id, ":scope": sc.param()},
        |r| r.get(0),
    )
    .optional()?)
}

/// Attaches staged uploads of `actor` for `client_id` to a thread item.
pub fn attach_files(
    tx: &Transaction,
    actor: &Actor,
    client_id: &str,
    item_id: &str,
    file_ids: &[String],
) -> Result<(), ApiError> {
    let mut seen = std::collections::HashSet::new();
    for id in file_ids {
        if !seen.insert(id) {
            continue;
        }
        let n = tx
            .execute(
                "UPDATE files SET request_item_id = ?1, staged_by = NULL
                 WHERE id = ?2 AND staged_by = ?3 AND client_id = ?4 AND request_item_id IS NULL",
                params![item_id, id, actor.user_id, client_id],
            )
            .map_err(DbError::from)?;
        if n == 0 {
            return Err(ApiError::Invalid("file_invalid"));
        }
    }
    Ok(())
}

/// Adds a thread item and touches the request's `updated_at`.
pub fn add_item(
    tx: &Transaction,
    request_id: &str,
    kind: &str,
    author: Option<&str>,
    body: &str,
) -> Result<String, DbError> {
    let id = Uuid::new_v4().to_string();
    tx.execute(
        &format!(
            "INSERT INTO request_items(id, request_id, kind, author_id, body, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, {TS_MS})"
        ),
        params![id, request_id, kind, author, body],
    )?;
    tx.execute(
        "UPDATE requests SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [request_id],
    )?;
    Ok(id)
}

/// A system line: an event as JSON, rendered by the UI in the user's language.
pub fn system_line(tx: &Transaction, request_id: &str, event: Value) -> Result<String, DbError> {
    add_item(tx, request_id, "system", None, &event.to_string())
}

/// Days a delivery waits for an answer before auto-approval.
pub fn auto_approve_days(c: &Connection) -> Result<i64, DbError> {
    let v: Option<String> = c
        .query_row(
            "SELECT value FROM settings WHERE key = 'auto_approve_days'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    Ok(v.and_then(|v| v.parse().ok()).unwrap_or(7))
}

/// The detail JSON of a visible request, with the actor's abilities.
pub fn load_request(
    c: &Connection,
    sc: &Scope,
    who: &Identity,
    id: &str,
) -> Result<Value, ApiError> {
    let row = c
        .query_row(
            &format!(
                "SELECT r.id, r.number, r.client_id, cl.name, r.opened_by, ob.name, r.target,
                        r.partner_id, pu.name, r.assignee_id, au.name, r.title, r.type, r.priority,
                        r.status, r.created_at, r.updated_at
                 FROM requests r JOIN clients cl ON cl.id = r.client_id
                 LEFT JOIN users ob ON ob.id = r.opened_by
                 LEFT JOIN users pu ON pu.id = r.partner_id
                 LEFT JOIN users au ON au.id = r.assignee_id
                 WHERE r.id = :id AND {}",
                requests_where(sc)
            ),
            named_params! {":id": id, ":scope": sc.param()},
            |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?, "number": r.get::<_, i64>(1)?,
                    "client_id": r.get::<_, String>(2)?, "client_name": r.get::<_, String>(3)?,
                    "opened_by": r.get::<_, Option<String>>(4)?, "opened_by_name": r.get::<_, Option<String>>(5)?,
                    "target": r.get::<_, String>(6)?, "partner_id": r.get::<_, Option<String>>(7)?,
                    "partner_name": r.get::<_, Option<String>>(8)?, "assignee_id": r.get::<_, Option<String>>(9)?,
                    "assignee_name": r.get::<_, Option<String>>(10)?, "title": r.get::<_, String>(11)?,
                    "type": r.get::<_, String>(12)?, "priority": r.get::<_, String>(13)?,
                    "status": r.get::<_, String>(14)?, "created_at": r.get::<_, String>(15)?,
                    "updated_at": r.get::<_, String>(16)?,
                }))
            },
        )
        .optional()
        .map_err(DbError::from)?;
    let mut v = row.ok_or(ApiError::NotFound)?;
    let mut files_st = c
        .prepare("SELECT id, name, mime, size FROM files WHERE request_item_id = ?1 ORDER BY rowid")
        .map_err(DbError::from)?;
    let mut st = c
        .prepare(
            "SELECT i.id, i.kind, i.author_id, u.name, u.role, i.body, i.delivery_result, i.created_at
             FROM request_items i LEFT JOIN users u ON u.id = i.author_id
             WHERE i.request_id = ?1 ORDER BY i.created_at, i.rowid",
        )
        .map_err(DbError::from)?;
    let raw = st
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
            ))
        })
        .map_err(DbError::from)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(DbError::from)?;
    let mut items = Vec::with_capacity(raw.len());
    let mut last_delivery: Option<String> = None;
    for (iid, kind, author, name, role, body, result, at) in raw {
        let files = files_st
            .query_map([&iid], |r| {
                Ok(
                    json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
                          "mime": r.get::<_, String>(2)?, "size": r.get::<_, i64>(3)?}),
                )
            })
            .map_err(DbError::from)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)?;
        if kind == "delivery" {
            last_delivery = Some(at.clone());
        }
        let event = if kind == "system" {
            serde_json::from_str(&body).unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        items.push(json!({
            "id": iid, "kind": kind, "author_id": author, "author_name": name, "author_role": role,
            "body": if kind == "system" { String::new() } else { body }, "event": event,
            "delivery_result": result, "created_at": at, "files": files,
        }));
    }
    let facts = load_facts(c, id)?.ok_or(ApiError::NotFound)?;
    let deadline = match (facts.status, last_delivery) {
        (Status::Approval, Some(at)) => {
            let days = auto_approve_days(c)?;
            at.get(..10)
                .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                .map(|d| (d + chrono::Days::new(days as u64)).to_string())
        }
        _ => None,
    };
    v["items"] = Value::Array(items);
    v["can_handle"] = json!(can_handle(who, &facts));
    v["requester_side"] = json!(requester_side(who, &facts));
    v["approval_deadline"] = json!(deadline);
    Ok(v)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    request_id: Uuid,
    client_id: String,
    target: Target,
    partner_id: Option<String>,
    title: String,
    #[serde(rename = "type")]
    kind: ReqType,
    priority: Priority,
    description: String,
    #[serde(default)]
    file_ids: Vec<String>,
}

async fn create(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    let actor = w.actor().clone();
    let title = body.title.trim().to_owned();
    let description = body.description.trim().to_owned();
    if title.is_empty() {
        return Err(ApiError::Invalid("title_required"));
    }
    if description.is_empty() {
        return Err(ApiError::Invalid("description_required"));
    }
    let today = today(&state.config);
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let sc = scope(&actor);
                match visible_client(tx, &sc, &body.client_id)? {
                    None => return Err(ApiError::NotFound),
                    Some(true) => return Err(ApiError::Invalid("client_archived")),
                    Some(false) => {}
                }
                let partner = match body.target {
                    Target::Dev => None,
                    Target::Partner => {
                        let p = body.partner_id.clone().unwrap_or_default();
                        let allowed = target_partners(tx, &body.client_id, today)?;
                        if !allowed.iter().any(|(id, _)| *id == p) {
                            return Err(ApiError::Invalid("partner_invalid"));
                        }
                        Some(p)
                    }
                };
                let number: i64 = tx
                    .query_row(
                        "SELECT COALESCE(MAX(number) + 1, 1000) FROM requests",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO requests(id, number, client_id, opened_by, target, partner_id,
                                          assignee_id, title, type, priority)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?9)",
                    params![
                        id,
                        number,
                        body.client_id,
                        actor.user_id,
                        body.target.as_str(),
                        partner,
                        title,
                        body.kind.as_str(),
                        body.priority.as_str()
                    ],
                )
                .map_err(DbError::from)?;
                let item = add_item(tx, &id, "message", Some(&actor.user_id), &description)?;
                attach_files(tx, &actor, &body.client_id, &item, &body.file_ids)?;
                audit::record(tx, &actor, "request.created", "request", &id)?;
                notify(tx, Event::Created, &id, &actor.user_id)?;
                load_request(tx, &sc, &actor.effective(), &id)
            })
        })
        .await?;
    state.push_wake.notify_one();
    Ok(Json(out))
}

async fn detail(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let sc = scope(&actor);
    let who = actor.effective();
    Ok(Json(
        state
            .db
            .read(move |c| load_request(c, &sc, &who, &id))
            .await?,
    ))
}

const FILTERS: [&str; 8] = [
    "open",
    "approval",
    "done",
    "all",
    "mine",
    "dev",
    "partner",
    "unassigned",
];

/// The demo's `FS` filters.
fn matches(filter: &str, row: &Value, me: &str) -> bool {
    let status = row["status"].as_str().unwrap_or_default();
    let open = status != "done" && status != "cancelled";
    let target = row["target"].as_str().unwrap_or_default();
    match filter {
        "open" => open,
        "approval" => status == "approval",
        "done" => status == "done",
        "all" => true,
        "mine" => target == "partner" && row["partner_id"].as_str() == Some(me) && open,
        "dev" => target == "dev" && open,
        "partner" => target == "partner" && open,
        "unassigned" => row["assignee_id"].is_null() && open,
        _ => false,
    }
}

#[derive(Deserialize)]
struct ListQuery {
    filter: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let filter = q.filter.unwrap_or_else(|| "open".into());
    if !FILTERS.contains(&filter.as_str()) {
        return Err(ApiError::Invalid("filter_invalid"));
    }
    let sc = scope(&actor);
    let me = actor.effective().user_id;
    let me2 = me.clone();
    let rows = state
        .db
        .read(move |c| {
            let mut st = c.prepare(&format!(
                "SELECT r.id, r.number, r.title, r.type, r.priority, r.client_id, cl.name, r.target,
                        r.partner_id, pu.name, r.assignee_id, au.name, r.status,
                        COALESCE((SELECT MAX(i.created_at) FROM request_items i WHERE i.request_id = r.id),
                                 r.created_at),
                        (SELECT COUNT(*) FROM notifications n
                          WHERE n.ref = r.id AND n.user_id = :me AND n.read_at IS NULL)
                 FROM requests r JOIN clients cl ON cl.id = r.client_id
                 LEFT JOIN users pu ON pu.id = r.partner_id
                 LEFT JOIN users au ON au.id = r.assignee_id
                 WHERE {}
                 ORDER BY r.created_at DESC, r.number DESC",
                requests_where(&sc)
            ))?;
            let rows = st
                .query_map(named_params! {":scope": sc.param(), ":me": me2}, |r| {
                    Ok(json!({
                        "id": r.get::<_, String>(0)?, "number": r.get::<_, i64>(1)?,
                        "title": r.get::<_, String>(2)?, "type": r.get::<_, String>(3)?,
                        "priority": r.get::<_, String>(4)?, "client_id": r.get::<_, String>(5)?,
                        "client_name": r.get::<_, String>(6)?, "target": r.get::<_, String>(7)?,
                        "partner_id": r.get::<_, Option<String>>(8)?, "partner_name": r.get::<_, Option<String>>(9)?,
                        "assignee_id": r.get::<_, Option<String>>(10)?, "assignee_name": r.get::<_, Option<String>>(11)?,
                        "status": r.get::<_, String>(12)?, "last_at": r.get::<_, String>(13)?,
                        "unread": r.get::<_, i64>(14)?,
                    }))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(rows)
        })
        .await?;
    let mut counts = serde_json::Map::new();
    for f in FILTERS {
        counts.insert(
            f.into(),
            json!(rows.iter().filter(|r| matches(f, r, &me)).count()),
        );
    }
    let shown: Vec<Value> = rows
        .into_iter()
        .filter(|r| matches(&filter, r, &me))
        .collect();
    Ok(Json(json!({"rows": shown, "counts": counts})))
}

#[derive(Deserialize)]
struct TargetsQuery {
    client_id: String,
}

async fn targets(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<TargetsQuery>,
) -> Result<Json<Value>, ApiError> {
    let sc = scope(&actor);
    let today = today(&state.config);
    let out = state
        .db
        .read(move |c| {
            if visible_client(c, &sc, &q.client_id)?.is_none() {
                return Err(ApiError::NotFound);
            }
            let rows = target_partners(c, &q.client_id, today)?;
            Ok(json!(
                rows.into_iter()
                    .map(|(id, name)| json!({"id": id, "name": name}))
                    .collect::<Vec<_>>()
            ))
        })
        .await?;
    Ok(Json(out))
}

/// The actor's display name for system lines.
fn user_name(c: &Connection, id: &str) -> Result<String, DbError> {
    Ok(c.query_row("SELECT name FROM users WHERE id = ?1", [id], |r| r.get(0))?)
}

fn set_status(tx: &Transaction, id: &str, status: Status) -> Result<(), DbError> {
    tx.execute(
        "UPDATE requests SET status = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
        params![status.as_str(), id],
    )?;
    Ok(())
}

fn latest_delivery(tx: &Transaction, id: &str, result: &str) -> Result<(), DbError> {
    tx.execute(
        "UPDATE request_items SET delivery_result = ?2 WHERE id = (
             SELECT id FROM request_items WHERE request_id = ?1 AND kind = 'delivery'
             ORDER BY created_at DESC, rowid DESC LIMIT 1)",
        params![id, result],
    )?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActBody {
    request_id: Uuid,
    body: Option<String>,
    reason: Option<String>,
    #[serde(default)]
    file_ids: Vec<String>,
    status: Option<Status>,
    #[serde(default, deserialize_with = "double_option")]
    assignee_id: Option<Option<String>>,
    partner_id: Option<String>,
}

/// Tells a missing field (None) from an explicit null (Some(None)).
fn double_option<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<String>>, D::Error> {
    Ok(Some(Option::deserialize(d)?))
}

const ACTIONS: [(&str, &str); 8] = [
    ("messages", "request.messages"),
    ("status", "request.status"),
    ("assign", "request.assign"),
    ("handover", "request.handover"),
    ("deliver", "request.deliver"),
    ("approve", "request.approve"),
    ("revise", "request.revise"),
    ("cancel", "request.cancel"),
];

async fn act(
    State(state): State<AppState>,
    w: Writer,
    Path((id, action)): Path<(String, String)>,
    ApiJson(body): ApiJson<ActBody>,
) -> Result<Json<Value>, ApiError> {
    let audit_action = ACTIONS
        .iter()
        .find(|(a, _)| *a == action)
        .map(|(_, au)| *au)
        .ok_or(ApiError::NotFound)?;
    let actor = w.actor().clone();
    let today = today(&state.config);
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                let sc = scope(&actor);
                let who = actor.effective();
                let visible: bool = tx
                    .query_row(
                        &format!("SELECT EXISTS (SELECT 1 FROM requests r WHERE r.id = :id AND {})", requests_where(&sc)),
                        named_params! {":id": id, ":scope": sc.param()},
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                let facts = load_facts(tx, &id)?.filter(|_| visible).ok_or(ApiError::NotFound)?;
                if is_closed(facts.status) {
                    return Err(ApiError::Conflict("request_closed"));
                }
                let handler = can_handle(&who, &facts);
                let requester = requester_side(&who, &facts);
                let me = actor.user_id.as_str();
                let name = user_name(tx, me)?;
                match action.as_str() {
                    "messages" => {
                        let text = body.body.as_deref().unwrap_or("").trim();
                        if text.is_empty() && body.file_ids.is_empty() {
                            return Err(ApiError::Invalid("message_empty"));
                        }
                        let item = add_item(tx, &id, "message", Some(me), text)?;
                        attach_files(tx, &actor, &facts.client_id, &item, &body.file_ids)?;
                        if facts.status == Status::Info && requester {
                            set_status(tx, &id, Status::Review)?;
                            system_line(tx, &id, json!({"e": "status", "s": "review"}))?;
                        }
                        notify(tx, Event::Message, &id, me)?;
                    }
                    "status" => {
                        if !handler {
                            return Err(ApiError::Forbidden);
                        }
                        let to = body.status.ok_or(ApiError::Invalid("status_invalid"))?;
                        if !status_change_allowed(facts.status, to) {
                            return Err(ApiError::Conflict("status_invalid"));
                        }
                        set_status(tx, &id, to)?;
                        system_line(tx, &id, json!({"e": "status", "s": to.as_str()}))?;
                    }
                    "assign" => {
                        if who.role != Role::Admin {
                            return Err(ApiError::Forbidden);
                        }
                        if facts.target != Target::Dev {
                            return Err(ApiError::Conflict("not_dev"));
                        }
                        let assignee = body.assignee_id.clone().ok_or(ApiError::Invalid("assignee_invalid"))?;
                        match &assignee {
                            Some(a) => {
                                let ok: bool = tx
                                    .query_row(
                                        "SELECT EXISTS (SELECT 1 FROM users WHERE id = ?1 AND role = 'admin' AND status = 'active')",
                                        [a],
                                        |r| r.get(0),
                                    )
                                    .map_err(DbError::from)?;
                                if !ok {
                                    return Err(ApiError::Invalid("assignee_invalid"));
                                }
                                upsert_task(tx, &id, a, today)?;
                                if facts.status == Status::New {
                                    set_status(tx, &id, Status::Working)?;
                                }
                                let an = user_name(tx, a)?;
                                tx.execute("UPDATE requests SET assignee_id = ?1 WHERE id = ?2", params![a, id])
                                    .map_err(DbError::from)?;
                                system_line(tx, &id, json!({"e": "assigned", "u": an}))?;
                            }
                            None => {
                                tx.execute(
                                    "DELETE FROM tasks WHERE request_id = ?1 AND done_at IS NULL",
                                    [&id],
                                )
                                .map_err(DbError::from)?;
                                tx.execute("UPDATE requests SET assignee_id = NULL WHERE id = ?1", [&id])
                                    .map_err(DbError::from)?;
                                system_line(tx, &id, json!({"e": "unassigned"}))?;
                            }
                        }
                        notify(tx, Event::Assigned, &id, me)?;
                    }
                    "handover" => {
                        let to = match facts.target {
                            Target::Dev => {
                                if who.role != Role::Admin {
                                    return Err(ApiError::Forbidden);
                                }
                                let p = body.partner_id.clone().unwrap_or_default();
                                let allowed = target_partners(tx, &facts.client_id, today)?;
                                let Some((_, pname)) = allowed.into_iter().find(|(pid, _)| *pid == p) else {
                                    return Err(ApiError::Invalid("partner_invalid"));
                                };
                                tx.execute(
                                    "UPDATE requests SET target = 'partner', partner_id = ?1, assignee_id = ?1 WHERE id = ?2",
                                    params![p, id],
                                )
                                .map_err(DbError::from)?;
                                tx.execute("DELETE FROM tasks WHERE request_id = ?1 AND done_at IS NULL", [&id])
                                    .map_err(DbError::from)?;
                                json!({"e": "handover", "to": "partner", "u": pname})
                            }
                            Target::Partner => {
                                if !handler {
                                    return Err(ApiError::Forbidden);
                                }
                                tx.execute(
                                    "UPDATE requests SET target = 'dev', partner_id = NULL, assignee_id = NULL WHERE id = ?1",
                                    [&id],
                                )
                                .map_err(DbError::from)?;
                                json!({"e": "handover", "to": "dev", "u": name})
                            }
                        };
                        set_status(tx, &id, Status::New)?;
                        system_line(tx, &id, to)?;
                        notify(tx, Event::Handover, &id, me)?;
                    }
                    "deliver" => {
                        if !handler {
                            return Err(ApiError::Forbidden);
                        }
                        if facts.status == Status::Approval {
                            return Err(ApiError::Conflict("already_in_approval"));
                        }
                        let text = body.body.as_deref().unwrap_or("").trim();
                        if text.is_empty() {
                            return Err(ApiError::Invalid("body_required"));
                        }
                        let item = add_item(tx, &id, "delivery", Some(me), text)?;
                        attach_files(tx, &actor, &facts.client_id, &item, &body.file_ids)?;
                        set_status(tx, &id, Status::Approval)?;
                        notify(tx, Event::Delivered, &id, me)?;
                    }
                    "approve" => {
                        if !requester {
                            return Err(ApiError::Forbidden);
                        }
                        if facts.status != Status::Approval {
                            return Err(ApiError::Conflict("not_in_approval"));
                        }
                        latest_delivery(tx, &id, "approved")?;
                        set_status(tx, &id, Status::Done)?;
                        tx.execute(
                            "UPDATE tasks SET done_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                             WHERE request_id = ?1 AND done_at IS NULL",
                            [&id],
                        )
                        .map_err(DbError::from)?;
                        system_line(tx, &id, json!({"e": "approved", "u": name}))?;
                        notify(tx, Event::Approved, &id, me)?;
                    }
                    "revise" => {
                        if !requester {
                            return Err(ApiError::Forbidden);
                        }
                        if facts.status != Status::Approval {
                            return Err(ApiError::Conflict("not_in_approval"));
                        }
                        let reason = body.reason.as_deref().unwrap_or("").trim();
                        if reason.is_empty() {
                            return Err(ApiError::Invalid("reason_required"));
                        }
                        latest_delivery(tx, &id, "revision")?;
                        let item = add_item(tx, &id, "message", Some(me), reason)?;
                        attach_files(tx, &actor, &facts.client_id, &item, &body.file_ids)?;
                        system_line(tx, &id, json!({"e": "revision"}))?;
                        set_status(tx, &id, Status::Working)?;
                        notify(tx, Event::Revision, &id, me)?;
                    }
                    _ => {
                        if !(handler || requester) {
                            return Err(ApiError::Forbidden);
                        }
                        set_status(tx, &id, Status::Cancelled)?;
                        system_line(tx, &id, json!({"e": "cancelled", "u": name}))?;
                    }
                }
                audit::record(tx, &actor, audit_action, "request", &id)?;
                load_request(tx, &sc, &who, &id)
            })
        })
        .await?;
    state.push_wake.notify_one();
    Ok(Json(out))
}

/// Creates or updates the open task linked to a dev request.
fn upsert_task(
    tx: &Transaction,
    request_id: &str,
    assignee: &str,
    today: NaiveDate,
) -> Result<(), DbError> {
    let (title, client_id, client_name): (String, String, String) = tx.query_row(
        "SELECT r.title, r.client_id, c.name FROM requests r JOIN clients c ON c.id = r.client_id WHERE r.id = ?1",
        [request_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let due = (today + chrono::Days::new(2)).to_string();
    let group = format!("{client_name} · talepler");
    let n = tx.execute(
        "UPDATE tasks SET assignee_id = ?2, title = ?3, due_date = ?4
         WHERE request_id = ?1 AND done_at IS NULL",
        params![request_id, assignee, title, due],
    )?;
    if n == 0 {
        tx.execute(
            "INSERT INTO tasks(id, title, client_id, assignee_id, due_date, group_name, request_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                Uuid::new_v4().to_string(),
                title,
                client_id,
                assignee,
                due,
                group,
                request_id
            ],
        )?;
    }
    Ok(())
}

/// Approves every delivery left unanswered for `auto_approve_days` days. Returns the count.
pub fn auto_approve(
    tx: &Transaction,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<usize, ApiError> {
    let days = auto_approve_days(tx)?;
    let cutoff = (now - chrono::Duration::days(days))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let due: Vec<String> = {
        let mut st = tx
            .prepare(
                "SELECT r.id FROM requests r
                 WHERE r.status = 'approval'
                   AND (SELECT MAX(i.created_at) FROM request_items i
                        WHERE i.request_id = r.id AND i.kind = 'delivery') <= ?1",
            )
            .map_err(DbError::from)?;
        st.query_map([&cutoff], |r| r.get(0))
            .map_err(DbError::from)?
            .collect::<rusqlite::Result<_>>()
            .map_err(DbError::from)?
    };
    for id in &due {
        latest_delivery(tx, id, "approved")?;
        set_status(tx, id, Status::Done)?;
        tx.execute(
            "UPDATE tasks SET done_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE request_id = ?1 AND done_at IS NULL",
            [id],
        )
        .map_err(DbError::from)?;
        system_line(tx, id, json!({"e": "auto_approved"}))?;
        audit::record_system(tx, "request.auto_approved", "request", id)?;
        notify(tx, Event::Approved, id, "")?;
    }
    Ok(due.len())
}
