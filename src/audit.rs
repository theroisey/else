//! Audit trail. Rows are written in the same transaction as the change and hold only
//! fixed identifiers: no free text, codes or file contents.

use rusqlite::{Transaction, params};

use crate::auth::Actor;
use crate::db::DbError;

/// Audit row for an action without an `Actor` yet (sign-in).
pub fn record_user(
    tx: &Transaction,
    user_id: &str,
    action: &'static str,
    entity: &'static str,
    entity_id: &str,
) -> Result<(), DbError> {
    tx.execute(
        "INSERT INTO audit(actor_id, action, entity, entity_id) VALUES (?1, ?2, ?3, ?4)",
        params![user_id, action, entity, entity_id],
    )?;
    Ok(())
}

pub fn record(
    tx: &Transaction,
    actor: &Actor,
    action: &'static str,
    entity: &'static str,
    entity_id: &str,
) -> Result<(), DbError> {
    tx.execute(
        "INSERT INTO audit(actor_id, view_as, action, entity, entity_id) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            actor.user_id,
            actor.view_as.as_ref().map(|v| v.user_id.as_str()),
            action,
            entity,
            entity_id
        ],
    )?;
    Ok(())
}

/// Audit row for a change made by the server itself (no actor), e.g. charge generation.
pub fn record_system(
    tx: &Transaction,
    action: &'static str,
    entity: &'static str,
    entity_id: &str,
) -> Result<(), DbError> {
    tx.execute(
        "INSERT INTO audit(actor_id, action, entity, entity_id) VALUES (NULL, ?1, ?2, ?3)",
        params![action, entity, entity_id],
    )?;
    Ok(())
}
