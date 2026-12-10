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

fn text(c: &Connection, sql: &str, id: &str) -> Option<String> {
    c.query_row(sql, [id], |r| r.get(0)).unwrap()
}

fn report(data: &std::path::Path) -> String {
    std::fs::read_to_string(data.join("import-report.md")).unwrap()
}

/// The lines of one `## <title>` section of the report.
fn section(md: &str, title: &str) -> String {
    let start = md
        .find(&format!("\n## {title}\n"))
        .unwrap_or_else(|| panic!("no section {title}"));
    let rest = &md[start + 4 + title.len()..];
    rest[..rest.find("\n## ").unwrap_or(rest.len())].to_owned()
}

#[test]
fn people_and_clients_map() {
    let (_dir, data, _s, db) = imported();
    let row = |id: &str| -> (String, String, String, Option<String>) {
        db.query_row(
            "SELECT email, role, status, activated_at FROM users WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap()
    };
    let ada = row(legacy::ADA);
    assert_eq!(
        (ada.0.as_str(), ada.1.as_str(), ada.2.as_str()),
        ("ada@synthetic.test", "admin", "active")
    );
    assert_eq!(ada.3.as_deref(), Some("2025-12-01T09:00:00Z"));
    assert_eq!(row(legacy::BORA).2, "disabled");
    let tuna = row(legacy::TUNA);
    assert_eq!(tuna.0, "partner-leg-partner-tuna@placeholder.invalid");
    assert_eq!((tuna.1.as_str(), tuna.2.as_str()), ("partner", "invited"));
    assert_eq!(tuna.3, None);
    assert_eq!(row(legacy::ARDA).2, "disabled");
    assert_eq!(
        text(&db, "SELECT name FROM users WHERE id=?1", legacy::TUNA).unwrap(),
        "Tuna Partner"
    );
    assert_eq!(
        text(&db, "SELECT name FROM clients WHERE id=?1", legacy::VEGA).unwrap(),
        "Vega Ltd"
    );
    assert_eq!(
        text(&db, "SELECT name FROM clients WHERE id=?1", legacy::ORION).unwrap(),
        "Orion SRL"
    );
    assert_eq!(
        text(
            &db,
            "SELECT archived_at FROM clients WHERE id=?1",
            legacy::ORION
        )
        .as_deref(),
        Some("2025-12-01T09:00:00Z")
    );
    assert_eq!(
        text(
            &db,
            "SELECT archived_at FROM clients WHERE id=?1",
            legacy::VEGA
        ),
        None
    );
    let md = report(&data);
    let placeholders = section(&md, "Placeholder emails");
    assert!(
        placeholders.contains("Tuna Partner") && placeholders.contains("Arda Partner"),
        "{placeholders}"
    );
    let contacts = section(&md, "Client contacts");
    assert!(
        contacts.contains("Mia Contact")
            && contacts.contains("mia@synthetic.test")
            && contacts.contains("Ion Contact")
    );
}
