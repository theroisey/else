//! Automatic charges for services (spec §6.3).
//!
//! Monthly services get one charge per period (`YYYY-MM`), due on the 1st, priced by the
//! term in force on that day. `services.generated_through` remembers the last period
//! handled, so a period is never generated twice and paused months are never backfilled.

use chrono::{Datelike, Months, NaiveDate};
use rusqlite::{OptionalExtension, Transaction, params};
use uuid::Uuid;

use crate::audit;
use crate::db::DbError;

struct Service {
    id: String,
    client_id: String,
    name: String,
    frequency: String,
    start: NaiveDate,
    end: Option<NaiveDate>,
    generated_through: Option<String>,
}

fn date(s: &str) -> Result<NaiveDate, DbError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|e| {
        DbError::Sqlite(rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Text,
            Box::new(e),
        ))
    })
}

pub fn period(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).expect("day 1 exists")
}

/// Generates every due charge of every active service. Returns how many were inserted.
pub fn generate(tx: &Transaction, today: NaiveDate) -> Result<usize, DbError> {
    let ids: Vec<String> = {
        // Archived clients accrue nothing; restoring a client never bills the archived months.
        let mut st = tx.prepare(
            "SELECT s.id FROM services s JOIN clients c ON c.id = s.client_id
             WHERE s.status = 'active' AND c.archived_at IS NULL ORDER BY s.id",
        )?;
        st.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut n = 0;
    for id in ids {
        n += generate_service(tx, &id, today)?;
    }
    Ok(n)
}

/// Generates the due charges of one service if it is active. Returns how many were inserted.
pub fn generate_service(
    tx: &Transaction,
    service_id: &str,
    today: NaiveDate,
) -> Result<usize, DbError> {
    let row = tx
        .query_row(
            "SELECT id, client_id, name, frequency, start_date, end_date, generated_through
             FROM services WHERE id = ?1 AND status = 'active'",
            [service_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((id, client_id, name, frequency, start, end, generated_through)) = row else {
        return Ok(0);
    };
    let s = Service {
        id,
        client_id,
        name,
        frequency,
        start: date(&start)?,
        end: end.as_deref().map(date).transpose()?,
        generated_through,
    };
    if s.frequency == "once" {
        if s.generated_through.is_some() || s.start > today {
            return Ok(0);
        }
        let n = insert(tx, &s, None, s.start)?;
        mark(tx, &s.id, &period(s.start))?;
        return Ok(n);
    }
    let current = month_start(today);
    let mut first = month_start(s.start);
    if let Some(done) = &s.generated_through {
        let next = date(&format!("{done}-01"))?
            .checked_add_months(Months::new(1))
            .expect("month in range");
        first = first.max(next);
    }
    if month_start(s.start) > current {
        return Ok(0);
    }
    let mut n = 0;
    while first <= current {
        if s.end.is_some_and(|e| first > e) {
            break;
        }
        n += insert(tx, &s, Some(period(first)), first)?;
        first = first
            .checked_add_months(Months::new(1))
            .expect("month in range");
    }
    mark(tx, &s.id, &period(current))?;
    Ok(n)
}

/// Inserts one charge with the terms in force on `due`. Returns 1 if inserted.
fn insert(
    tx: &Transaction,
    s: &Service,
    period: Option<String>,
    due: NaiveDate,
) -> Result<usize, DbError> {
    let due = due.to_string();
    let term = tx
        .query_row(
            "SELECT amount, currency, partner_id, partner_share FROM service_terms
             WHERE service_id = ?1 AND effective_from <= ?2
             ORDER BY effective_from DESC LIMIT 1",
            params![s.id, due],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((amount, currency, partner_id, partner_share)) = term else {
        return Ok(0);
    };
    let id = Uuid::new_v4().to_string();
    let n = tx.execute(
        "INSERT OR IGNORE INTO charges(id, client_id, service_id, period, description, due_date,
                                       amount, currency, partner_id, partner_share)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            s.client_id,
            s.id,
            period,
            s.name,
            due,
            amount,
            currency,
            partner_id,
            partner_share
        ],
    )?;
    if n > 0 {
        audit::record_system(tx, "charge.generated", "charge", &id)?;
    }
    Ok(n)
}

fn mark(tx: &Transaction, service_id: &str, period: &str) -> Result<(), DbError> {
    tx.execute(
        "UPDATE services SET generated_through = ?2
         WHERE id = ?1 AND (generated_through IS NULL OR generated_through < ?2)",
        params![service_id, period],
    )?;
    Ok(())
}
