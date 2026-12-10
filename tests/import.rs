//! Legacy import (spec §12): mapping, guards and the zero-difference report.

mod support;

use rusqlite::{Connection, OpenFlags};
use support::legacy::{self, build_legacy};
use tempfile::TempDir;

fn fixture() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("legacy.db");
    build_legacy(&path);
    (dir, path)
}

fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn legacy_fixture_builds_and_opens_read_only() {
    let (_dir, path) = fixture();
    let uri = format!("file:{}?mode=ro&immutable=1", path.display());
    let c = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    assert_eq!(
        count(&c, "SELECT count(*) FROM collections"),
        legacy::COLLECTIONS as i64
    );
    assert!(count(&c, "SELECT count(*) FROM payments") >= 6);
    assert_eq!(count(&c, "SELECT count(*) FROM request_evidence"), 3);
    // `paid_minor` equals payments minus reversals for every collection.
    assert_eq!(
        count(
            &c,
            "SELECT count(*) FROM collections c WHERE paid_minor <>
               (SELECT coalesce(sum(amount_minor),0) FROM payments WHERE collection_id=c.id)
             - (SELECT coalesce(sum(amount_minor),0) FROM payment_reversals WHERE collection_id=c.id)"
        ),
        0
    );
    let ok: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0)).unwrap();
    assert_eq!(ok, "ok");
}
