//! Legacy import (spec §12): mapping, guards and the zero-difference report.
#![allow(clippy::type_complexity)]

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
    assert_eq!(
        instant_ms("2026-03-04T05:06:07.1Z"),
        "2026-03-04T05:06:07.100Z"
    );
    assert_eq!(
        instant_ms("2026-03-04T05:06:07Z"),
        "2026-03-04T05:06:07.000Z"
    );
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

#[test]
fn money_maps_with_legacy_order() {
    let (_dir, data, _s, db) = imported();
    let svc = |id: &str| -> (String, String, Option<String>) {
        db.query_row(
            "SELECT name, status, generated_through FROM services WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
    };
    assert_eq!(
        svc(legacy::AG_PROP),
        (
            "Ads management".into(),
            "active".into(),
            Some("2026-03".into())
        )
    );
    assert_eq!(svc(legacy::AG_CONTRACT).1, "paused");
    assert_eq!(svc(legacy::AG_CONTRACT).2.as_deref(), Some("2026-02"));
    assert_eq!(svc(legacy::AG_SOLO).1, "ended");
    assert_eq!(svc(legacy::AG_ONCE).2.as_deref(), Some("2026-02"));
    // Not billed in legacy: the generator must still bill it on its start date.
    assert_eq!(svc(legacy::AG_ONCE_NEW).2, None);
    let terms: Vec<(String, i64, String, Option<String>, i64)> = db
        .prepare("SELECT effective_from, amount, currency, partner_id, partner_share FROM service_terms WHERE service_id=?1 ORDER BY effective_from")
        .unwrap()
        .query_map([legacy::AG_PROP], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let tuna = Some(legacy::TUNA.to_owned());
    assert_eq!(
        terms,
        vec![
            (
                "2026-01-01".into(),
                70000,
                "EUR".into(),
                tuna.clone(),
                50000
            ),
            (
                "2026-03-01".into(),
                80000,
                "EUR".into(),
                tuna.clone(),
                50000
            )
        ]
    );

    assert_eq!(
        count(&db, "SELECT count(*) FROM charges"),
        legacy::COLLECTIONS as i64
    );
    let charge = |id: &str| -> (
        Option<String>,
        Option<String>,
        String,
        Option<String>,
        i64,
        Option<String>,
    ) {
        db.query_row(
            "SELECT service_id, period, due_date, partner_id, partner_share, cancelled_at FROM charges WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .unwrap()
    };
    let p2 = charge(legacy::K_P2);
    assert_eq!(
        (p2.0.as_deref(), p2.1.as_deref(), p2.2.as_str()),
        (Some(legacy::AG_PROP), Some("2026-02"), "2026-02-01")
    );
    assert_eq!((p2.3, p2.4), (tuna.clone(), 50000));
    assert_eq!(charge(legacy::K_O).1.as_deref(), Some("2026-02"));
    let m = charge(legacy::K_M);
    assert_eq!((m.0, m.5.as_deref()), (None, Some("2026-02-12T09:00:00Z")));
    assert_eq!(
        charge(legacy::K_S2).5.as_deref(),
        Some("2026-02-01T12:00:00Z")
    );
    assert_eq!(charge(legacy::K_P1).5, None);

    let net = |id: &str| -> i64 {
        db.query_row(
            "SELECT net_paid FROM charge_totals WHERE charge_id=?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(net(legacy::K_I), 10000);
    assert_eq!(net(legacy::K_P3), 40000);
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM payments WHERE created_by IS NOT 'leg-user-ada'"
        ),
        0
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM refunds WHERE reason <> 'Partial refund'"
        ),
        0
    );

    let moves: Vec<(String, String, i64, Option<String>)> = db
        .prepare("SELECT direction, moved_on, amount, note FROM partner_moves WHERE partner_id=?1 ORDER BY moved_on")
        .unwrap()
        .query_map([legacy::TUNA], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let dirs: Vec<(&str, &str, i64)> = moves
        .iter()
        .map(|m| (m.0.as_str(), m.1.as_str(), m.2))
        .collect();
    assert_eq!(
        dirs,
        vec![
            ("roisey_to_partner", "2026-01-10", 50000),
            ("roisey_to_partner", "2026-03-05", 80000),
            ("partner_to_roisey", "2026-03-07", 40000),
            ("partner_to_roisey", "2026-03-20", 15000)
        ]
    );
    assert_eq!(moves[0].3.as_deref(), Some("TR-001"));

    let md = report(&data);
    let catch_up = section(&md, "Catch-up billing on first start");
    assert!(
        catch_up.contains("Vega Ltd · Ads management: 2026-04"),
        "{catch_up}"
    );
    assert!(
        !catch_up.contains("Consulting retainer") && !catch_up.contains("Hosting"),
        "{catch_up}"
    );
    assert!(section(&md, "Unknown collector").contains("Ads management 2026-02"));
    assert!(section(&md, "Due date filled").contains("Ads management 2026-02"));
}

#[test]
fn expenses_map() {
    let (_dir, data, _s, db) = imported();
    let row = |id: &str| -> (i64, String, Option<String>, Option<String>) {
        db.query_row(
            "SELECT paid, category, note, client_id FROM expenses WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap()
    };
    let paid = row("leg-exp-paid");
    assert_eq!(
        paid,
        (
            1,
            "Software".into(),
            Some("ToolCo · Yearly seat".into()),
            Some(legacy::VEGA.into())
        )
    );
    assert_eq!(row("leg-exp-unpaid"), (0, "Office".into(), None, None));
    assert_eq!(row("leg-exp-partial").0, 0);
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM expenses WHERE id='leg-exp-cancel'"
        ),
        0
    );
    assert_eq!(count(&db, "SELECT count(*) FROM expenses"), 3);
    let md = report(&data);
    assert!(section(&md, "Expenses not fully paid").contains("Chairs"));
    assert!(section(&md, "Cancelled expenses").contains("Unused plugin"));
}

#[test]
fn requests_map() {
    let (_dir, data, _s, db) = imported();
    let req = |id: &str| -> (i64, String, String, String) {
        db.query_row(
            "SELECT number, status, type, priority FROM requests WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap()
    };
    assert_eq!(
        req(legacy::R3),
        (1000, "cancelled".into(), "question".into(), "urgent".into())
    );
    assert_eq!(
        req(legacy::R1),
        (1001, "done".into(), "change".into(), "urgent".into())
    );
    assert_eq!(
        req(legacy::R2),
        (1002, "new".into(), "bug".into(), "normal".into())
    );
    let items: Vec<(String, String, String, Option<String>, String)> = db
        .prepare("SELECT id, kind, body, delivery_result, created_at FROM request_items WHERE request_id=?1 ORDER BY created_at")
        .unwrap()
        .query_map([legacy::R1], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let shape: Vec<(&str, &str, Option<&str>)> = items
        .iter()
        .map(|i| (i.1.as_str(), i.2.as_str(), i.3.as_deref()))
        .collect();
    assert_eq!(
        shape,
        vec![
            (
                "message",
                "Banner refresh: details\nhttps://example.test/brief",
                None
            ),
            ("system", r#"{"e":"status","s":"review"}"#, None),
            ("message", "Need the logo files", None),
            ("system", r#"{"e":"status","s":"working"}"#, None),
            (
                "delivery",
                "First banner set\nChecked on mobile",
                Some("revision")
            ),
            ("system", r#"{"e":"revision"}"#, None),
            ("message", "Colors are off", None),
            (
                "delivery",
                "Second banner set\nhttps://example.test/v2",
                Some("approved")
            ),
            ("system", r#"{"e":"approved","u":"Ada Admin"}"#, None),
        ]
    );
    // Strictly increasing timestamps keep the order stable.
    assert!(items.windows(2).all(|w| w[0].4 < w[1].4));
    assert_eq!(items[0].4, "2026-02-01T10:00:00.000Z");
    let r3: Vec<String> = db
        .prepare("SELECT body FROM request_items WHERE request_id=?1 ORDER BY created_at")
        .unwrap()
        .query_map([legacy::R3], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        r3,
        vec![
            "Phone support: details",
            r#"{"e":"status","s":"cancelled"}"#,
            "Out of scope"
        ]
    );

    let file = |id: &str| -> (String, Option<String>) {
        db.query_row(
            "SELECT sha256, request_item_id FROM files WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    };
    let png = file(legacy::EV_PNG);
    assert_eq!(png, (legacy::sha(legacy::PNG), Some(items[0].0.clone())));
    assert_eq!(file(legacy::EV_PDF).1, Some(items[7].0.clone()));
    assert_eq!(file(legacy::EV_JPG).1, None);
    for bytes in [legacy::PNG, legacy::PDF, legacy::JPG] {
        let path = roisey_else::files::path_of(&data, &legacy::sha(bytes));
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}

fn files_under(dir: &std::path::Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .map(|e| e.unwrap().path())
        .map(|p| if p.is_dir() { files_under(&p) } else { 1 })
        .sum()
}

#[test]
fn bad_evidence_sha_rolls_back_everything() {
    let (dir, src) = fixture();
    let c = legacy::legacy_conn(&src);
    let triggers: Vec<String> = c
        .prepare(
            "SELECT name FROM sqlite_master WHERE type='trigger' AND tbl_name='request_evidence'",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for t in triggers {
        c.execute_batch(&format!("DROP TRIGGER {t}")).unwrap();
    }
    c.execute(
        "UPDATE request_evidence SET sha256 = ?1 WHERE id = ?2",
        rusqlite::params!["0".repeat(64), legacy::EV_JPG],
    )
    .unwrap();
    let data = dir.path().join("data");
    let err = import::run(&src, &data, TZ).unwrap_err();
    assert!(matches!(err, ImportError::Invariant(_)), "{err}");
    let db = Connection::open(data.join("else.db")).unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM users"), 0);
    assert_eq!(files_under(&data.join("files")), 0);
}

#[test]
fn work_maps() {
    let (_dir, data, _s, db) = imported();
    let task = |id: &str| -> (
        String,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
    ) {
        db.query_row(
            "SELECT assignee_id, due_date, done_at, group_name, request_id, client_id FROM tasks WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .unwrap()
    };
    assert_eq!(
        task(legacy::T_DONE).2.as_deref(),
        Some("2026-02-10T09:00:00Z")
    );
    let open = task(legacy::T_OPEN);
    assert_eq!(
        (open.1.as_deref(), open.2, open.3.as_str()),
        (Some("2026-03-02"), None, "")
    );
    assert_eq!(open.5.as_deref(), Some(legacy::VEGA));
    assert_eq!(
        count(&db, "SELECT count(*) FROM tasks WHERE id='leg-task-cancel'"),
        0
    );
    assert_eq!(task(legacy::T_UNASSIGNED).0, legacy::ADA);
    assert_eq!(task(legacy::T_LINKED).3, "Spring launch");
    assert_eq!(task(legacy::T_REQ).4.as_deref(), Some(legacy::R1));

    let rem = |id: &str| -> Option<(String, String, Option<String>, Option<String>)> {
        db.query_row(
            "SELECT text, at, done_at, fired_at FROM reminders WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok()
    };
    let past = rem("leg-rem-past").unwrap();
    assert_eq!(
        (past.0.as_str(), past.1.as_str()),
        ("Call the printer", "2026-01-05T09:00:00Z")
    );
    assert!(past.3.is_some());
    assert_eq!(rem("leg-rem-future").unwrap().3, None);
    assert_eq!(
        rem("leg-rem-done").unwrap().2.as_deref(),
        Some("2026-01-06T10:00:00Z")
    );
    assert!(rem("leg-rem-dismissed").is_none());

    let rt = |id: &str| -> Option<(String, String, i64, Option<i64>, Option<i64>, String, i64)> {
        db.query_row(
            "SELECT title, freq, interval, weekday, monthday, next_date, active FROM recurring_tasks WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .ok()
    };
    assert_eq!(
        rt("leg-rt-weekly").unwrap(),
        (
            "Weekly client report".into(),
            "weekly".into(),
            2,
            Some(3),
            None,
            "2026-03-11".into(),
            1
        )
    );
    assert_eq!(
        rt("leg-rt-monthly").unwrap(),
        (
            "Monthly backup check".into(),
            "monthly".into(),
            1,
            None,
            Some(15),
            "2026-04-15".into(),
            0
        )
    );
    assert!(rt("leg-rt-cancel").is_none());

    let md = report(&data);
    assert!(section(&md, "Assignee filled").contains("Find a printer"));
    let skipped = section(&md, "Skipped");
    for title in [
        "Task \"Old idea\"",
        "Reminder \"Old note\"",
        "Recurring task \"Daily standup\": cancelled",
    ] {
        assert!(skipped.contains(title), "{title} missing from {skipped}");
    }
}

#[test]
fn synthetic_import_reconciles_to_zero() {
    let (_dir, data, summary, db) = imported();
    let md = report(&data);
    assert_eq!(summary.differences, 0, "{md}");
    assert!(md.contains("**Result: clean.**"));
    let exceptions = section(&md, "Partner exceptions");
    assert!(
        exceptions.contains("| contractual |") && exceptions.contains("| unknown collector |"),
        "{exceptions}"
    );
    assert!(
        exceptions.contains("Consulting retainer 2026-02")
            && exceptions.contains("Ads management 2026-02")
    );
    assert!(section(&md, "Expense exceptions").contains("Chairs"));
    assert_eq!(
        count(&db, "SELECT count(*) FROM import_log WHERE ok = 0"),
        0
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM import_log WHERE section = 'Charges'"
        ),
        legacy::COLLECTIONS as i64
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM import_log WHERE section = 'Partners'"
        ),
        1
    );
    // Tuna's EUR balance: legacy 314.29 plus the listed exceptions (300.00 − 240.00).
    let partners = section(&md, "Check: Partners");
    assert!(
        partners.contains("| 374.29 EUR | 374.29 EUR | ok |"),
        "{partners}"
    );
    assert_eq!(
        count(&db, "SELECT count(*) FROM audit WHERE action = 'import'"),
        1
    );
}

#[test]
fn tampered_paid_minor_is_a_difference() {
    let (dir, src) = fixture();
    let c = legacy::legacy_conn(&src);
    c.execute_batch("DROP TRIGGER collections_ledger").unwrap();
    c.execute(
        "UPDATE collections SET paid_minor = paid_minor - 1 WHERE id = ?1",
        [legacy::K_S1],
    )
    .unwrap();
    drop(c);
    let data = dir.path().join("data");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_else"))
        .args([
            "import",
            "--from",
            src.to_str().unwrap(),
            "--data",
            data.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let md = report(&data);
    let diffs = section(&md, "Differences");
    assert!(diffs.contains("Hosting 2026-01"), "{diffs}");
}

#[test]
fn cli_end_to_end() {
    let (dir, src) = fixture();
    let data = dir.path().join("data");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_else"))
        .args([
            "import",
            "--from",
            src.to_str().unwrap(),
            "--data",
            data.to_str().unwrap(),
        ])
        .env("APP_TIMEZONE", "Europe/Istanbul")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("differences: 0") && stdout.contains("imported: charges 9"),
        "{stdout}"
    );
    for name in ["Vega", "Orion", "Tuna", "Ada", "Chairs", "Banner"] {
        assert!(!stdout.contains(name), "stdout leaks {name}: {stdout}");
    }
    assert!(data.join("import-report.md").is_file());

    // The charge generator treats every imported period as handled: nothing new up to March.
    let mut c = Connection::open(data.join("else.db")).unwrap();
    let tx = c.transaction().unwrap();
    let march = chrono::NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
    assert_eq!(
        roisey_else::domain::charges::generate(&tx, march).unwrap(),
        0
    );
    // April is new for the active Ads management service only.
    let april = chrono::NaiveDate::from_ymd_opt(2026, 4, 2).unwrap();
    assert_eq!(
        roisey_else::domain::charges::generate(&tx, april).unwrap(),
        1
    );
    // The unbilled one-time service bills on its start date.
    let start = chrono::NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
    roisey_else::domain::charges::generate(&tx, start).unwrap();
    let once: i64 = tx
        .query_row(
            "SELECT count(*) FROM charges WHERE service_id = ?1",
            [legacy::AG_ONCE_NEW],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(once, 1);
}

#[test]
fn refuses_source_with_hot_journal() {
    let (dir, src) = fixture();
    std::fs::write(dir.path().join("legacy.db-journal"), [0u8]).unwrap();
    let err = import::run(&src, &dir.path().join("data"), TZ).unwrap_err();
    assert!(matches!(err, ImportError::SourceHasJournal), "{err}");
}

#[test]
fn source_path_with_uri_characters_opens_read_only() {
    let dir = TempDir::new().unwrap();
    let odd = dir.path().join("a#b?c%d");
    std::fs::create_dir(&odd).unwrap();
    let src = odd.join("legacy.db");
    build_legacy(&src);
    let before = file_sha(&src);
    let summary = import::run(&src, &dir.path().join("data"), TZ).unwrap();
    assert_eq!(summary.differences, 0);
    assert_eq!(file_sha(&src), before);
}

#[test]
fn invariant_errors_carry_no_amounts() {
    let (dir, src) = fixture();
    let c = legacy::legacy_conn(&src);
    // A billed collection larger than its terms would give a negative partner share.
    for t in [
        "period_terms_match",
        "collections_amount",
        "period_collection_locked",
    ] {
        c.execute_batch(&format!("DROP TRIGGER {t}")).unwrap();
    }
    c.execute(
        "UPDATE collections SET amount_minor = 12345 WHERE id = ?1",
        [legacy::K_O],
    )
    .unwrap();
    drop(c);
    let err = import::run(&src, &dir.path().join("data"), TZ)
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("invariant:"), "{err}");
    assert!(!err.contains("12345") && !err.contains("287655"), "{err}");
}
