//! Tasks, reminders and recurring tasks (spec §12.2).
//!
//! Cancelled tasks, dismissed reminders and cancelled or expired recurring tasks stay
//! in the archive and are listed. Reminders already due are marked fired, so the
//! first start does not push every past reminder at once.

use chrono::{DateTime, Datelike, NaiveDate};
use rusqlite::params;

use super::{Ctx, ImportError, instant};

/// The local calendar date of a legacy instant in the app's time zone.
fn local_date(ctx: &Ctx, at: &str) -> Result<String, ImportError> {
    let utc = DateTime::parse_from_rfc3339(at)
        .map_err(|_| ImportError::Invariant(format!("bad instant {at}")))?;
    Ok(utc.with_timezone(&ctx.tz).format("%Y-%m-%d").to_string())
}

fn tasks(ctx: &mut Ctx) -> Result<(), ImportError> {
    let rows = ctx
        .src
        .prepare(
            "SELECT t.id, t.title, t.client_id, t.assignee_id, t.created_by, t.status, t.due_at, t.completed_at, t.created_at,
                    (SELECT p.title FROM milestone_task_links l JOIN milestones m ON m.id = l.milestone_id
                     JOIN plans p ON p.id = m.plan_id
                     WHERE l.task_id = t.id AND l.unlinked_at IS NULL ORDER BY l.linked_at DESC LIMIT 1),
                    (SELECT r.id FROM technical_requests r WHERE r.task_id = t.id)
             FROM tasks t ORDER BY t.created_at, t.id",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, Option<String>>(10)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut n = 0;
    for (id, title, client, assignee, creator, status, due, completed, created, group, request) in
        &rows
    {
        if status == "cancelled" {
            ctx.report
                .note("Skipped", format!("Task \"{title}\": cancelled"));
            continue;
        }
        let assignee = match assignee {
            Some(a) => a.clone(),
            None => {
                ctx.report.note(
                    "Assignee filled",
                    format!("Task \"{title}\": no assignee, assigned to its creator"),
                );
                creator.clone()
            }
        };
        let due = due.as_deref().map(|d| local_date(ctx, d)).transpose()?;
        let done = if status == "done" {
            completed.as_deref().map(instant)
        } else {
            None
        };
        ctx.tx.execute(
            "INSERT INTO tasks(id, title, client_id, assignee_id, due_date, group_name, done_at, request_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, title.trim(), client, assignee, due, group.clone().unwrap_or_default(), done, request, instant(created)],
        )?;
        n += 1;
    }
    ctx.counts.push(("tasks", n));
    Ok(())
}

fn reminders(ctx: &mut Ctx) -> Result<(), ImportError> {
    let rows = ctx
        .src
        .prepare("SELECT id, title, status, scheduled_at, owner_id, client_id, completed_at FROM reminders ORDER BY scheduled_at, id")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut n = 0;
    for (id, title, status, at, owner, client, completed) in &rows {
        if status == "dismissed" {
            ctx.report
                .note("Skipped", format!("Reminder \"{title}\": dismissed"));
            continue;
        }
        let at = instant(at);
        let fired = (at <= ctx.now).then(|| ctx.now.clone());
        ctx.tx.execute(
            "INSERT INTO reminders(id, text, at, owner_id, client_id, done_at, fired_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, title.trim(), at, owner, client, completed.as_deref().map(instant), fired],
        )?;
        n += 1;
    }
    ctx.counts.push(("reminders", n));
    Ok(())
}

fn recurring(ctx: &mut Ctx) -> Result<(), ImportError> {
    let rows = ctx
        .src
        .prepare(
            "SELECT t.id, t.status, t.next_date, v.title, v.assignee_id, t.client_id, v.frequency, v.interval, v.anchor_day,
                    v.start_date
             FROM recurring_tasks t JOIN recurring_task_versions v ON v.template_id = t.id AND v.number = t.current_version
             ORDER BY t.created_at, t.id",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
                r.get::<_, String>(9)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut n = 0;
    for (id, status, next, title, assignee, client, freq, interval, anchor, start) in &rows {
        if status != "active" && status != "paused" {
            ctx.report
                .note("Skipped", format!("Recurring task \"{title}\": {status}"));
            continue;
        }
        let weekday = if freq == "weekly" {
            let d = NaiveDate::parse_from_str(start, "%Y-%m-%d")
                .map_err(|_| ImportError::Invariant(format!("bad date {start}")))?;
            Some(d.weekday().number_from_monday() as i64)
        } else {
            None
        };
        let monthday = (freq == "monthly").then_some(*anchor);
        ctx.tx.execute(
            "INSERT INTO recurring_tasks(id, title, assignee_id, client_id, freq, interval, weekday, monthday, next_date, active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, title.trim(), assignee, client, freq, interval, weekday, monthday, next, (status == "active") as i64],
        )?;
        n += 1;
    }
    ctx.counts.push(("recurring tasks", n));
    Ok(())
}

pub(crate) fn import_work(ctx: &mut Ctx) -> Result<(), ImportError> {
    tasks(ctx)?;
    reminders(ctx)?;
    recurring(ctx)
}
