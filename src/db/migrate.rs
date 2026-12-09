use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};

use super::DbError;

/// Ordered, embedded migrations. Append new entries only; never edit a released file.
pub const MIGRATIONS: &[(i64, &str, &str)] = &[
    (
        1,
        "0001_init.sql",
        include_str!("../../migrations/0001_init.sql"),
    ),
    (
        2,
        "0002_user_activated_at.sql",
        include_str!("../../migrations/0002_user_activated_at.sql"),
    ),
    (
        3,
        "0003_money.sql",
        include_str!("../../migrations/0003_money.sql"),
    ),
    (
        4,
        "0004_requests.sql",
        include_str!("../../migrations/0004_requests.sql"),
    ),
    (
        5,
        "0005_hardening.sql",
        include_str!("../../migrations/0005_hardening.sql"),
    ),
    (
        6,
        "0006_work.sql",
        include_str!("../../migrations/0006_work.sql"),
    ),
];

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Verifies checksums of applied migrations and applies pending ones,
/// each in its own IMMEDIATE transaction together with its bookkeeping row.
pub fn run(conn: &mut Connection) -> Result<(), DbError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    INTEGER PRIMARY KEY,
            name       TEXT NOT NULL,
            sha256     TEXT NOT NULL,
            applied_at TEXT NOT NULL
        ) STRICT;",
    )?;
    let newest: Option<i64> =
        conn.query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
            r.get(0)
        })?;
    let known = MIGRATIONS.last().map(|m| m.0).unwrap_or(0);
    if let Some(v) = newest.filter(|v| *v > known) {
        // An older binary must not run on a schema it does not know (e.g. after a rollback).
        return Err(DbError::NewerThanBinary(v));
    }
    for &(version, name, sql) in MIGRATIONS {
        let sum = sha256_hex(sql.as_bytes());
        let applied: Option<String> = conn
            .query_row(
                "SELECT sha256 FROM schema_migrations WHERE version = ?1",
                [version],
                |r| r.get(0),
            )
            .optional()?;
        match applied {
            Some(existing) if existing == sum => continue,
            Some(_) => return Err(DbError::ChecksumMismatch(version)),
            None => {
                let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                tx.execute_batch(sql)?;
                tx.execute(
                    "INSERT INTO schema_migrations(version, name, sha256, applied_at)
                     VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
                    params![version, name, sum],
                )?;
                tx.commit()?;
                tracing::info!(version, name, "applied migration");
            }
        }
    }
    Ok(())
}
