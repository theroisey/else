//! Shared rules for tasks, reminders and recurring tasks (spec §8).

use rusqlite::{Connection, OptionalExtension};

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
