//! User administration (admin only) and read-only view-as.

use axum::extract::{Path, State};
use axum::routing::{patch, post};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::otp::normalize;
use crate::auth::{Actor, Role, ViewAsExit, Writer};
use crate::db::DbError;
use crate::domain::visibility::require_admin;
use crate::error::{ApiError, ApiJson};
use crate::idempotency;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/users", post(invite).get(list))
        .route("/api/users/{id}", patch(update))
        .route("/api/view-as", post(start_view_as).delete(stop_view_as))
}

const USER_SELECT: &str =
    "SELECT u.id, u.name, u.email, u.role, u.client_id, c.name, u.status, u.created_at
     FROM users u LEFT JOIN clients c ON c.id = u.client_id";

fn user_json(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?,
        "name": r.get::<_, String>(1)?,
        "email": r.get::<_, String>(2)?,
        "role": r.get::<_, String>(3)?,
        "client_id": r.get::<_, Option<String>>(4)?,
        "client_name": r.get::<_, Option<String>>(5)?,
        "status": r.get::<_, String>(6)?,
        "created_at": r.get::<_, String>(7)?,
    }))
}

fn load_user(c: &Connection, id: &str) -> Result<Option<Value>, DbError> {
    Ok(
        c.query_row(&format!("{USER_SELECT} WHERE u.id = ?1"), [id], user_json)
            .optional()?,
    )
}

async fn list(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, ApiError> {
    require_admin(&actor)?;
    let users = state
        .db
        .read(|c| {
            let mut st = c.prepare(&format!(
                "{USER_SELECT} ORDER BY CASE u.role WHEN 'admin' THEN 0 WHEN 'partner' THEN 1 ELSE 2 END,
                 u.name COLLATE NOCASE, u.id"
            ))?;
            let rows = st
                .query_map([], user_json)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(rows)
        })
        .await?;
    Ok(Json(Value::Array(users)))
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum RoleIn {
    Admin,
    Partner,
    Client,
}

impl From<RoleIn> for Role {
    fn from(r: RoleIn) -> Role {
        match r {
            RoleIn::Admin => Role::Admin,
            RoleIn::Partner => Role::Partner,
            RoleIn::Client => Role::Client,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InviteBody {
    request_id: Uuid,
    name: String,
    email: String,
    role: RoleIn,
    client_id: Option<String>,
}

/// A person's name: trimmed, 1–100 characters, no control characters. Every path that
/// stores a name (invite, admin rename, own profile) uses this.
pub(crate) fn clean_name(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ApiError::Invalid("name_required"));
    }
    if name.chars().count() > 100 {
        return Err(ApiError::Invalid("name_too_long"));
    }
    if name.chars().any(char::is_control) {
        return Err(ApiError::Invalid("name_invalid"));
    }
    Ok(name.to_owned())
}

fn valid_email(e: &str) -> bool {
    let Some((local, domain)) = e.split_once('@') else {
        return false;
    };
    e.len() <= 254
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !e.chars().any(|c| c.is_whitespace() || c.is_control())
}

async fn invite(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<InviteBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let name = clean_name(&body.name)?;
    let email = normalize(&body.email);
    if !valid_email(&email) {
        return Err(ApiError::Invalid("email_invalid"));
    }
    let role: Role = body.role.into();
    let client_id = body.client_id.filter(|c| !c.trim().is_empty());
    match (role, &client_id) {
        (Role::Client, None) => return Err(ApiError::Invalid("client_required")),
        (Role::Admin | Role::Partner, Some(_)) => {
            return Err(ApiError::Invalid("client_not_allowed"));
        }
        _ => {}
    }
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, body.request_id, |tx| {
                if let Some(cid) = &client_id {
                    let exists: i64 = tx
                        .query_row(
                            "SELECT COUNT(*) FROM clients WHERE id = ?1 AND archived_at IS NULL",
                            [cid],
                            |r| r.get(0),
                        )
                        .map_err(DbError::from)?;
                    if exists == 0 {
                        return Err(ApiError::Invalid("client_required"));
                    }
                }
                let taken: i64 = tx
                    .query_row(
                        "SELECT COUNT(*) FROM users WHERE email = ?1 COLLATE NOCASE",
                        [&email],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                if taken > 0 {
                    return Err(ApiError::Conflict("email_taken"));
                }
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO users(id, email, name, role, client_id, status)
                     VALUES (?1, ?2, ?3, ?4, ?5, 'invited')",
                    params![id, email, name, role.as_str(), client_id],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "user.invited", "user", &id)?;
                load_user(tx, &id)?.ok_or(ApiError::Internal)
            })
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum StatusIn {
    Active,
    Disabled,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateBody {
    request_id: Option<Uuid>,
    name: Option<String>,
    /// Only while the user is still `invited`: imported partners start with a
    /// placeholder address that the admin replaces before they sign in.
    email: Option<String>,
    status: Option<StatusIn>,
}

async fn update(
    State(state): State<AppState>,
    w: Writer,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    let name = body.name.as_deref().map(clean_name).transpose()?;
    let email = body.email.as_deref().map(normalize);
    if email.as_deref().is_some_and(|e| !valid_email(e)) {
        return Err(ApiError::Invalid("email_invalid"));
    }
    if body.status == Some(StatusIn::Disabled) && id == actor.user_id {
        return Err(ApiError::Invalid("cannot_disable_self"));
    }
    let request_id = body.request_id;
    let out = state
        .db
        .write(move |tx| {
            let apply = |tx: &rusqlite::Transaction| {
                let current: Option<String> = tx
                    .query_row("SELECT status FROM users WHERE id = ?1", [&id], |r| {
                        r.get(0)
                    })
                    .optional()
                    .map_err(DbError::from)?;
                let Some(current) = current else {
                    return Err(ApiError::NotFound);
                };
                if let Some(n) = &name {
                    tx.execute("UPDATE users SET name = ?1 WHERE id = ?2", params![n, id])
                        .map_err(DbError::from)?;
                }
                let mut action = "user.updated";
                let mut email_only = false;
                if let Some(e) = &email {
                    if current != "invited" {
                        return Err(ApiError::Invalid("email_locked"));
                    }
                    let taken: i64 = tx
                        .query_row(
                            "SELECT COUNT(*) FROM users WHERE email = ?1 COLLATE NOCASE AND id <> ?2",
                            params![e, id],
                            |r| r.get(0),
                        )
                        .map_err(DbError::from)?;
                    if taken > 0 {
                        return Err(ApiError::Conflict("email_taken"));
                    }
                    tx.execute("UPDATE users SET email = ?1 WHERE id = ?2", params![e, id])
                        .map_err(DbError::from)?;
                    // A code sent to the old address must not sign in to this account.
                    tx.execute(
                        "UPDATE otp_challenges SET consumed_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                         WHERE user_id = ?1 AND consumed_at IS NULL",
                        [&id],
                    )
                    .map_err(DbError::from)?;
                    audit::record(tx, &actor, "user.email", "user", &id)?;
                    email_only = name.is_none() && body.status.is_none();
                }
                match body.status {
                    Some(StatusIn::Disabled) if current != "disabled" => {
                        tx.execute("UPDATE users SET status = 'disabled' WHERE id = ?1", [&id])
                            .map_err(DbError::from)?;
                        tx.execute("DELETE FROM sessions WHERE user_id = ?1", [&id])
                            .map_err(DbError::from)?;
                        action = "user.disabled";
                    }
                    Some(StatusIn::Active) if current == "disabled" => {
                        // Back to 'invited' unless the user has ever signed in.
                        tx.execute(
                            "UPDATE users SET status = CASE WHEN activated_at IS NULL
                                THEN 'invited' ELSE 'active' END WHERE id = ?1",
                            [&id],
                        )
                        .map_err(DbError::from)?;
                    }
                    _ => {}
                }
                if !email_only {
                    audit::record(tx, &actor, action, "user", &id)?;
                }
                load_user(tx, &id)?.ok_or(ApiError::Internal)
            };
            // A plain update is naturally idempotent; store a response only when the
            // client sent a request_id.
            match request_id {
                Some(rid) => idempotency::run(tx, &actor, rid, apply),
                None => apply(tx),
            }
        })
        .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewAsBody {
    user_id: String,
}

async fn start_view_as(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<ViewAsBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(w.actor())?;
    let actor = w.actor().clone();
    state
        .db
        .write(move |tx| {
            let role: Option<String> = tx
                .query_row(
                    "SELECT role FROM users WHERE id = ?1",
                    [&body.user_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(DbError::from)?;
            match role.as_deref() {
                None => return Err(ApiError::NotFound),
                Some("admin") => return Err(ApiError::Invalid("cannot_view_admin")),
                _ => {}
            }
            tx.execute(
                "UPDATE sessions SET view_as_user_id = ?1 WHERE id = ?2",
                params![body.user_id, actor.session_id],
            )
            .map_err(DbError::from)?;
            audit::record(tx, &actor, "view_as.started", "user", &body.user_id)?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({})))
}

/// The one write allowed in view-as mode.
async fn stop_view_as(
    State(state): State<AppState>,
    w: ViewAsExit,
) -> Result<Json<Value>, ApiError> {
    let actor = w.actor().clone();
    if actor.view_as.is_none() {
        return Ok(Json(json!({})));
    }
    state
        .db
        .write(move |tx| {
            tx.execute(
                "UPDATE sessions SET view_as_user_id = NULL WHERE id = ?1",
                [&actor.session_id],
            )?;
            let target = actor
                .view_as
                .as_ref()
                .map(|v| v.user_id.clone())
                .unwrap_or_default();
            audit::record(tx, &actor, "view_as.stopped", "user", &target)?;
            Ok::<_, DbError>(())
        })
        .await?;
    Ok(Json(json!({})))
}
