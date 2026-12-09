//! Partner ledger (spec §6.5): cumulative earning per charge and balance per currency.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use rusqlite::Connection;
use serde::Serialize;

use crate::db::DbError;
use crate::domain::money::{MoneyError, partner_earning};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Payment,
    Refund,
    ToPartner,
    ToRoisey,
}

#[derive(Debug, Clone, Serialize)]
pub struct LedgerLine {
    pub date: NaiveDate,
    pub kind: LineKind,
    pub currency: String,
    /// Change in the partner's cumulative earning caused by this entry.
    pub earning: i64,
    /// Positive for Roisey → partner, negative for partner → Roisey.
    pub moved: i64,
    pub client_name: String,
    pub description: String,
    /// The payment, refund or move amount itself.
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Balance {
    pub currency: String,
    pub earning: i64,
    pub paid_out: i64,
    pub paid_in: i64,
    /// Positive: Roisey owes the partner. Negative: the partner owes Roisey.
    pub balance: i64,
}

fn date(s: &str) -> rusqlite::Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

/// All ledger lines of a partner, newest first.
pub fn ledger(conn: &Connection, partner_id: &str) -> Result<Vec<LedgerLine>, DbError> {
    struct Entry {
        charge: String,
        amount: i64,
        share: i64,
        currency: String,
        client: String,
        description: String,
        kind: LineKind,
        date: NaiveDate,
        value: i64,
    }
    let mut st = conn.prepare(
        "SELECT ch.id, ch.amount, ch.partner_share, ch.currency, cl.name, ch.description,
                e.kind, e.date, e.value
         FROM charges ch
         JOIN clients cl ON cl.id = ch.client_id
         JOIN (SELECT p.charge_id, 'payment' AS kind, p.paid_on AS date, p.amount AS value,
                      p.created_at AS at, p.id AS eid
               FROM payments p
               UNION ALL
               SELECT p.charge_id, 'refund', r.refunded_on, r.amount, r.created_at, r.id
               FROM refunds r JOIN payments p ON p.id = r.payment_id) e ON e.charge_id = ch.id
         WHERE ch.partner_id = ?1 AND ch.cancelled_at IS NULL
         ORDER BY ch.id, e.date, e.at, e.kind, e.eid",
    )?;
    let entries = st
        .query_map([partner_id], |r| {
            Ok(Entry {
                charge: r.get(0)?,
                amount: r.get(1)?,
                share: r.get(2)?,
                currency: r.get(3)?,
                client: r.get(4)?,
                description: r.get(5)?,
                kind: if r.get::<_, String>(6)? == "refund" {
                    LineKind::Refund
                } else {
                    LineKind::Payment
                },
                date: date(&r.get::<_, String>(7)?)?,
                value: r.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut lines = Vec::new();
    let mut current: Option<String> = None;
    let (mut net, mut earned) = (0i64, 0i64);
    for e in entries {
        if current.as_deref() != Some(e.charge.as_str()) {
            current = Some(e.charge.clone());
            (net, earned) = (0, 0);
        }
        net += if e.kind == LineKind::Refund {
            -e.value
        } else {
            e.value
        };
        // Entries recorded in the same instant may sort in either order; clamping keeps the
        // running total valid, and the final cumulative earning is exact either way.
        let now = partner_earning(net.clamp(0, e.amount), e.amount, e.share)
            .map_err(|_| DbError::Sqlite(rusqlite::Error::IntegralValueOutOfRange(0, net)))?;
        lines.push(LedgerLine {
            date: e.date,
            kind: e.kind,
            currency: e.currency,
            earning: now - earned,
            moved: 0,
            client_name: e.client,
            description: e.description,
            amount: e.value,
        });
        earned = now;
    }
    let mut st = conn.prepare(
        "SELECT direction, moved_on, amount, currency, COALESCE(note, '') FROM partner_moves
         WHERE partner_id = ?1",
    )?;
    let moves = st
        .query_map([partner_id], |r| {
            let out = r.get::<_, String>(0)? == "roisey_to_partner";
            let amount: i64 = r.get(2)?;
            Ok(LedgerLine {
                date: date(&r.get::<_, String>(1)?)?,
                kind: if out {
                    LineKind::ToPartner
                } else {
                    LineKind::ToRoisey
                },
                currency: r.get(3)?,
                earning: 0,
                moved: if out { amount } else { -amount },
                client_name: String::new(),
                description: r.get(4)?,
                amount,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    lines.extend(moves);
    lines.sort_by_key(|l| std::cmp::Reverse(l.date));
    Ok(lines)
}

/// Balance per currency: earning − paid out + paid in. Currencies with no activity are dropped.
pub fn balances(lines: &[LedgerLine]) -> Result<Vec<Balance>, MoneyError> {
    let add = |a: i64, b: i64| a.checked_add(b).ok_or(MoneyError::Overflow);
    let mut map: BTreeMap<&str, (i64, i64, i64)> = BTreeMap::new();
    for l in lines {
        let e = map.entry(&l.currency).or_default();
        e.0 = add(e.0, l.earning)?;
        if l.moved > 0 {
            e.1 = add(e.1, l.moved)?;
        } else {
            e.2 = add(e.2, l.moved.checked_neg().ok_or(MoneyError::Overflow)?)?;
        }
    }
    map.into_iter()
        .filter(|(_, v)| *v != (0, 0, 0))
        .map(|(c, (earning, paid_out, paid_in))| {
            Ok(Balance {
                currency: c.to_owned(),
                earning,
                paid_out,
                paid_in,
                balance: add(
                    earning.checked_sub(paid_out).ok_or(MoneyError::Overflow)?,
                    paid_in,
                )?,
            })
        })
        .collect()
}
