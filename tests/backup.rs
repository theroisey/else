use std::fs;

use roisey_else::backup;
use roisey_else::db::{Db, DbError};

#[tokio::test]
async fn backup_copies_db_and_files() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let db = Db::open(&data.path().join("else.db")).unwrap();
    db.write(|tx| {
        tx.execute(
            "INSERT INTO users(id, email, name, role, status) VALUES ('u1', 'a@x.test', 'A', 'admin', 'active')",
            [],
        )?;
        Ok::<_, DbError>(())
    })
    .await
    .unwrap();
    let file_rel = "files/ab/abcd1234";
    fs::create_dir_all(data.path().join("files/ab")).unwrap();
    fs::write(data.path().join(file_rel), b"hello bytes").unwrap();

    let out = backup::run_at(data.path(), dest.path(), "20261209T120000").unwrap();
    assert_eq!(out, dest.path().join("else-20261209T120000"));

    let copy = rusqlite::Connection::open(out.join("else.db")).unwrap();
    let email: String = copy
        .query_row("SELECT email FROM users WHERE id = 'u1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(email, "a@x.test");
    let integrity: String = copy
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");

    assert_eq!(fs::read(out.join(file_rel)).unwrap(), b"hello bytes");

    let sums = fs::read_to_string(out.join("SHA256SUMS")).unwrap();
    let lines: Vec<&str> = sums.lines().collect();
    assert_eq!(lines.len(), 2, "{sums}");
    assert!(lines.iter().any(|l| l.ends_with("  else.db")));
    assert!(lines.iter().any(|l| l.ends_with(&format!("  {file_rel}"))));
    assert!(sums.contains(&roisey_else::db::migrate::sha256_hex(b"hello bytes")));

    let err = backup::run_at(data.path(), dest.path(), "20261209T120000").unwrap_err();
    assert!(err.to_string().contains("destination_exists"), "{err}");
}

#[test]
fn backup_without_files_dir_still_works() {
    let data = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    drop(Db::open(&data.path().join("else.db")).unwrap());
    let out = backup::run(data.path(), dest.path()).unwrap();
    let sums = fs::read_to_string(out.join("SHA256SUMS")).unwrap();
    assert_eq!(sums.lines().count(), 1);
}
