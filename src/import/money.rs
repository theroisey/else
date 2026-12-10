//! Services, charges, payments, refunds, partner moves and expenses (spec §12.2).
//!
//! Per collection, payments and reversals are replayed in `collection_revision` order,
//! so the append-only guards of the new schema see the legacy sequence. Cancellation is
//! applied last. Money stays in integer minor units.

use chrono::{Months, NaiveDate};
use rusqlite::params;

use super::{Ctx, ImportError, instant, money};

fn status(legacy: &str) -> &'static str {
    match legacy {
        "active" => "active",
        "paused" => "paused",
        _ => "ended", // cancelled, expired
    }
}

fn date(s: &str) -> Result<NaiveDate, ImportError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| ImportError::Invariant(format!("bad date {s}")))
}

/// Last period the generator must treat as handled, so it never bills a legacy period
/// twice. A one-time service without a legacy period was never billed (legacy turns a
/// billed one `expired`), so it stays open for the generator.
fn generated_through(
    frequency: &str,
    start: &str,
    next: &str,
    latest: Option<String>,
) -> Result<Option<String>, ImportError> {
    if frequency == "once" {
        return Ok(latest.map(|_| start[..7].to_owned()));
    }
    let before_next = date(next)?
        .checked_sub_months(Months::new(1))
        .ok_or_else(|| ImportError::Invariant(format!("bad next_date {next}")))?
        .format("%Y-%m")
        .to_string();
    Ok(Some(
        latest.map_or(before_next.clone(), |l| l.max(before_next)),
    ))
}

/// `YYYY-MM` of the month after `period`.
fn next_period(period: &str) -> Result<String, ImportError> {
    Ok(date(&format!("{period}-01"))?
        .checked_add_months(Months::new(1))
        .ok_or_else(|| ImportError::Invariant(format!("bad period {period}")))?
        .format("%Y-%m")
        .to_string())
}

fn services(ctx: &mut Ctx) -> Result<(), ImportError> {
    let rows = ctx
        .src
        .prepare(
            "SELECT a.id, a.client_id, a.title, a.frequency, a.start_date, a.end_date, a.status, a.next_date, a.created_at,
                    (SELECT max(period_key) FROM billing_periods b WHERE b.agreement_id = a.id)
             FROM service_agreements a ORDER BY a.created_at, a.id",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, client, title, freq, start, end, st, next, created, latest) in &rows {
        let through = generated_through(freq, start, next, latest.clone())?;
        // Legacy billing was manual, so `next_date` can lie months back: the generator
        // will bill every month from there to now on first start. The operator decides.
        if st == "active" && freq == "monthly" {
            let today = chrono::Utc::now()
                .with_timezone(&ctx.tz)
                .format("%Y-%m")
                .to_string();
            if let Some(t) = &through {
                let from = next_period(t)?;
                if from <= today {
                    let client_name: String = ctx.src.query_row(
                        "SELECT CASE WHEN legal_name <> '' THEN legal_name ELSE name END FROM clients WHERE id = ?1",
                        [client],
                        |r| r.get(0),
                    )?;
                    let span = if from == today {
                        from
                    } else {
                        format!("{from} to {today}")
                    };
                    ctx.report.note(
                        "Catch-up billing on first start",
                        format!(
                            "{client_name} · {}: {span}, due on the 1st of each month; pause the service first if this is wrong",
                            title.trim()
                        ),
                    );
                }
            }
        }
        ctx.tx.execute(
            "INSERT INTO services(id, client_id, name, frequency, start_date, end_date, status, created_at, generated_through)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, client, title.trim(), freq, start, end, status(st), instant(created), through],
        )?;
    }
    ctx.counts.push(("services", rows.len()));
    let terms = ctx
        .src
        .prepare(
            "SELECT id, agreement_id, effective_from, amount_minor, currency, partner_id, roise_share_minor, created_at
             FROM agreement_versions ORDER BY agreement_id, number",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, String>(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, service, from, amount, cur, partner, roise, created) in &terms {
        ctx.tx.execute(
            "INSERT INTO service_terms(id, service_id, effective_from, amount, currency, partner_id, partner_share, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, service, from, amount, cur, partner, amount - roise, instant(created)],
        )?;
    }
    Ok(())
}

struct Collection {
    id: String,
    client: String,
    client_name: String,
    description: String,
    amount: i64,
    currency: String,
    due: Option<String>,
    cancelled: Option<String>,
    created: String,
    service: Option<String>,
    frequency: Option<String>,
    period_key: Option<String>,
    billing_date: Option<String>,
    voided: Option<String>,
    partner: Option<String>,
    roise_share: Option<i64>,
}

fn collections(ctx: &Ctx) -> Result<Vec<Collection>, ImportError> {
    let rows = ctx
        .src
        .prepare(
            "SELECT c.id, c.client_id, CASE WHEN k.legal_name <> '' THEN k.legal_name ELSE k.name END, c.description,
                    c.amount_minor, c.currency, c.due_date, c.cancelled_at, c.created_at,
                    b.agreement_id, a.frequency, b.period_key, b.billing_date, b.voided_at, v.partner_id, v.roise_share_minor
             FROM collections c JOIN clients k ON k.id = c.client_id
             LEFT JOIN billing_periods b ON b.collection_id = c.id
             LEFT JOIN service_agreements a ON a.id = b.agreement_id
             LEFT JOIN agreement_versions v ON v.id = b.version_id
             ORDER BY c.created_at, c.id",
        )?
        .query_map([], |r| {
            Ok(Collection {
                id: r.get(0)?,
                client: r.get(1)?,
                client_name: r.get(2)?,
                description: r.get(3)?,
                amount: r.get(4)?,
                currency: r.get(5)?,
                due: r.get(6)?,
                cancelled: r.get(7)?,
                created: r.get(8)?,
                service: r.get(9)?,
                frequency: r.get(10)?,
                period_key: r.get(11)?,
                billing_date: r.get(12)?,
                voided: r.get(13)?,
                partner: r.get(14)?,
                roise_share: r.get(15)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// One payment or reversal of a collection, in legacy ledger order.
struct Entry {
    reversal: bool,
    id: String,
    amount: i64,
    on: String,
    by: String,
    at: String,
    collector: Option<String>,
    partner: Option<String>,
    payment: Option<String>,
    reason: String,
}

fn ledger(ctx: &Ctx, collection: &str) -> Result<Vec<Entry>, ImportError> {
    let rows = ctx
        .src
        .prepare(
            "SELECT 0, id, amount_minor, paid_on, recorded_by, recorded_at, collector, partner_id, NULL, '', collection_revision
             FROM payments WHERE collection_id = ?1
             UNION ALL
             SELECT 1, r.id, r.amount_minor, r.reversed_on, r.recorded_by, r.recorded_at, p.collector, p.partner_id,
                    r.payment_id, r.reason, r.collection_revision
             FROM payment_reversals r JOIN payments p ON p.id = r.payment_id WHERE r.collection_id = ?1
             ORDER BY 11",
        )?
        .query_map([collection], |r| {
            Ok(Entry {
                reversal: r.get::<_, i64>(0)? == 1,
                id: r.get(1)?,
                amount: r.get(2)?,
                on: r.get(3)?,
                by: r.get(4)?,
                at: r.get(5)?,
                collector: r.get(6)?,
                partner: r.get(7)?,
                payment: r.get(8)?,
                reason: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn charges(ctx: &mut Ctx) -> Result<(), ImportError> {
    let (mut n_pay, mut n_ref, mut n_move) = (0, 0, 0);
    let rows = collections(ctx)?;
    for c in &rows {
        let label = format!("{} · {}", c.client_name, c.description);
        let share = match c.roise_share {
            Some(roise) => c.amount - roise,
            None => 0,
        };
        if share < 0 || (c.partner.is_none() && share != 0) {
            return Err(ImportError::Invariant(format!(
                "collection {}: amount and terms leave no valid partner share",
                c.id
            )));
        }
        let period = match (c.frequency.as_deref(), &c.period_key, &c.billing_date) {
            (Some("monthly"), Some(k), _) => Some(k.clone()),
            (Some(_), _, Some(b)) => Some(b[..7].to_owned()),
            _ => None,
        };
        let due = match (&c.due, &c.billing_date) {
            (Some(d), _) => d.clone(),
            (None, b) => {
                let filled = b.clone().unwrap_or_else(|| c.created[..10].to_owned());
                ctx.report.note(
                    "Due date filled",
                    format!("{label}: no due date, set to {filled}"),
                );
                filled
            }
        };
        ctx.tx.execute(
            "INSERT INTO charges(id, client_id, service_id, period, description, due_date, amount, currency, partner_id,
                                 partner_share, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![c.id, c.client, c.service, period, c.description, due, c.amount, c.currency, c.partner, share, instant(&c.created)],
        )?;
        let mut net: i64 = 0;
        for e in ledger(ctx, &c.id)? {
            let by_partner = e.collector.as_deref() == Some("partner");
            let partner = e.partner.clone().or_else(|| c.partner.clone());
            if e.reversal {
                ctx.tx.execute(
                    "INSERT INTO refunds(id, payment_id, refunded_on, amount, reason, created_by, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![e.id, e.payment, e.on, e.amount, e.reason, e.by, instant(&e.at)],
                )?;
                net -= e.amount;
                n_ref += 1;
            } else {
                ctx.tx.execute(
                    "INSERT INTO payments(id, charge_id, paid_on, amount, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![e.id, c.id, e.on, e.amount, e.by, instant(&e.at)],
                )?;
                net += e.amount;
                n_pay += 1;
                if e.collector.is_none() && c.partner.is_some() {
                    ctx.report.note(
                        "Unknown collector",
                        format!(
                            "{label}: {} on {}, counted as paid to Roisey",
                            money(e.amount.into(), &c.currency),
                            e.on
                        ),
                    );
                }
            }
            if by_partner {
                let Some(partner) = partner else {
                    ctx.report.check(
                        "Partner collection without partner",
                        format!("{label} · {}", e.id),
                        "partner".into(),
                        "none".into(),
                    );
                    continue;
                };
                // The money stayed with the partner: a payment is Roisey paying out,
                // a reversal of it is the partner paying back.
                let direction = if e.reversal {
                    "partner_to_roisey"
                } else {
                    "roisey_to_partner"
                };
                let note = if e.reversal {
                    "Refund of a partner-collected payment"
                } else {
                    "Collected by the partner"
                };
                ctx.tx.execute(
                    "INSERT INTO partner_moves(id, partner_id, direction, moved_on, amount, currency, note, created_by, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![format!("imp-move-{}", e.id), partner, direction, e.on, e.amount, c.currency, format!("{note}: {}", c.description), e.by, instant(&e.at)],
                )?;
                n_move += 1;
            }
        }
        if let Some(at) = c.cancelled.as_ref().or(c.voided.as_ref()) {
            if net > 0 {
                ctx.report.note(
                    "Cancelled with payments",
                    format!(
                        "{label}: net paid {}, imported as not cancelled",
                        money(net.into(), &c.currency)
                    ),
                );
                ctx.report.check(
                    "Cancelled with payments",
                    label.clone(),
                    "cancelled".into(),
                    "not cancelled".into(),
                );
            } else {
                ctx.tx.execute(
                    "UPDATE charges SET cancelled_at = ?2 WHERE id = ?1",
                    params![c.id, instant(at)],
                )?;
            }
        }
    }
    ctx.counts.push(("charges", rows.len()));
    ctx.counts.push(("payments", n_pay));
    ctx.counts.push(("refunds", n_ref));
    let n_set = settlements(ctx)?;
    ctx.counts.push(("partner moves", n_move + n_set));
    Ok(())
}

fn settlements(ctx: &mut Ctx) -> Result<usize, ImportError> {
    let rows = ctx
        .src
        .prepare(
            "SELECT s.id, v.partner_id, s.direction, s.settled_on, s.amount_minor, s.currency, s.reference, s.note,
                    s.recorded_by, s.recorded_at
             FROM internal_settlements s
             JOIN billing_periods b ON b.id = s.period_id
             JOIN agreement_versions v ON v.id = b.version_id
             ORDER BY s.recorded_at, s.id",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, partner, dir, on, amount, cur, reference, note, by, at) in &rows {
        let Some(partner) = partner else {
            return Err(ImportError::Invariant(format!(
                "settlement {id}: its period has no partner"
            )));
        };
        let direction = if dir == "partner_to_roise" {
            "partner_to_roisey"
        } else {
            "roisey_to_partner"
        };
        let text: Vec<&str> = [reference.trim(), note.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        let text = (!text.is_empty()).then(|| text.join(" · "));
        ctx.tx.execute(
            "INSERT INTO partner_moves(id, partner_id, direction, moved_on, amount, currency, note, created_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, partner, direction, on, amount, cur, text, by, instant(at)],
        )?;
    }
    Ok(rows.len())
}

pub(crate) fn import_money(ctx: &mut Ctx) -> Result<(), ImportError> {
    services(ctx)?;
    charges(ctx)
}

/// Expenses are paid or not; a partial payment is imported as unpaid and listed.
/// Cancelled expenses stay in the archive and are listed.
pub(crate) fn import_expenses(ctx: &mut Ctx) -> Result<(), ImportError> {
    let rows = ctx
        .src
        .prepare(
            "SELECT e.id, e.title, k.name, e.client_id, e.amount_minor, e.paid_minor, e.currency, e.expense_date,
                    e.vendor, e.description, e.created_at, e.cancelled_at
             FROM expenses e JOIN expense_categories k ON k.id = e.category_id
             ORDER BY e.expense_date, e.id",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, Option<String>>(11)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut n = 0;
    for (id, title, category, client, amount, paid, cur, on, vendor, desc, created, cancelled) in
        &rows
    {
        if cancelled.is_some() {
            ctx.report.note(
                "Cancelled expenses",
                format!(
                    "{title} ({on}): {}, not imported",
                    money((*amount).into(), cur)
                ),
            );
            continue;
        }
        if *paid > 0 && paid < amount {
            ctx.report.note(
                "Expenses not fully paid",
                format!(
                    "{title} ({on}): {} of {} paid, imported as unpaid",
                    money((*paid).into(), cur),
                    money((*amount).into(), cur)
                ),
            );
        }
        let note: Vec<&str> = [vendor.trim(), desc.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        let note = (!note.is_empty()).then(|| note.join(" · "));
        ctx.tx.execute(
            "INSERT INTO expenses(id, title, category, client_id, amount, currency, expense_date, paid, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, title.trim(), category, client, amount, cur, on, (paid == amount) as i64, note, instant(created)],
        )?;
        n += 1;
    }
    ctx.counts.push(("expenses", n));
    Ok(())
}
