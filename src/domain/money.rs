//! Money rules (spec §6). Amounts are integer minor units; currencies never mix.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::Serialize;

#[derive(Debug, PartialEq, Eq)]
pub enum MoneyError {
    Invalid,
    Overflow,
}

/// Roisey's cumulative portion of `net_paid` on one charge, rounded half up.
/// Same formula as legacy `allocation::position`.
pub fn roisey_portion(net_paid: i64, amount: i64, partner_share: i64) -> Result<i64, MoneyError> {
    if amount <= 0 || !(0..=amount).contains(&partner_share) || !(0..=amount).contains(&net_paid) {
        return Err(MoneyError::Invalid);
    }
    let total = i128::from(amount);
    let value = i128::from(net_paid)
        .checked_mul(total - i128::from(partner_share))
        .and_then(|v| v.checked_add(total / 2))
        .ok_or(MoneyError::Overflow)?
        / total;
    i64::try_from(value).map_err(|_| MoneyError::Overflow)
}

/// The partner's cumulative earning on one charge: what is left after Roisey's portion.
pub fn partner_earning(net_paid: i64, amount: i64, partner_share: i64) -> Result<i64, MoneyError> {
    Ok(net_paid - roisey_portion(net_paid, amount, partner_share)?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeStatus {
    Cancelled,
    Paid,
    Overdue,
    Partial,
    Pending,
}

impl ChargeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::Paid => "paid",
            Self::Overdue => "overdue",
            Self::Partial => "partial",
            Self::Pending => "pending",
        }
    }
}

/// Computed status, in the demo's `cstate` order.
pub fn charge_status(
    cancelled: bool,
    amount: i64,
    net_paid: i64,
    due: NaiveDate,
    today: NaiveDate,
) -> ChargeStatus {
    if cancelled {
        ChargeStatus::Cancelled
    } else if net_paid >= amount {
        ChargeStatus::Paid
    } else if due < today {
        ChargeStatus::Overdue
    } else if net_paid > 0 {
        ChargeStatus::Partial
    } else {
        ChargeStatus::Pending
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Total {
    pub currency: String,
    pub amount: i64,
}

/// Largest amount a write accepts: 2^53 − 1 minor units, exact in every JSON client.
pub const MAX_AMOUNT: i64 = 9_007_199_254_740_991;

/// True for an amount a money write may store: positive and at most `MAX_AMOUNT`.
pub fn valid_amount(amount: i64) -> bool {
    (1..=MAX_AMOUNT).contains(&amount)
}

/// Sums per currency, drops zero totals, sorts by currency code. Overflow is an error, never a wrap.
pub fn totals<I: IntoIterator<Item = (String, i64)>>(items: I) -> Result<Vec<Total>, MoneyError> {
    let mut map: BTreeMap<String, i64> = BTreeMap::new();
    for (currency, amount) in items {
        let e = map.entry(currency).or_default();
        *e = e.checked_add(amount).ok_or(MoneyError::Overflow)?;
    }
    Ok(map
        .into_iter()
        .filter(|(_, a)| *a != 0)
        .map(|(currency, amount)| Total { currency, amount })
        .collect())
}
