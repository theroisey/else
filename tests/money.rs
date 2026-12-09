use chrono::NaiveDate;
use roisey_else::domain::money::{
    ChargeStatus, MoneyError, charge_status, partner_earning, roisey_portion, totals,
};

#[test]
fn roisey_portion_matches_legacy_half_up() {
    // Legacy consulting fixture: total 70000, roise_share 20000 (partner_share 50000).
    assert_eq!(roisey_portion(1, 70000, 50000).unwrap(), 0);
    assert_eq!(roisey_portion(2, 70000, 50000).unwrap(), 1);
    for paid in [0, 1, 2, 3, 34999, 35000, 69999, 70000] {
        let r = roisey_portion(paid, 70000, 50000).unwrap();
        let e = partner_earning(paid, 70000, 50000).unwrap();
        assert_eq!(r + e, paid);
        assert!(r <= 20000 && e <= 50000);
    }
}

#[test]
fn wide_intermediates_do_not_overflow() {
    assert_eq!(roisey_portion(i64::MAX, i64::MAX, 0).unwrap(), i64::MAX);
    assert_eq!(
        partner_earning(i64::MAX, i64::MAX, i64::MAX).unwrap(),
        i64::MAX
    );
}

#[test]
fn invalid_inputs_are_rejected() {
    assert!(roisey_portion(1, 0, 0).is_err());
    assert!(roisey_portion(-1, 100, 10).is_err());
    assert!(roisey_portion(101, 100, 10).is_err());
    assert!(roisey_portion(50, 100, 101).is_err());
}

#[test]
fn cumulative_refund_reduces_earning() {
    assert_eq!(partner_earning(1000, 1000, 300).unwrap(), 300);
    assert_eq!(partner_earning(600, 1000, 300).unwrap(), 180);
}

#[test]
fn status_order_follows_spec() {
    let d = |s| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    let today = d("2026-12-09");
    assert_eq!(
        charge_status(true, 100, 100, d("2026-12-01"), today),
        ChargeStatus::Cancelled
    );
    assert_eq!(
        charge_status(false, 100, 100, d("2026-11-01"), today),
        ChargeStatus::Paid
    );
    assert_eq!(
        charge_status(false, 100, 40, d("2026-12-08"), today),
        ChargeStatus::Overdue
    );
    assert_eq!(
        charge_status(false, 100, 40, d("2026-12-09"), today),
        ChargeStatus::Partial
    );
    assert_eq!(
        charge_status(false, 100, 0, d("2026-12-09"), today),
        ChargeStatus::Pending
    );
}

#[test]
fn totals_never_mix_currencies() {
    let t = totals([
        ("EUR".into(), 100),
        ("TRY".into(), 5),
        ("EUR".into(), 50),
        ("USD".into(), 0),
    ])
    .unwrap();
    assert_eq!(
        serde_json::to_value(&t).unwrap(),
        serde_json::json!([{"currency": "EUR", "amount": 150}, {"currency": "TRY", "amount": 5}])
    );
}

#[test]
fn totals_report_overflow_instead_of_wrapping() {
    assert_eq!(
        totals([("EUR".into(), i64::MAX), ("EUR".into(), 1)]),
        Err(MoneyError::Overflow)
    );
}
