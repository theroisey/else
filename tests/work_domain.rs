use chrono::NaiveDate;
use roisey_else::domain::work::*;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}
fn rule(freq: Freq, interval: u16, weekday: Option<u8>, monthday: Option<u8>) -> Rule {
    Rule {
        freq,
        interval,
        weekday,
        monthday,
    }
}

#[test]
fn monthday_clamps_without_drift() {
    let r = rule(Freq::Monthly, 1, None, Some(31));
    assert_eq!(first_on_or_after(&r, d("2027-01-15")), d("2027-01-31"));
    assert_eq!(advance(&r, d("2027-01-31")), d("2027-02-28"));
    assert_eq!(advance(&r, d("2027-02-28")), d("2027-03-31"));
    assert_eq!(advance(&r, d("2028-01-31")), d("2028-02-29"));
    let leap = rule(Freq::Monthly, 12, None, Some(29));
    assert_eq!(first_on_or_after(&leap, d("2028-02-01")), d("2028-02-29"));
    assert_eq!(advance(&leap, d("2028-02-29")), d("2029-02-28"));
    assert_eq!(advance(&leap, d("2029-02-28")), d("2030-02-28"));
    assert_eq!(
        first_on_or_after(&rule(Freq::Monthly, 1, None, Some(10)), d("2026-12-11")),
        d("2027-01-10")
    );
    assert_eq!(
        advance(&rule(Freq::Monthly, 13, None, Some(5)), d("2026-12-05")),
        d("2028-01-05")
    );
}

#[test]
fn weekly_and_daily_intervals() {
    let mon = rule(Freq::Weekly, 2, Some(1), None);
    assert_eq!(first_on_or_after(&mon, d("2026-12-09")), d("2026-12-14"));
    assert_eq!(first_on_or_after(&mon, d("2026-12-14")), d("2026-12-14"));
    assert_eq!(advance(&mon, d("2026-12-14")), d("2026-12-28"));
    let sun = rule(Freq::Weekly, 1, Some(7), None);
    assert_eq!(first_on_or_after(&sun, d("2026-12-09")), d("2026-12-13"));
    let daily = rule(Freq::Daily, 3, None, None);
    assert_eq!(first_on_or_after(&daily, d("2026-12-30")), d("2026-12-30"));
    assert_eq!(advance(&daily, d("2026-12-30")), d("2027-01-02"));
}

#[test]
fn invalid_rules() {
    for r in [
        rule(Freq::Daily, 0, None, None),
        rule(Freq::Daily, 366, None, None),
        rule(Freq::Weekly, 1, None, None),
        rule(Freq::Weekly, 1, Some(8), None),
        rule(Freq::Weekly, 1, Some(0), None),
        rule(Freq::Weekly, 1, Some(1), Some(1)),
        rule(Freq::Monthly, 1, None, Some(0)),
        rule(Freq::Monthly, 1, None, Some(32)),
        rule(Freq::Monthly, 1, Some(1), Some(5)),
        rule(Freq::Daily, 1, Some(1), None),
    ] {
        assert_eq!(r.validate(), Err("rule_invalid"), "{r:?}");
    }
    assert_eq!(rule(Freq::Monthly, 365, None, Some(31)).validate(), Ok(()));
    assert_eq!(rule(Freq::Weekly, 1, Some(7), None).validate(), Ok(()));
    assert_eq!(Freq::parse("weekly"), Some(Freq::Weekly));
}
