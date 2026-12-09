//! Shared rules for tasks, reminders and recurring tasks (spec §8).

use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use uuid::Uuid;

use crate::audit;

use crate::auth::{Actor, Role};
use crate::db::DbError;
use crate::domain::visibility::{Scope, scope};
use crate::error::ApiError;
use crate::routes::requests::visible_client;

/// The caller's scope; clients never see work items, so they get 404.
pub fn work_scope(actor: &Actor) -> Result<Scope, ApiError> {
    let sc = scope(actor);
    if sc.is_client() {
        Err(ApiError::NotFound)
    } else {
        Ok(sc)
    }
}

/// Trimmed title or text, 1–200 characters.
pub fn clean_title(s: &str) -> Result<String, ApiError> {
    let t = s.trim();
    let n = t.chars().count();
    if n == 0 || n > 200 {
        return Err(ApiError::Invalid("title_required"));
    }
    Ok(t.to_owned())
}

/// An admin assigns to an invited or active admin or partner; a partner only to themself.
pub fn check_assignee(c: &Connection, actor: &Actor, assignee: &str) -> Result<(), ApiError> {
    if actor.role != Role::Admin {
        return if assignee == actor.user_id {
            Ok(())
        } else {
            Err(ApiError::Invalid("assignee_invalid"))
        };
    }
    let ok: Option<i64> = c
        .query_row(
            "SELECT 1 FROM users WHERE id = ?1 AND role IN ('admin', 'partner')
               AND status IN ('invited', 'active')",
            [assignee],
            |r| r.get(0),
        )
        .optional()
        .map_err(DbError::from)?;
    ok.map(|_| ()).ok_or(ApiError::Invalid("assignee_invalid"))
}

/// The optional client must be visible to the caller and not archived.
pub fn check_client(c: &Connection, sc: &Scope, client_id: Option<&str>) -> Result<(), ApiError> {
    match client_id {
        None => Ok(()),
        Some(id) => match visible_client(c, sc, id)? {
            Some(false) => Ok(()),
            _ => Err(ApiError::Invalid("client_invalid")),
        },
    }
}

/// Active and invited admins and partners for an admin; only the caller for a partner.
pub fn assignees(c: &Connection, actor: &Actor) -> Result<Vec<(String, String)>, DbError> {
    let who = actor.effective();
    let mut st = c.prepare(
        "SELECT id, name FROM users
         WHERE status IN ('invited', 'active') AND role IN ('admin', 'partner')
           AND (?1 = 'admin' OR id = ?2)
         ORDER BY name, id",
    )?;
    let rows = st
        .query_map([who.role.as_str(), who.user_id.as_str()], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Demo `setAssignee`: assigning a request creates its linked task, or moves the open one.
/// The title follows the request and the due date restarts at today + 2 days.
pub fn link_request_task(
    tx: &Transaction,
    request_id: &str,
    assignee: &str,
    today: NaiveDate,
) -> Result<(), DbError> {
    let (title, client_id, client_name): (String, String, String) = tx.query_row(
        "SELECT r.title, r.client_id, c.name FROM requests r JOIN clients c ON c.id = r.client_id
         WHERE r.id = ?1",
        [request_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let due = (today + chrono::Days::new(2)).to_string();
    let n = tx.execute(
        "UPDATE tasks SET assignee_id = ?2, title = ?3, due_date = ?4
         WHERE request_id = ?1 AND done_at IS NULL",
        params![request_id, assignee, title, due],
    )?;
    if n == 0 {
        let id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO tasks(id, title, client_id, assignee_id, due_date, group_name, request_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                title,
                client_id,
                assignee,
                due,
                format!("{client_name} · talepler"),
                request_id
            ],
        )?;
        audit::record_system(tx, "task.linked", "task", &id)?;
    }
    Ok(())
}

/// Completes the request's open linked tasks. Returns how many were completed.
pub fn complete_request_tasks(tx: &Transaction, request_id: &str) -> Result<usize, DbError> {
    let ids: Vec<String> = {
        let mut st =
            tx.prepare("SELECT id FROM tasks WHERE request_id = ?1 AND done_at IS NULL")?;
        st.query_map([request_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for id in &ids {
        tx.execute(
            "UPDATE tasks SET done_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
            [id],
        )?;
        audit::record_system(tx, "task.auto_done", "task", id)?;
    }
    Ok(ids.len())
}
