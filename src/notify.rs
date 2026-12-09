//! In-app notification rows for request events (spec §7). Push delivery reads these rows later.

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::auth::Role;
use crate::db::DbError;
use crate::domain::requests::{Candidate, Event, ReqFacts, Status, Target, recipients};

pub fn load_facts(c: &Connection, request_id: &str) -> Result<Option<ReqFacts>, DbError> {
    Ok(c.query_row(
        "SELECT client_id, opened_by, target, partner_id, assignee_id, status FROM requests WHERE id = ?1",
        [request_id],
        |r| {
            Ok(ReqFacts {
                client_id: r.get(0)?,
                opened_by: r.get(1)?,
                target: Target::parse(&r.get::<_, String>(2)?).unwrap_or(Target::Dev),
                partner_id: r.get(3)?,
                assignee_id: r.get(4)?,
                status: Status::parse(&r.get::<_, String>(5)?).unwrap_or(Status::New),
            })
        },
    )
    .optional()?)
}

/// Inserts one notification per recipient and returns the recipients.
pub fn notify(
    tx: &Transaction,
    event: Event,
    request_id: &str,
    actor_id: &str,
) -> Result<Vec<String>, DbError> {
    let Some(facts) = load_facts(tx, request_id)? else {
        return Ok(vec![]);
    };
    let candidates: Vec<Candidate> = {
        let mut st = tx.prepare(
            "SELECT u.id, u.role, u.client_id,
                    EXISTS (SELECT 1 FROM services vs JOIN service_terms vt ON vt.service_id = vs.id
                            WHERE vs.client_id = ?1 AND vt.partner_id = u.id)
             FROM users u WHERE u.status IN ('invited', 'active')",
        )?;
        st.query_map([&facts.client_id], |r| {
            Ok(Candidate {
                user_id: r.get(0)?,
                role: Role::parse(&r.get::<_, String>(1)?).unwrap_or(Role::Client),
                client_id: r.get(2)?,
                sees_client: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    let to = recipients(event, &facts, &candidates, actor_id);
    for user in &to {
        tx.execute(
            "INSERT INTO notifications(id, user_id, kind, ref, created_at)
             VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![
                uuid::Uuid::new_v4().to_string(),
                user,
                event.as_str(),
                request_id
            ],
        )?;
    }
    Ok(to)
}
