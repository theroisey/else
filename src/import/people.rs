//! Legacy staff, commercial partners and clients (spec §12.2).
//!
//! Staff become admins; password hashes are not copied (login is by email code).
//! Partners had no email in the legacy app, so each gets a unique placeholder
//! address and is listed; the admin enters the real one before inviting.

use rusqlite::params;

use super::{Ctx, ImportError, instant};

pub(crate) fn import_people(ctx: &mut Ctx) -> Result<(), ImportError> {
    let mut staff = ctx.src.prepare(
        "SELECT id, email, display_name, status, created_at FROM users ORDER BY created_at, id",
    )?;
    let rows = staff
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, email, name, status, created) in &rows {
        let created = instant(created);
        ctx.tx.execute(
            "INSERT INTO users(id, email, name, role, status, created_at, activated_at) VALUES (?1, ?2, ?3, 'admin', ?4, ?5, ?5)",
            params![id, email.trim().to_lowercase(), name.trim(), status, created],
        )?;
    }
    ctx.counts.push(("admins", rows.len()));

    let mut partners = ctx.src.prepare(
        "SELECT id, name, created_at, archived_at FROM commercial_partners ORDER BY name, id",
    )?;
    let rows = partners
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name, created, archived) in &rows {
        let email = format!("partner-{}@placeholder.invalid", id.to_lowercase());
        let status = if archived.is_some() {
            "disabled"
        } else {
            "invited"
        };
        ctx.tx.execute(
            "INSERT INTO users(id, email, name, role, status, created_at) VALUES (?1, ?2, ?3, 'partner', ?4, ?5)",
            params![id, email, name.trim(), status, instant(created)],
        )?;
        ctx.report
            .note("Placeholder emails", format!("{name} ({status}): {email}"));
    }
    ctx.counts.push(("partners", rows.len()));

    let mut clients = ctx.src.prepare(
        "SELECT id, name, legal_name, created_at, archived_at FROM clients ORDER BY created_at, id",
    )?;
    let rows = clients
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name, legal, created, archived) in &rows {
        let shown = if legal.trim().is_empty() {
            name.trim()
        } else {
            legal.trim()
        };
        ctx.tx.execute(
            "INSERT INTO clients(id, name, archived_at, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![
                id,
                shown,
                archived.as_deref().map(instant),
                instant(created)
            ],
        )?;
    }
    ctx.counts.push(("clients", rows.len()));

    let mut contacts = ctx.src.prepare(
        "SELECT CASE WHEN c.legal_name <> '' THEN c.legal_name ELSE c.name END, k.name, k.email, k.phone
         FROM client_contacts k JOIN clients c ON c.id = k.client_id ORDER BY 1, k.position",
    )?;
    let rows = contacts
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (client, name, email, phone) in rows {
        let reach: Vec<&str> = [email.as_str(), phone.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        let reach = if reach.is_empty() {
            "no email or phone".to_owned()
        } else {
            reach.join(", ")
        };
        ctx.report
            .note("Client contacts", format!("{client}: {name} ({reach})"));
    }
    Ok(())
}
