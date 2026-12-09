//! Recurring task rules (spec §8): pure date arithmetic, no database.

use chrono::{Datelike, Duration, Months, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
}

impl Freq {
    pub fn as_str(self) -> &'static str {
        match self {
            Freq::Daily => "daily",
            Freq::Weekly => "weekly",
            Freq::Monthly => "monthly",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "daily" => Some(Freq::Daily),
            "weekly" => Some(Freq::Weekly),
            "monthly" => Some(Freq::Monthly),
            _ => None,
        }
    }
}

/// `weekday` is ISO (1 = Monday … 7 = Sunday); `monthday` is 1–31, clamped to short months.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub freq: Freq,
    pub interval: u16,
    pub weekday: Option<u8>,
    pub monthday: Option<u8>,
}

impl Rule {
    pub fn validate(&self) -> Result<(), &'static str> {
        let ok = (1..=365).contains(&self.interval)
            && match self.freq {
                Freq::Daily => self.weekday.is_none() && self.monthday.is_none(),
                Freq::Weekly => matches!(self.weekday, Some(1..=7)) && self.monthday.is_none(),
                Freq::Monthly => matches!(self.monthday, Some(1..=31)) && self.weekday.is_none(),
            };
        if ok { Ok(()) } else { Err("rule_invalid") }
    }
}

/// The `day` of the month that `first` lies in, or that month's last day when it is shorter.
fn clamped(first: NaiveDate, day: u8) -> NaiveDate {
    let next = first + Months::new(1);
    let last = (next - Duration::days(1)).day();
    first.with_day(u32::from(day).min(last)).unwrap_or(first)
}

fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

/// The first date on or after `from` that matches the rule.
pub fn first_on_or_after(rule: &Rule, from: NaiveDate) -> NaiveDate {
    match rule.freq {
        Freq::Daily => from,
        Freq::Weekly => {
            let want = i64::from(rule.weekday.unwrap_or(1));
            let have = i64::from(from.weekday().number_from_monday());
            from + Duration::days((want - have).rem_euclid(7))
        }
        Freq::Monthly => {
            let day = rule.monthday.unwrap_or(1);
            let this = clamped(month_start(from), day);
            if this >= from {
                this
            } else {
                clamped(month_start(from) + Months::new(1), day)
            }
        }
    }
}

/// The occurrence after `d`, which is itself an occurrence.
pub fn advance(rule: &Rule, d: NaiveDate) -> NaiveDate {
    let n = i64::from(rule.interval);
    match rule.freq {
        Freq::Daily => d + Duration::days(n),
        Freq::Weekly => d + Duration::days(7 * n),
        Freq::Monthly => clamped(
            month_start(d) + Months::new(u32::from(rule.interval)),
            rule.monthday.unwrap_or(1),
        ),
    }
}
