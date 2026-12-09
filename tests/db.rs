use roisey_else::db::{Db, DbError};
use rusqlite::{Connection, params};

fn temp_db_path() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("else.db");
    (dir, path)
}

/// Inserts client → service → terms → charge (amount 1000) and returns the charge id.
fn seed_charge(conn: &Connection) -> String {
    conn.execute_batch(
        "INSERT INTO clients(id, name) VALUES ('c1', 'Client');
         INSERT INTO users(id, email, name, role, status) VALUES ('u1', 'a@x.test', 'Admin', 'admin', 'active');
         INSERT INTO services(id, client_id, name, frequency, start_date, status)
             VALUES ('s1', 'c1', 'Hosting', 'monthly', '2026-01-01', 'active');
         INSERT INTO service_terms(id, service_id, effective_from, amount, currency, partner_id, partner_share)
             VALUES ('t1', 's1', '2026-01-01', 1000, 'EUR', NULL, 0);
         INSERT INTO charges(id, client_id, service_id, period, description, due_date, amount, currency, partner_share)
             VALUES ('ch1', 'c1', 's1', '2026-01', 'Hosting', '2026-01-01', 1000, 'EUR', 0);",
    )
    .unwrap();
    "ch1".into()
}

fn pay(conn: &Connection, id: &str, charge: &str, amount: i64) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO payments(id, charge_id, paid_on, amount, created_by) VALUES (?1, ?2, '2026-01-02', ?3, 'u1')",
        params![id, charge, amount],
    )
}

fn refund(conn: &Connection, id: &str, payment: &str, amount: i64) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO refunds(id, payment_id, refunded_on, amount, reason, created_by) VALUES (?1, ?2, '2026-01-03', ?3, 'r', 'u1')",
        params![id, payment, amount],
    )
}

#[tokio::test]
async fn fresh_db_applies_all_migrations() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let (versions, journal, fk, sync): (Vec<i64>, String, i64, i64) = db
        .read(|c| {
            let mut st = c.prepare("SELECT version FROM schema_migrations ORDER BY version")?;
            let v = st
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<i64>>>()?;
            let j = c.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
            let f = c.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
            let s = c.query_row("PRAGMA synchronous", [], |r| r.get(0))?;
            Ok::<_, DbError>((v, j, f, s))
        })
        .await
        .unwrap();
    assert_eq!(versions, vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(journal, "wal");
    assert_eq!(fk, 1);
    assert_eq!(sync, 2);
}

#[tokio::test]
async fn reopen_does_not_reapply() {
    let (_dir, path) = temp_db_path();
    drop(Db::open(&path).unwrap());
    let db = Db::open(&path).unwrap();
    let n: i64 = db
        .read(|c| {
            Ok::<_, DbError>(
                c.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))?,
            )
        })
        .await
        .unwrap();
    assert_eq!(n, 6);
}

#[tokio::test]
async fn changed_applied_migration_is_refused() {
    let (_dir, path) = temp_db_path();
    drop(Db::open(&path).unwrap());
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE schema_migrations SET sha256 = 'deadbeef' WHERE version = 1",
            [],
        )
        .unwrap();
    let err = Db::open(&path).err().expect("open must fail");
    assert!(
        err.to_string().contains("migration_checksum_mismatch"),
        "{err}"
    );
}

#[tokio::test]
async fn payments_are_append_only() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let (upd, del) = db
        .write(|tx| {
            let charge = seed_charge(tx);
            pay(tx, "p1", &charge, 600)?;
            let upd = tx
                .execute("UPDATE payments SET amount = 1 WHERE id = 'p1'", [])
                .unwrap_err();
            let del = tx
                .execute("DELETE FROM payments WHERE id = 'p1'", [])
                .unwrap_err();
            Ok::<_, DbError>((upd.to_string(), del.to_string()))
        })
        .await
        .unwrap();
    assert!(upd.contains("append_only"), "{upd}");
    assert!(del.contains("append_only"), "{del}");
}

#[tokio::test]
async fn payment_cannot_exceed_remaining() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let err = db
        .write(|tx| {
            let charge = seed_charge(tx);
            pay(tx, "p1", &charge, 600)?;
            Ok::<_, DbError>(pay(tx, "p2", &charge, 401).unwrap_err().to_string())
        })
        .await
        .unwrap();
    assert!(err.contains("exceeds_remaining"), "{err}");
}

#[tokio::test]
async fn refund_cannot_exceed_payment() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let err = db
        .write(|tx| {
            let charge = seed_charge(tx);
            pay(tx, "p1", &charge, 600)?;
            refund(tx, "r1", "p1", 600)?;
            Ok::<_, DbError>(refund(tx, "r2", "p1", 1).unwrap_err().to_string())
        })
        .await
        .unwrap();
    assert!(err.contains("exceeds_payment"), "{err}");
}

#[tokio::test]
async fn charge_with_payments_cannot_be_cancelled() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let err = db
        .write(|tx| {
            let charge = seed_charge(tx);
            pay(tx, "p1", &charge, 100)?;
            Ok::<_, DbError>(
                tx.execute(
                    "UPDATE charges SET cancelled_at = '2026-01-05T00:00:00Z' WHERE id = 'ch1'",
                    [],
                )
                .unwrap_err()
                .to_string(),
            )
        })
        .await
        .unwrap();
    assert!(err.contains("charge_has_payments"), "{err}");
}

#[tokio::test]
async fn write_rolls_back_on_error() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let res: Result<(), DbError> = db
        .write(|tx| {
            tx.execute("INSERT INTO clients(id, name) VALUES ('c9', 'Gone')", [])?;
            Err(DbError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
        })
        .await;
    assert!(res.is_err());
    let n: i64 = db
        .read(|c| Ok::<_, DbError>(c.query_row("SELECT COUNT(*) FROM clients", [], |r| r.get(0))?))
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn insert_or_replace_cannot_rewrite_money_rows() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let errs = db
        .write(|tx| {
            let charge = seed_charge(tx);
            pay(tx, "p1", &charge, 600)?;
            refund(tx, "r1", "p1", 100)?;
            tx.execute(
                "INSERT INTO partner_moves(id, partner_id, direction, moved_on, amount, currency)
                 VALUES ('m1', 'u1', 'roisey_to_partner', '2026-01-04', 50, 'EUR')",
                [],
            )?;
            let attempts = [
                "INSERT OR REPLACE INTO payments(id, charge_id, paid_on, amount) VALUES ('p1', 'ch1', '1999-01-01', 5)",
                "REPLACE INTO refunds(id, payment_id, refunded_on, amount, reason) VALUES ('r1', 'p1', '1999-01-01', 1, 'x')",
                "INSERT OR REPLACE INTO partner_moves(id, partner_id, direction, moved_on, amount, currency) VALUES ('m1', 'u1', 'partner_to_roisey', '1999-01-01', 1, 'EUR')",
                "INSERT OR REPLACE INTO service_terms(id, service_id, effective_from, amount, currency, partner_share) VALUES ('t1', 's1', '2026-01-01', 1, 'EUR', 0)",
            ];
            Ok::<_, DbError>(
                attempts
                    .iter()
                    .map(|sql| tx.execute(sql, []).map(|_| ()).map_err(|e| e.to_string()))
                    .collect::<Vec<_>>(),
            )
        })
        .await
        .unwrap();
    for e in errs {
        assert!(
            e.as_ref().is_err_and(|m| m.contains("append_only")),
            "{e:?}"
        );
    }
}

#[tokio::test]
async fn database_newer_than_binary_is_refused() {
    let (_dir, path) = temp_db_path();
    drop(Db::open(&path).unwrap());
    Connection::open(&path)
        .unwrap()
        .execute(
            "INSERT INTO schema_migrations(version, name, sha256, applied_at) VALUES (999, 'future.sql', 'x', '2030-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    let err = Db::open(&path).err().expect("open must fail");
    assert!(
        err.to_string().contains("database_newer_than_binary"),
        "{err}"
    );
}

#[tokio::test]
async fn busy_reader_does_not_block_other_reads() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let slow = {
        let db = db.clone();
        tokio::spawn(async move {
            db.read(|_c| {
                std::thread::sleep(std::time::Duration::from_millis(800));
                Ok::<_, DbError>(())
            })
            .await
        })
    };
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let start = std::time::Instant::now();
    // More quick reads than there are readers: round-robin alone would land on the busy one.
    for _ in 0..8 {
        db.read(|c| Ok::<_, DbError>(c.query_row("SELECT 1", [], |r| r.get::<_, i64>(0))?))
            .await
            .unwrap();
    }
    assert!(
        start.elapsed() < std::time::Duration::from_millis(400),
        "{:?}",
        start.elapsed()
    );
    slow.await.unwrap().unwrap();
}

#[tokio::test]
async fn email_lookup_uses_the_nocase_index() {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path).unwrap();
    let plan: String = db
        .read(|c| {
            let sql = format!(
                "EXPLAIN QUERY PLAN {}",
                roisey_else::auth::otp::USER_BY_EMAIL_SQL
            );
            let mut st = c.prepare(&sql)?;
            let rows = st
                .query_map(["a@x.test"], |r| r.get::<_, String>(3))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(rows.join(" | "))
        })
        .await
        .unwrap();
    assert!(plan.contains("INDEX users_email"), "{plan}");
}
