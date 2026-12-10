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

use roisey_else::import::{self, ImportError, instant, instant_ms};

const TZ: chrono_tz::Tz = chrono_tz::Europe::Istanbul;

fn file_sha(path: &std::path::Path) -> String {
    legacy::sha(&std::fs::read(path).unwrap())
}

/// Imports the synthetic fixture into a fresh data dir.
#[allow(dead_code)] // TEMP: used from Task 3
fn imported() -> (TempDir, std::path::PathBuf, import::Summary, Connection) {
    let (dir, src) = fixture();
    let data = dir.path().join("data");
    let summary = import::run(&src, &data, TZ).unwrap();
    let db = Connection::open(data.join("else.db")).unwrap();
    (dir, data, summary, db)
}

#[test]
fn second_run_refuses_and_source_untouched() {
    let (dir, src) = fixture();
    let before = file_sha(&src);
    let data = dir.path().join("data");
    import::run(&src, &data, TZ).unwrap();
    assert!(matches!(
        import::run(&src, &data, TZ),
        Err(ImportError::TargetNotEmpty)
    ));
    assert_eq!(file_sha(&src), before);
    assert!(!dir.path().join("legacy.db-wal").exists());
    assert!(data.join("import-report.md").is_file());
}

#[test]
fn refuses_source_with_wal() {
    let (dir, src) = fixture();
    std::fs::write(dir.path().join("legacy.db-wal"), [0u8]).unwrap();
    let err = import::run(&src, &dir.path().join("data"), TZ).unwrap_err();
    assert!(matches!(err, ImportError::SourceHasWal), "{err}");
}

#[test]
fn missing_source_is_an_error() {
    let dir = TempDir::new().unwrap();
    let err = import::run(&dir.path().join("nope.db"), &dir.path().join("data"), TZ).unwrap_err();
    assert!(matches!(err, ImportError::SourceOpen(_)), "{err}");
}

#[test]
fn instant_drops_microseconds() {
    assert_eq!(
        instant("2026-03-04T05:06:07.123456Z"),
        "2026-03-04T05:06:07Z"
    );
    assert_eq!(
        instant_ms("2026-03-04T05:06:07.123456Z"),
        "2026-03-04T05:06:07.123Z"
    );
    assert_eq!(instant("2026-03-04T05:06:07Z"), "2026-03-04T05:06:07Z");
}
