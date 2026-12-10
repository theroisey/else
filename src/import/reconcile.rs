//! The §12.3 checks: the difference must be zero.
//!
//! Every check compares a value read from the legacy database with the same value
//! read back from the imported rows. Known, reasoned differences (contractual periods,
//! unknown collectors, partially paid expenses) are listed as explanations and folded
//! into the legacy side of their check, so the residual must still be exactly zero.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};

use super::position::{Funds, position};
use super::{Ctx, ImportError, money};
use crate::domain::partner::{balances, ledger};

/// Per client and currency: charged, cancelled, paid, refunded, remaining (amounts),
/// then charge, payment and refund counts.
type ClientTotals = BTreeMap<(String, String), [i64; 8]>;

const METRICS: [&str; 8] = [
    "charged",
    "cancelled",
    "paid",
    "refunded",
    "remaining",
    "charges",
    "payments",
    "refunds",
];

fn client_totals(c: &Connection, sql: &str) -> Result<ClientTotals, ImportError> {
    let mut out = ClientTotals::new();
    let mut st = c.prepare(sql)?;
    let rows = st.query_map([], |r| {
        let mut v = [0i64; 8];
        for (i, slot) in v.iter_mut().enumerate() {
            *slot = r.get(2 + i)?;
        }
        Ok(((r.get::<_, String>(0)?, r.get::<_, String>(1)?), v))
    })?;
    for row in rows {
        let (k, v) = row?;
        out.insert(k, v);
    }
    Ok(out)
}

const LEGACY_CLIENTS: &str = "
    WITH c AS (
      SELECT c.id, c.client_id, c.currency, c.amount_minor AS amount, c.paid_minor AS paid,
             (c.cancelled_at IS NOT NULL OR b.voided_at IS NOT NULL) AS cancelled
      FROM collections c LEFT JOIN billing_periods b ON b.collection_id = c.id)
    SELECT client_id, currency,
           sum(CASE WHEN cancelled THEN 0 ELSE amount END),
           sum(CASE WHEN cancelled THEN amount ELSE 0 END),
           coalesce((SELECT sum(p.amount_minor) FROM payments p JOIN c x ON x.id = p.collection_id
                     WHERE x.client_id = c.client_id AND x.currency = c.currency), 0),
           coalesce((SELECT sum(r.amount_minor) FROM payment_reversals r JOIN c x ON x.id = r.collection_id
                     WHERE x.client_id = c.client_id AND x.currency = c.currency), 0),
           sum(CASE WHEN cancelled THEN 0 ELSE amount - paid END),
           count(*),
           (SELECT count(*) FROM payments p JOIN c x ON x.id = p.collection_id
            WHERE x.client_id = c.client_id AND x.currency = c.currency),
           (SELECT count(*) FROM payment_reversals r JOIN c x ON x.id = r.collection_id
            WHERE x.client_id = c.client_id AND x.currency = c.currency)
    FROM c GROUP BY client_id, currency";

const NEW_CLIENTS: &str = "
    WITH c AS (
      SELECT ch.id, ch.client_id, ch.currency, ch.amount, t.net_paid AS paid, ch.cancelled_at IS NOT NULL AS cancelled
      FROM charges ch JOIN charge_totals t ON t.charge_id = ch.id)
    SELECT client_id, currency,
           sum(CASE WHEN cancelled THEN 0 ELSE amount END),
           sum(CASE WHEN cancelled THEN amount ELSE 0 END),
           coalesce((SELECT sum(p.amount) FROM payments p JOIN c x ON x.id = p.charge_id
                     WHERE x.client_id = c.client_id AND x.currency = c.currency), 0),
           coalesce((SELECT sum(r.amount) FROM refunds r JOIN payments p ON p.id = r.payment_id JOIN c x ON x.id = p.charge_id
                     WHERE x.client_id = c.client_id AND x.currency = c.currency), 0),
           sum(CASE WHEN cancelled THEN 0 ELSE amount - paid END),
           count(*),
           (SELECT count(*) FROM payments p JOIN c x ON x.id = p.charge_id
            WHERE x.client_id = c.client_id AND x.currency = c.currency),
           (SELECT count(*) FROM refunds r JOIN payments p ON p.id = r.payment_id JOIN c x ON x.id = p.charge_id
            WHERE x.client_id = c.client_id AND x.currency = c.currency)
    FROM c GROUP BY client_id, currency";

fn clients(ctx: &mut Ctx) -> Result<(), ImportError> {
    let legacy = client_totals(ctx.src, LEGACY_CLIENTS)?;
    let imported = client_totals(ctx.tx, NEW_CLIENTS)?;
    let mut keys: Vec<&(String, String)> = legacy.keys().chain(imported.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let name: String = ctx
            .tx
            .query_row("SELECT name FROM clients WHERE id = ?1", [&key.0], |r| {
                r.get(0)
            })
            .unwrap_or_else(|_| key.0.clone());
        let (l, n) = (
            legacy.get(key).copied().unwrap_or_default(),
            imported.get(key).copied().unwrap_or_default(),
        );
        for (i, metric) in METRICS.iter().enumerate() {
            let show = |v: i64| {
                if i < 5 {
                    money(v.into(), &key.1)
                } else {
                    v.to_string()
                }
            };
            ctx.report.check(
                "Clients",
                format!("{name} · {} · {metric}", key.1),
                show(l[i]),
                show(n[i]),
            );
        }
    }
    Ok(())
}

fn charges(ctx: &mut Ctx) -> Result<(), ImportError> {
    let rows = ctx
        .src
        .prepare(
            "SELECT c.id, CASE WHEN k.legal_name <> '' THEN k.legal_name ELSE k.name END, c.description, c.currency, c.paid_minor
             FROM collections c JOIN clients k ON k.id = c.client_id ORDER BY c.created_at, c.id",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, i64>(4)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, client, desc, cur, paid) in rows {
        let net: Option<i64> = ctx
            .tx
            .query_row(
                "SELECT net_paid FROM charge_totals WHERE charge_id = ?1",
                [&id],
                |r| r.get(0),
            )
            .ok();
        let imported = net.map_or("missing".to_owned(), |n| money(n.into(), &cur));
        ctx.report.check(
            "Charges",
            format!("{client} · {desc} · net paid"),
            money(paid.into(), &cur),
            imported,
        );
    }
    Ok(())
}

struct Period {
    label: String,
    currency: String,
    funds: Funds,
    unknown: i64,
    voided: bool,
}

fn partner_periods(ctx: &Ctx, partner: &str) -> Result<Vec<Period>, ImportError> {
    let net = |collector: &str| {
        format!(
            "coalesce((SELECT sum(p.amount_minor) FROM payments p WHERE p.collection_id = c.id AND p.collector {collector}), 0)
           - coalesce((SELECT sum(r.amount_minor) FROM payment_reversals r JOIN payments p ON p.id = r.payment_id
                       WHERE r.collection_id = c.id AND p.collector {collector}), 0)"
        )
    };
    let sql = format!(
        "SELECT CASE WHEN k.legal_name <> '' THEN k.legal_name ELSE k.name END || ' · ' || c.description, c.currency,
                c.amount_minor, v.roise_share_minor, c.paid_minor, {roise}, {unknown}, v.collector = 'roise',
                v.allocation_policy = 'contractual',
                coalesce((SELECT sum(CASE s.direction WHEN 'partner_to_roise' THEN s.amount_minor ELSE -s.amount_minor END)
                          FROM internal_settlements s WHERE s.period_id = b.id), 0),
                b.voided_at IS NOT NULL
         FROM billing_periods b JOIN agreement_versions v ON v.id = b.version_id
         JOIN collections c ON c.id = b.collection_id JOIN clients k ON k.id = c.client_id
         WHERE v.partner_id = ?1 ORDER BY b.billing_date, b.id",
        roise = net("= 'roise'"),
        unknown = net("IS NULL"),
    );
    let rows = ctx
        .src
        .prepare(&sql)?
        .query_map([partner], |r| {
            Ok(Period {
                label: r.get(0)?,
                currency: r.get(1)?,
                funds: Funds {
                    total: r.get(2)?,
                    roise_share: r.get(3)?,
                    collected: r.get(4)?,
                    roise_collected: r.get(5)?,
                    collector_is_roise: r.get(7)?,
                    contractual: r.get(8)?,
                    transferred_to_roise: i128::from(r.get::<_, i64>(9)?),
                },
                unknown: r.get(6)?,
                voided: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn partners(ctx: &mut Ctx) -> Result<(), ImportError> {
    let partners = ctx
        .src
        .prepare("SELECT id, name FROM commercial_partners ORDER BY name, id")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name) in partners {
        // Per currency: (legacy balance, explained).
        let mut legacy: BTreeMap<String, (i128, i128)> = BTreeMap::new();
        for p in partner_periods(ctx, &id)? {
            let entry = legacy.entry(p.currency.clone()).or_default();
            if p.voided {
                continue; // legacy shows 0 for a voided period
            }
            let base = -position(&p.funds)?;
            let proportional = Funds {
                contractual: false,
                ..p.funds
            };
            let a1 = -position(&proportional)?;
            let with_unknown = Funds {
                roise_collected: p.funds.roise_collected + p.unknown,
                ..proportional
            };
            let a2 = -position(&with_unknown)?;
            for (amount, reason) in [(a1 - base, "contractual"), (a2 - a1, "unknown collector")] {
                if amount != 0 {
                    ctx.report.explained(
                        "Partner exceptions",
                        format!("{name} · {}", p.label),
                        money(amount, &p.currency),
                        reason,
                    );
                }
            }
            entry.0 += base;
            entry.1 += a2 - base;
        }
        let imported: BTreeMap<String, i128> = balances(&ledger(ctx.tx, &id)?)?
            .into_iter()
            .map(|b| (b.currency, i128::from(b.balance)))
            .collect();
        let mut currencies: Vec<&String> = legacy.keys().chain(imported.keys()).collect();
        currencies.sort();
        currencies.dedup();
        for cur in currencies {
            let (base, explained) = legacy.get(cur).copied().unwrap_or_default();
            let new = imported.get(cur).copied().unwrap_or_default();
            if base == 0 && explained == 0 && new == 0 {
                continue;
            }
            ctx.report.check(
                "Partners",
                format!("{name} · {cur} balance (legacy plus partner exceptions)"),
                money(base + explained, cur),
                money(new, cur),
            );
        }
    }
    Ok(())
}

fn expenses(ctx: &mut Ctx) -> Result<(), ImportError> {
    let legacy: BTreeMap<String, (i64, i64)> = ctx
        .src
        .prepare("SELECT currency, sum(amount_minor), sum(paid_minor) FROM expenses WHERE cancelled_at IS NULL GROUP BY currency")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    let imported: BTreeMap<String, (i64, i64)> = ctx
        .tx
        .prepare("SELECT currency, sum(amount), sum(CASE WHEN paid = 1 THEN amount ELSE 0 END) FROM expenses GROUP BY currency")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    let partial = ctx
        .src
        .prepare(
            "SELECT title, currency, paid_minor FROM expenses
             WHERE cancelled_at IS NULL AND paid_minor > 0 AND paid_minor < amount_minor ORDER BY expense_date, id",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut explained: BTreeMap<String, i64> = BTreeMap::new();
    for (title, cur, paid) in partial {
        ctx.report.explained(
            "Expense exceptions",
            title,
            money(paid.into(), &cur),
            "partial payment",
        );
        *explained.entry(cur).or_default() += paid;
    }
    let mut currencies: Vec<&String> = legacy.keys().chain(imported.keys()).collect();
    currencies.sort();
    currencies.dedup();
    for cur in currencies {
        let (la, lp) = legacy.get(cur).copied().unwrap_or_default();
        let (na, np) = imported.get(cur).copied().unwrap_or_default();
        let ex = explained.get(cur).copied().unwrap_or_default();
        ctx.report.check(
            "Expenses",
            format!("{cur} · total"),
            money(la.into(), cur),
            money(na.into(), cur),
        );
        ctx.report.check(
            "Expenses",
            format!("{cur} · paid"),
            money(lp.into(), cur),
            money((np + ex).into(), cur),
        );
    }
    Ok(())
}

fn scalar(c: &Connection, sql: &str) -> Result<i64, ImportError> {
    Ok(c.query_row(sql, [], |r| r.get(0))?)
}

fn requests(ctx: &mut Ctx) -> Result<(), ImportError> {
    let pairs = [
        ("requests", "SELECT count(*) FROM technical_requests", "SELECT count(*) FROM requests"),
        (
            "items",
            "SELECT (SELECT count(*) FROM technical_requests)
                  + (SELECT count(*) FROM request_events WHERE action <> 'created')
                  + (SELECT count(*) FROM request_events WHERE action NOT IN ('created', 'commented') AND trim(text) <> '')
                  + (SELECT count(*) FROM delivery_reviews WHERE trim(reason) <> '')",
            "SELECT count(*) FROM request_items",
        ),
        ("files", "SELECT count(*) FROM request_evidence", "SELECT count(*) FROM files"),
    ];
    for (item, legacy, imported) in pairs {
        let (l, n) = (scalar(ctx.src, legacy)?, scalar(ctx.tx, imported)?);
        ctx.report
            .check("Requests", item.to_owned(), l.to_string(), n.to_string());
    }
    let shas = ctx
        .src
        .prepare("SELECT id, filename, sha256 FROM request_evidence ORDER BY created_at, id")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name, sha) in shas {
        let new: String = ctx
            .tx
            .query_row("SELECT sha256 FROM files WHERE id = ?1", params![id], |r| {
                r.get(0)
            })
            .unwrap_or_else(|_| "missing".into());
        let on_disk = crate::files::path_of(ctx.data_dir, &new).is_file();
        ctx.report.check(
            "Files",
            format!("{name} ({id})"),
            sha,
            if on_disk { new } else { "file missing".into() },
        );
    }
    Ok(())
}

pub(crate) fn run(ctx: &mut Ctx) -> Result<(), ImportError> {
    clients(ctx)?;
    charges(ctx)?;
    partners(ctx)?;
    expenses(ctx)?;
    requests(ctx)
}
