//! Operator commands run from the container shell.

use rusqlite::params;

use crate::auth::otp::normalize;
use crate::db::{Db, DbError};

/// Inserts an active admin. Refuses when an admin already exists unless `force`.
pub async fn create_admin(db: &Db, email: &str, name: &str, force: bool) -> Result<String, String> {
    let email = normalize(email);
    let name = name.trim().to_owned();
    if !email.contains('@') || name.is_empty() {
        return Err("a valid --email and a non-empty --name are required".into());
    }
    db.write(move |tx| {
        let admins: i64 =
            tx.query_row("SELECT COUNT(*) FROM users WHERE role = 'admin'", [], |r| {
                r.get(0)
            })?;
        if admins > 0 && !force {
            return Ok(Err(
                "an admin already exists; use --force to add another".to_owned()
            ));
        }
        let taken: i64 = tx.query_row(
            "SELECT COUNT(*) FROM users WHERE email = ?1",
            [&email],
            |r| r.get(0),
        )?;
        if taken > 0 {
            return Ok(Err("a user with this email already exists".to_owned()));
        }
        let id = uuid::Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO users(id, email, name, role, status, activated_at)
             VALUES (?1, ?2, ?3, 'admin', 'active', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
            params![id, email, name],
        )?;
        Ok::<_, DbError>(Ok(id))
    })
    .await
    .map_err(|e| e.to_string())?
}
