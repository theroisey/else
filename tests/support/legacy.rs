//! A synthetic legacy database for the import tests (spec §12.1, §13).
//!
//! The schema is the final legacy DDL in `tests/fixtures/legacy-schema.sql`. Every row
//! below is invented: no customer data. Ids are readable so test failures point at the
//! case. Amounts are minor units.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use std::path::Path;

use rusqlite::functions::{Aggregate, Context, FunctionFlags};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};

const SCHEMA: &str = include_str!("../fixtures/legacy-schema.sql");

pub const ADA: &str = "leg-user-ada";
pub const BORA: &str = "leg-user-bora";
pub const TUNA: &str = "leg-partner-tuna";
pub const ARDA: &str = "leg-partner-arda";
pub const VEGA: &str = "leg-client-vega";
pub const ORION: &str = "leg-client-orion";

pub const AG_PROP: &str = "leg-ag-prop";
pub const AG_CONTRACT: &str = "leg-ag-contract";
pub const AG_SOLO: &str = "leg-ag-solo";
pub const AG_ONCE: &str = "leg-ag-once";
/// One-time agreement not billed yet: legacy turns a billed one `expired`.
pub const AG_ONCE_NEW: &str = "leg-ag-once-new";

/// Collections. `K_P*` belong to `AG_PROP`, `K_C` to `AG_CONTRACT`, `K_S*` to `AG_SOLO`,
/// `K_O` to `AG_ONCE`; `K_M` and `K_I` are manual.
pub const K_P1: &str = "leg-col-p1";
pub const K_P2: &str = "leg-col-p2";
pub const K_P3: &str = "leg-col-p3";
pub const K_C: &str = "leg-col-c";
pub const K_S1: &str = "leg-col-s1";
pub const K_S2: &str = "leg-col-s2";
pub const K_O: &str = "leg-col-o";
pub const K_M: &str = "leg-col-m";
pub const K_I: &str = "leg-col-i";
pub const COLLECTIONS: usize = 9;

pub const T_DONE: &str = "leg-task-done";
pub const T_OPEN: &str = "leg-task-open";
pub const T_CANCEL: &str = "leg-task-cancel";
pub const T_UNASSIGNED: &str = "leg-task-unassigned";
pub const T_LINKED: &str = "leg-task-linked";
pub const T_REQ: &str = "leg-task-req";

pub const R1: &str = "leg-req-approved";
pub const R2: &str = "leg-req-new";
pub const R3: &str = "leg-req-rejected";
pub const D1: &str = "leg-delivery-1";
pub const D2: &str = "leg-delivery-2";
pub const EV_PNG: &str = "leg-ev-png";
pub const EV_PDF: &str = "leg-ev-pdf";
pub const EV_JPG: &str = "leg-ev-jpg";

pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsynthetic-png";
pub const PDF: &[u8] = b"%PDF-1.4 synthetic";
pub const JPG: &[u8] = b"\xff\xd8\xff\xe0synthetic-jpg";

/// Legacy instant format: UTC with six fractional digits.
pub fn ts(date: &str, hm: &str) -> String {
    format!("{date}T{hm}:00.000000Z")
}

pub fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

const HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Legacy `exact_sum`: an exact integer sum as text, NULL over no rows.
struct ExactSum;

impl Aggregate<Option<i128>, Option<String>> for ExactSum {
    fn init(&self, _: &mut Context<'_>) -> rusqlite::Result<Option<i128>> {
        Ok(None)
    }
    fn step(&self, ctx: &mut Context<'_>, acc: &mut Option<i128>) -> rusqlite::Result<()> {
        let v: i64 = ctx.get(0)?;
        *acc = Some(acc.unwrap_or(0) + i128::from(v));
        Ok(())
    }
    fn finalize(
        &self,
        _: &mut Context<'_>,
        acc: Option<Option<i128>>,
    ) -> rusqlite::Result<Option<String>> {
        Ok(acc.flatten().map(|v| v.to_string()))
    }
}

/// Opens a legacy file read-write with the legacy custom SQL functions: the two
/// validators as stubs, `exact_sum` for real (the ledger triggers depend on it).
pub fn legacy_conn(path: &Path) -> Connection {
    let c = Connection::open(path).unwrap();
    for name in ["audit_payload_valid", "integration_account_valid"] {
        c.create_scalar_function(name, -1, FunctionFlags::SQLITE_DETERMINISTIC, |_| Ok(1))
            .unwrap();
    }
    c.create_aggregate_function(
        "exact_sum",
        1,
        FunctionFlags::SQLITE_DETERMINISTIC,
        ExactSum,
    )
    .unwrap();
    c
}

/// Builds the synthetic legacy database at `path`.
pub fn build_legacy(path: &Path) {
    let c = legacy_conn(path);
    c.execute_batch(SCHEMA).unwrap();
    c.execute_batch("PRAGMA foreign_keys = ON; BEGIN;").unwrap();
    c.execute_batch(
        "INSERT INTO billing_currencies VALUES ('EUR',2),('GBP',2),('JPY',0),('KWD',3),('TRY',2),('USD',2);",
    )
    .unwrap();
    people(&c);
    money(&c);
    expenses(&c);
    work(&c);
    requests(&c);
    c.execute_batch("COMMIT; PRAGMA journal_mode = DELETE;")
        .unwrap();
}

fn people(c: &Connection) {
    let t = ts("2025-12-01", "09:00");
    c.execute(
        "INSERT INTO users(id,email,display_name,password_hash,status,bootstrap_admin,created_at,updated_at)
         VALUES (?1,' Ada@Synthetic.Test ','Ada Admin','x','active',1,?3,?3),
                (?2,'bora@synthetic.test','Bora Off','x','disabled',0,?3,?3)",
        params![ADA, BORA, t],
    )
    .unwrap();
    c.execute(
        "INSERT INTO commercial_partners(id,name,created_by,created_at,archived_at)
         VALUES (?1,'Tuna Partner',?3,?4,NULL),(?2,'Arda Partner',?3,?4,?4)",
        params![TUNA, ARDA, ADA, t],
    )
    .unwrap();
    for id in [VEGA, ORION] {
        c.execute("INSERT INTO client_scopes(id) VALUES (?1)", [id])
            .unwrap();
    }
    c.execute(
        "INSERT INTO clients(id,name,legal_name,created_at,updated_at,archived_at)
         VALUES (?1,'Vega','Vega Ltd',?3,?3,NULL),(?2,'Orion SRL','',?3,?3,?3)",
        params![VEGA, ORION, t],
    )
    .unwrap();
    c.execute(
        "INSERT INTO client_contacts(client_id,position,name,email,phone)
         VALUES (?1,0,'Mia Contact','mia@synthetic.test','+40 700 000 000'),(?2,0,'Ion Contact','','')",
        params![VEGA, ORION],
    )
    .unwrap();
}

fn agreement(
    c: &Connection,
    id: &str,
    client: &str,
    title: &str,
    kind: &str,
    freq: &str,
    start: &str,
    end: Option<&str>,
    anchor: i64,
    next: &str,
    status: &str,
) {
    c.execute(
        "INSERT INTO service_agreements(id,client_id,created_by,managed_by,title,service_type,frequency,
           start_date,end_date,due_offset_days,timezone,anchor_day,next_date,status,command_id,command_hash,
           created_at,updated_at)
         VALUES (?1,?2,?3,?3,?4,?5,?6,?7,?8,0,'Europe/Istanbul',?9,?10,?11,?1,?12,?13,?13)",
        params![id, client, ADA, title, kind, freq, start, end, anchor, next, status, HASH, ts(start, "08:00")],
    )
    .unwrap();
}

fn version(
    c: &Connection,
    id: &str,
    ag: &str,
    client: &str,
    n: i64,
    amount: i64,
    cur: &str,
    roise: i64,
    partner: Option<&str>,
    collector: &str,
    policy: &str,
    from: &str,
) {
    c.execute(
        "INSERT INTO agreement_versions(id,agreement_id,client_id,number,amount_minor,currency,roise_share_minor,
           partner_id,collector,allocation_policy,effective_from,created_by,created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
        params![id, ag, client, n, amount, cur, roise, partner, collector, policy, from, ADA, ts(from, "08:00")],
    )
    .unwrap();
}

fn collection(
    c: &Connection,
    id: &str,
    client: &str,
    desc: &str,
    amount: i64,
    cur: &str,
    due: Option<&str>,
    cancelled: Option<&str>,
    created: &str,
) {
    let exp = if cur == "JPY" { 0 } else { 2 };
    c.execute(
        "INSERT INTO collections(id,client_id,created_by,description,amount_minor,currency,currency_exponent,
           due_date,cancelled_at,revision,created_at,updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,1,?10,?10)",
        params![id, client, ADA, desc, amount, cur, exp, due, cancelled, ts(created, "08:00")],
    )
    .unwrap();
}

fn period(
    c: &Connection,
    id: &str,
    ag: &str,
    client: &str,
    ver: &str,
    col: &str,
    cur: &str,
    key: &str,
    billing: &str,
    voided: bool,
) {
    let (at, by, why) = if voided {
        (Some(ts(billing, "12:00")), Some(ADA), "Billed by mistake")
    } else {
        (None, None, "")
    };
    c.execute(
        "INSERT INTO billing_periods(id,agreement_id,client_id,version_id,collection_id,currency,period_key,
           billing_date,created_by,created_at,voided_at,voided_by,void_reason)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
        params![id, ag, client, ver, col, cur, key, billing, ADA, ts(billing, "08:00"), at, by, why],
    )
    .unwrap();
}

fn next_rev(c: &Connection, col: &str) -> i64 {
    c.query_row("SELECT revision FROM collections WHERE id=?1", [col], |r| {
        r.get(0)
    })
    .unwrap()
}

/// A payment; the legacy `payments_apply` trigger raises `paid_minor`.
fn pay(
    c: &Connection,
    id: &str,
    col: &str,
    client: &str,
    cur: &str,
    amount: i64,
    on: &str,
    collector: Option<&str>,
    partner: Option<&str>,
) {
    let rev = next_rev(c, col);
    c.execute(
        "INSERT INTO payments(id,collection_id,client_id,currency,recorded_by,amount_minor,paid_on,method,
           command_id,expected_revision,collection_revision,recorded_at,collector,partner_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,'bank_transfer',?1,?8,?9,?10,?11,?12)",
        params![id, col, client, cur, ADA, amount, on, rev, rev + 1, ts(on, "11:00"), collector, partner],
    )
    .unwrap();
    c.execute(
        "UPDATE collections SET revision=?2 WHERE id=?1",
        params![col, rev + 1],
    )
    .unwrap();
}

/// A reversal; the legacy `reversals_apply` trigger lowers `paid_minor`.
fn reverse(
    c: &Connection,
    id: &str,
    payment: &str,
    col: &str,
    client: &str,
    cur: &str,
    amount: i64,
    on: &str,
) {
    let rev = next_rev(c, col);
    c.execute(
        "INSERT INTO payment_reversals(id,payment_id,collection_id,client_id,currency,recorded_by,amount_minor,
           reversed_on,reason,command_id,expected_revision,collection_revision,recorded_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,'Partial refund',?1,?9,?10,?11)",
        params![id, payment, col, client, cur, ADA, amount, on, rev, rev + 1, ts(on, "12:00")],
    )
    .unwrap();
    c.execute(
        "UPDATE collections SET revision=?2 WHERE id=?1",
        params![col, rev + 1],
    )
    .unwrap();
}

fn settle(
    c: &Connection,
    id: &str,
    period: &str,
    client: &str,
    dir: &str,
    amount: i64,
    on: &str,
    reference: &str,
) {
    c.execute(
        "INSERT INTO internal_settlements(id,period_id,client_id,currency,direction,amount_minor,settled_on,
           reference,note,recorded_by,command_id,command_hash,recorded_at)
         VALUES (?1,?2,?3,'EUR',?4,?5,?6,?7,'',?8,?1,?9,?10)",
        params![id, period, client, dir, amount, on, reference, ADA, HASH, ts(on, "13:00")],
    )
    .unwrap();
}

fn money(c: &Connection) {
    // Ads management: EUR, partner Tuna, proportional, price change in March.
    agreement(
        c,
        AG_PROP,
        VEGA,
        "Ads management",
        "advertising_consulting",
        "monthly",
        "2026-01-01",
        None,
        1,
        "2026-04-01",
        "active",
    );
    version(
        c,
        "leg-v1",
        AG_PROP,
        VEGA,
        1,
        70000,
        "EUR",
        20000,
        Some(TUNA),
        "roise",
        "proportional",
        "2026-01-01",
    );
    version(
        c,
        "leg-v2",
        AG_PROP,
        VEGA,
        2,
        80000,
        "EUR",
        30000,
        Some(TUNA),
        "partner",
        "proportional",
        "2026-03-01",
    );
    collection(
        c,
        K_P1,
        VEGA,
        "Ads management 2026-01",
        70000,
        "EUR",
        Some("2026-01-01"),
        None,
        "2026-01-01",
    );
    period(
        c,
        "leg-bp-p1",
        AG_PROP,
        VEGA,
        "leg-v1",
        K_P1,
        "EUR",
        "2026-01",
        "2026-01-01",
        false,
    );
    collection(
        c,
        K_P2,
        VEGA,
        "Ads management 2026-02",
        70000,
        "EUR",
        None,
        None,
        "2026-02-01",
    );
    period(
        c,
        "leg-bp-p2",
        AG_PROP,
        VEGA,
        "leg-v1",
        K_P2,
        "EUR",
        "2026-02",
        "2026-02-01",
        false,
    );
    collection(
        c,
        K_P3,
        VEGA,
        "Ads management 2026-03",
        80000,
        "EUR",
        Some("2026-03-01"),
        None,
        "2026-03-01",
    );
    period(
        c,
        "leg-bp-p3",
        AG_PROP,
        VEGA,
        "leg-v2",
        K_P3,
        "EUR",
        "2026-03",
        "2026-03-01",
        false,
    );
    // P1: Roisey collects everything and pays the partner their 50000.
    pay(
        c,
        "leg-pay-p1",
        K_P1,
        VEGA,
        "EUR",
        70000,
        "2026-01-05",
        Some("roise"),
        None,
    );
    settle(
        c,
        "leg-set-p1",
        "leg-bp-p1",
        VEGA,
        "roise_to_partner",
        50000,
        "2026-01-10",
        "TR-001",
    );
    // P2: a payment whose collector nobody recorded. Legacy rows from before the
    // collector column exist; today's trigger refuses them, so it steps aside here.
    let trigger: String = c
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name='commercial_payment_collector'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    c.execute_batch("DROP TRIGGER commercial_payment_collector")
        .unwrap();
    pay(
        c,
        "leg-pay-p2",
        K_P2,
        VEGA,
        "EUR",
        30000,
        "2026-02-05",
        None,
        None,
    );
    c.execute_batch(&trigger).unwrap();
    // P3: the partner collects, half is refunded, the partner settles Roisey's part.
    pay(
        c,
        "leg-pay-p3",
        K_P3,
        VEGA,
        "EUR",
        80000,
        "2026-03-05",
        Some("partner"),
        Some(TUNA),
    );
    reverse(
        c,
        "leg-rev-p3",
        "leg-pay-p3",
        K_P3,
        VEGA,
        "EUR",
        40000,
        "2026-03-07",
    );
    settle(
        c,
        "leg-set-p3",
        "leg-bp-p3",
        VEGA,
        "partner_to_roise",
        15000,
        "2026-03-20",
        "",
    );

    // Consulting retainer: contractual allocation, partially paid to Roisey.
    agreement(
        c,
        AG_CONTRACT,
        VEGA,
        "Consulting retainer",
        "advertising_consulting",
        "monthly",
        "2026-02-01",
        None,
        1,
        "2026-03-01",
        "paused",
    );
    version(
        c,
        "leg-v3",
        AG_CONTRACT,
        VEGA,
        1,
        50000,
        "EUR",
        10000,
        Some(TUNA),
        "roise",
        "contractual",
        "2026-02-01",
    );
    collection(
        c,
        K_C,
        VEGA,
        "Consulting retainer 2026-02",
        50000,
        "EUR",
        Some("2026-02-01"),
        None,
        "2026-02-01",
    );
    period(
        c,
        "leg-bp-c",
        AG_CONTRACT,
        VEGA,
        "leg-v3",
        K_C,
        "EUR",
        "2026-02",
        "2026-02-01",
        false,
    );
    pay(
        c,
        "leg-pay-c",
        K_C,
        VEGA,
        "EUR",
        20000,
        "2026-02-10",
        Some("roise"),
        None,
    );

    // Hosting: USD, no partner, cancelled after one paid month and one voided month.
    agreement(
        c,
        AG_SOLO,
        ORION,
        "Hosting",
        "software_maintenance",
        "monthly",
        "2026-01-01",
        Some("2026-02-28"),
        1,
        "2026-03-01",
        "cancelled",
    );
    version(
        c,
        "leg-v4",
        AG_SOLO,
        ORION,
        1,
        100000,
        "USD",
        100000,
        None,
        "roise",
        "proportional",
        "2026-01-01",
    );
    collection(
        c,
        K_S1,
        ORION,
        "Hosting 2026-01",
        100000,
        "USD",
        Some("2026-01-01"),
        None,
        "2026-01-01",
    );
    period(
        c,
        "leg-bp-s1",
        AG_SOLO,
        ORION,
        "leg-v4",
        K_S1,
        "USD",
        "2026-01",
        "2026-01-01",
        false,
    );
    pay(
        c,
        "leg-pay-s1",
        K_S1,
        ORION,
        "USD",
        60000,
        "2026-01-15",
        Some("roise"),
        None,
    );
    collection(
        c,
        K_S2,
        ORION,
        "Hosting 2026-02",
        100000,
        "USD",
        Some("2026-02-01"),
        None,
        "2026-02-01",
    );
    period(
        c,
        "leg-bp-s2",
        AG_SOLO,
        ORION,
        "leg-v4",
        K_S2,
        "USD",
        "2026-02",
        "2026-02-01",
        true,
    );

    // Website build: one-time, TRY, unpaid.
    agreement(
        c,
        AG_ONCE,
        VEGA,
        "Website build",
        "software_development",
        "once",
        "2026-02-15",
        None,
        15,
        "2026-02-15",
        "expired",
    );
    version(
        c,
        "leg-v5",
        AG_ONCE,
        VEGA,
        1,
        300000,
        "TRY",
        300000,
        None,
        "roise",
        "proportional",
        "2026-02-15",
    );
    collection(
        c,
        K_O,
        VEGA,
        "Website build",
        300000,
        "TRY",
        Some("2026-03-01"),
        None,
        "2026-02-15",
    );
    period(
        c,
        "leg-bp-o",
        AG_ONCE,
        VEGA,
        "leg-v5",
        K_O,
        "TRY",
        "2026-02-15",
        "2026-02-15",
        false,
    );

    // Logo package: one-time, still active, so not billed yet.
    agreement(
        c,
        AG_ONCE_NEW,
        VEGA,
        "Logo package",
        "other",
        "once",
        "2027-01-05",
        None,
        5,
        "2027-01-05",
        "active",
    );
    version(
        c,
        "leg-v6",
        AG_ONCE_NEW,
        VEGA,
        1,
        50000,
        "TRY",
        50000,
        None,
        "roise",
        "proportional",
        "2027-01-05",
    );

    // Manual collections: one cancelled, one with an interleaved refund.
    collection(
        c,
        K_M,
        ORION,
        "Extra design work",
        25000,
        "EUR",
        Some("2026-02-10"),
        Some(&ts("2026-02-12", "09:00")),
        "2026-02-01",
    );
    collection(
        c,
        K_I,
        VEGA,
        "Logo rework",
        10000,
        "EUR",
        Some("2026-01-20"),
        None,
        "2026-01-02",
    );
    pay(
        c,
        "leg-pay-i1",
        K_I,
        VEGA,
        "EUR",
        10000,
        "2026-01-21",
        Some("roise"),
        None,
    );
    reverse(
        c,
        "leg-rev-i1",
        "leg-pay-i1",
        K_I,
        VEGA,
        "EUR",
        4000,
        "2026-01-22",
    );
    pay(
        c,
        "leg-pay-i2",
        K_I,
        VEGA,
        "EUR",
        4000,
        "2026-01-25",
        Some("roise"),
        None,
    );
}

fn expenses(c: &Connection) {
    c.execute(
        "INSERT INTO expense_categories(id,name,created_by,created_at)
         VALUES ('leg-cat-soft','Software',?1,?2),('leg-cat-office','Office',?1,?2)",
        params![ADA, ts("2025-12-01", "09:00")],
    )
    .unwrap();
    let rows: [(
        &str,
        Option<&str>,
        &str,
        &str,
        &str,
        &str,
        &str,
        i64,
        i64,
        Option<String>,
    ); 4] = [
        (
            "leg-exp-paid",
            Some(VEGA),
            "leg-cat-soft",
            "Design tool",
            "ToolCo",
            "Yearly seat",
            "USD",
            12000,
            12000,
            None,
        ),
        (
            "leg-exp-unpaid",
            None,
            "leg-cat-office",
            "Desk lamp",
            "",
            "",
            "EUR",
            5000,
            0,
            None,
        ),
        (
            "leg-exp-partial",
            None,
            "leg-cat-office",
            "Chairs",
            "SeatCo",
            "",
            "EUR",
            8000,
            3000,
            None,
        ),
        (
            "leg-exp-cancel",
            None,
            "leg-cat-soft",
            "Unused plugin",
            "",
            "",
            "EUR",
            2000,
            0,
            Some(ts("2026-02-03", "09:00")),
        ),
    ];
    for (id, client, cat, title, vendor, desc, cur, amount, paid, cancelled) in rows {
        c.execute(
            "INSERT INTO expenses(id,client_id,category_id,title,vendor,description,currency,amount_minor,paid_minor,
               expense_date,created_by,created_at,command_id,payload_hash,cancelled_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,'2026-02-02',?10,?11,?1,?12,?13)",
            params![id, client, cat, title, vendor, desc, cur, amount, paid, ADA, ts("2026-02-02", "09:00"), HASH, cancelled],
        )
        .unwrap();
    }
}

fn work(c: &Connection) {
    let t = ts("2026-02-01", "09:00");
    c.execute(
        "INSERT INTO plans(id,client_id,created_by,title,status,revision,created_at,updated_at)
         VALUES ('leg-plan',?1,?2,'Spring launch','active',1,?3,?3)",
        params![VEGA, ADA, t],
    )
    .unwrap();
    c.execute(
        "INSERT INTO milestones(id,plan_id,client_id,created_by,title,status,revision,created_at,updated_at)
         VALUES ('leg-ms','leg-plan',?1,?2,'Landing page','planned',1,?3,?3)",
        params![VEGA, ADA, t],
    )
    .unwrap();
    let done = ts("2026-02-10", "09:00");
    let cancelled = ts("2026-02-11", "09:00");
    let due = "2026-03-01T22:30:00.000000Z";
    let rows: [(
        &str,
        Option<&str>,
        &str,
        &str,
        Option<&str>,
        Option<&str>,
        Option<&str>,
    ); 6] = [
        (
            T_DONE,
            Some(ADA),
            "Send invoice",
            "done",
            None,
            Some(&done),
            None,
        ),
        (
            T_OPEN,
            Some(ADA),
            "Prepare report",
            "todo",
            Some(due),
            None,
            None,
        ),
        (
            T_CANCEL,
            Some(ADA),
            "Old idea",
            "cancelled",
            None,
            None,
            Some(&cancelled),
        ),
        (
            T_UNASSIGNED,
            None,
            "Find a printer",
            "backlog",
            None,
            None,
            None,
        ),
        (
            T_LINKED,
            Some(ADA),
            "Build hero section",
            "in_progress",
            None,
            None,
            None,
        ),
        (
            T_REQ,
            Some(ADA),
            "New banner set",
            "in_progress",
            None,
            None,
            None,
        ),
    ];
    for (id, assignee, title, status, due_at, completed, cancelled_at) in rows {
        c.execute(
            "INSERT INTO tasks(id,client_id,created_by,assignee_id,title,status,priority,due_at,completed_at,
               cancelled_at,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,'medium',?7,?8,?9,?10,?10)",
            params![id, VEGA, ADA, assignee, title, status, due_at, completed, cancelled_at, t],
        )
        .unwrap();
    }
    c.execute(
        "INSERT INTO milestone_task_links(id,milestone_id,plan_id,client_id,task_id,linked_at)
         VALUES ('leg-link','leg-ms','leg-plan',?1,?2,?3)",
        params![VEGA, T_LINKED, t],
    )
    .unwrap();

    let reminders: [(&str, &str, &str, Option<String>, Option<String>); 4] = [
        ("leg-rem-past", "Call the printer", "pending", None, None),
        ("leg-rem-future", "Renew domain", "pending", None, None),
        (
            "leg-rem-done",
            "Pay rent",
            "completed",
            Some(ts("2026-01-06", "10:00")),
            None,
        ),
        (
            "leg-rem-dismissed",
            "Old note",
            "dismissed",
            None,
            Some(ts("2026-01-06", "10:00")),
        ),
    ];
    for (id, title, status, completed, dismissed) in reminders {
        let at = if id == "leg-rem-future" {
            ts("2099-01-01", "09:00")
        } else {
            ts("2026-01-05", "09:00")
        };
        c.execute(
            "INSERT INTO reminders(id,client_id,created_by,owner_id,title,status,scheduled_at,scheduled_local,
               timezone,utc_offset_seconds,completed_at,dismissed_at,revision,created_at,updated_at)
             VALUES (?1,?2,?3,?3,?4,?5,?6,'2026-01-05T12:00','Europe/Istanbul',10800,?7,?8,1,?9,?9)",
            params![id, VEGA, ADA, title, status, at, completed, dismissed, t],
        )
        .unwrap();
    }

    // Recurring: weekly (current version 2), paused monthly, cancelled.
    let recurring: [(&str, i64, &str, &str); 3] = [
        ("leg-rt-weekly", 2, "2026-03-11", "active"),
        ("leg-rt-monthly", 1, "2026-04-15", "paused"),
        ("leg-rt-cancel", 1, "2026-03-01", "cancelled"),
    ];
    for (id, current, next, status) in recurring {
        c.execute(
            "INSERT INTO recurring_tasks(id,client_id,created_by,managed_by,current_version,next_date,status,
               command_id,command_hash,created_at,updated_at)
             VALUES (?1,?2,?3,?3,?4,?5,?6,?1,?7,?8,?8)",
            params![id, VEGA, ADA, current, next, status, HASH, t],
        )
        .unwrap();
    }
    let versions: [(&str, &str, i64, &str, &str, &str, i64, i64); 5] = [
        (
            "leg-rtv-w1",
            "leg-rt-weekly",
            1,
            "Weekly report",
            "2026-01-07",
            "weekly",
            1,
            7,
        ),
        (
            "leg-rtv-w2",
            "leg-rt-weekly",
            2,
            "Weekly client report",
            "2026-01-07",
            "weekly",
            2,
            7,
        ),
        (
            "leg-rtv-m1",
            "leg-rt-monthly",
            1,
            "Monthly backup check",
            "2026-01-15",
            "monthly",
            1,
            15,
        ),
        (
            "leg-rtv-c1",
            "leg-rt-cancel",
            1,
            "Daily standup",
            "2026-01-01",
            "daily",
            1,
            1,
        ),
        (
            "leg-rtv-x",
            "leg-rt-cancel",
            2,
            "Daily standup v2",
            "2026-01-01",
            "daily",
            1,
            1,
        ),
    ];
    for (id, template, n, title, start, freq, interval, anchor) in versions {
        c.execute(
            "INSERT INTO recurring_task_versions(id,template_id,client_id,number,title,priority,assignee_id,
               start_date,frequency,interval,anchor_day,due_time,timezone,created_by,created_at)
             VALUES (?1,?2,?3,?4,?5,'medium',?6,?7,?8,?9,?10,'09:00','Europe/Istanbul',?6,?11)",
            params![id, template, VEGA, n, title, ADA, start, freq, interval, anchor, t],
        )
        .unwrap();
    }
}

fn event(
    c: &Connection,
    req: &str,
    seq: i64,
    action: &str,
    status: &str,
    text: &str,
    delivery: Option<&str>,
    at: &str,
) {
    c.execute(
        "INSERT INTO request_events(id,request_id,sequence,actor_id,action,status,text,delivery_id,created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![format!("{req}-ev{seq}"), req, seq, ADA, action, status, text, delivery, at],
    )
    .unwrap();
}

fn evidence(
    c: &Connection,
    id: &str,
    req: Option<&str>,
    delivery: Option<&str>,
    name: &str,
    mime: &str,
    bytes: &[u8],
    at: &str,
) {
    c.execute(
        "INSERT INTO request_evidence(id,client_id,uploaded_by,request_id,delivery_id,filename,mime,size,sha256,
           content,created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![id, VEGA, ADA, req, delivery, name, mime, bytes.len() as i64, sha(bytes), bytes, at],
    )
    .unwrap();
}

fn requests(c: &Connection) {
    let rows: [(
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        Option<&str>,
        Option<&str>,
        i64,
        &str,
    ); 3] = [
        (
            R1,
            "Banner refresh",
            "design",
            "high",
            "https://example.test/brief",
            "approved",
            Some(ADA),
            Some(T_REQ),
            2,
            "2026-02-01",
        ),
        (
            R2,
            "Checkout error",
            "bug",
            "normal",
            "",
            "new",
            None,
            None,
            0,
            "2026-03-01",
        ),
        (
            R3,
            "Phone support",
            "support",
            "critical",
            "",
            "rejected",
            None,
            None,
            0,
            "2026-01-15",
        ),
    ];
    for (id, title, cat, prio, url, status, assignee, task, deliveries, day) in rows {
        c.execute(
            "INSERT INTO technical_requests(id,client_id,created_by,title,description,category,priority,reference_url,
               status,assignee_id,task_id,delivery_count,command_id,command_hash,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?1,?13,?14,?14)",
            params![id, VEGA, ADA, title, format!("{title}: details"), cat, prio, url, status, assignee, task, deliveries, HASH, ts(day, "10:00")],
        )
        .unwrap();
    }
    for (id, n, summary, notes, url, day) in [
        (
            D1,
            1,
            "First banner set",
            "Checked on mobile",
            "",
            "2026-02-05",
        ),
        (
            D2,
            2,
            "Second banner set",
            "",
            "https://example.test/v2",
            "2026-02-07",
        ),
    ] {
        c.execute(
            "INSERT INTO request_deliveries(id,request_id,number,delivered_by,summary,test_notes,implementation_url,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![id, R1, n, ADA, summary, notes, url, ts(day, "10:00")],
        )
        .unwrap();
    }
    c.execute(
        "INSERT INTO delivery_reviews(id,delivery_id,reviewed_by,decision,reason,created_at)
         VALUES ('leg-rev-d1',?1,?3,'revision_requested','Colors are off',?4),('leg-rev-d2',?2,?3,'approved','',?5)",
        params![D1, D2, ADA, ts("2026-02-06", "10:00"), ts("2026-02-08", "10:00")],
    )
    .unwrap();
    event(
        c,
        R1,
        1,
        "created",
        "new",
        "",
        None,
        &ts("2026-02-01", "10:00"),
    );
    event(
        c,
        R1,
        2,
        "accepted",
        "accepted",
        "",
        None,
        &ts("2026-02-02", "10:00"),
    );
    event(
        c,
        R1,
        3,
        "commented",
        "accepted",
        "Need the logo files",
        None,
        &ts("2026-02-03", "10:00"),
    );
    event(
        c,
        R1,
        4,
        "started",
        "in_progress",
        "",
        None,
        &ts("2026-02-04", "10:00"),
    );
    event(
        c,
        R1,
        5,
        "delivered",
        "delivered",
        "",
        Some(D1),
        &ts("2026-02-05", "10:00"),
    );
    event(
        c,
        R1,
        6,
        "revision_requested",
        "revision_requested",
        "",
        None,
        &ts("2026-02-06", "10:00"),
    );
    event(
        c,
        R1,
        7,
        "delivered",
        "delivered",
        "",
        Some(D2),
        &ts("2026-02-07", "10:00"),
    );
    event(
        c,
        R1,
        8,
        "approved",
        "approved",
        "",
        None,
        &ts("2026-02-08", "10:00"),
    );
    event(
        c,
        R2,
        1,
        "created",
        "new",
        "",
        None,
        &ts("2026-03-01", "10:00"),
    );
    event(
        c,
        R3,
        1,
        "created",
        "new",
        "",
        None,
        &ts("2026-01-15", "10:00"),
    );
    event(
        c,
        R3,
        2,
        "rejected",
        "rejected",
        "Out of scope",
        None,
        &ts("2026-01-16", "10:00"),
    );
    evidence(
        c,
        EV_PNG,
        Some(R1),
        None,
        "brief.png",
        "image/png",
        PNG,
        &ts("2026-02-01", "10:00"),
    );
    evidence(
        c,
        EV_PDF,
        Some(R1),
        Some(D2),
        "banners.pdf",
        "application/pdf",
        PDF,
        &ts("2026-02-07", "10:00"),
    );
    evidence(
        c,
        EV_JPG,
        None,
        None,
        "logo.jpg",
        "image/jpeg",
        JPG,
        &ts("2026-02-09", "10:00"),
    );
}
