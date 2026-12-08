//! Audit trail. Rows are written in the same transaction as the change and hold only
//! fixed identifiers: no free text, codes or file contents.

use rusqlite::{Transaction, params};

use crate::auth::Actor;
use crate::db::DbError;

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
