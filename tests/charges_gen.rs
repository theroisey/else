mod support;

use chrono::NaiveDate;
use roisey_else::auth::Role;
use roisey_else::db::DbError;
use roisey_else::domain::charges::generate;
use support::*;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

async fn run(t: &TestApp, day: &str) -> usize {
    let day = d(day);
    t.state.db.write(move |tx| generate(tx, day)).await.unwrap()
}

/// (period, due_date, amount) of a service's charges, ordered by period.
async fn charges_of(t: &TestApp, service: &str) -> Vec<(Option<String>, String, i64)> {
    let service = service.to_owned();
    t.state
        .db
        .read(move |c| {
            let mut st = c.prepare(
                "SELECT period, due_date, amount FROM charges WHERE service_id = ?1 ORDER BY due_date",
            )?;
            let v = st
                .query_map([&service], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(v)
        })
        .await
        .unwrap()
}

async fn set(t: &TestApp, service: &str, sql: &str) {
    let (service, sql) = (service.to_owned(), sql.to_owned());
    t.state
        .db
        .write(move |tx| Ok::<_, DbError>(tx.execute(&sql, [&service])?))
        .await
        .unwrap();
}

async fn setup() -> TestApp {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    t
}

fn periods(v: &[(Option<String>, String, i64)]) -> Vec<String> {
    v.iter().map(|c| c.0.clone().unwrap()).collect()
}

#[tokio::test]
async fn monthly_service_creates_one_charge_per_month_up_to_today() {
    let t = setup().await;
    let s = insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-09-01",
        &[("2026-09-01", 10000, "EUR", None, 0)],
    )
    .await;
    assert_eq!(run(&t, "2026-12-09").await, 4);
    let ch = charges_of(&t, &s).await;
    assert_eq!(periods(&ch), ["2026-09", "2026-10", "2026-11", "2026-12"]);
    assert_eq!(ch[3].1, "2026-12-01");
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'charge.generated' AND actor_id IS NULL"
        )
        .await,
        4
    );
}

#[tokio::test]
async fn generation_is_idempotent() {
    let t = setup().await;
    insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-09-01",
        &[("2026-09-01", 10000, "EUR", None, 0)],
    )
    .await;
    run(&t, "2026-12-09").await;
    assert_eq!(run(&t, "2026-12-09").await, 0);
}

#[tokio::test]
async fn missed_months_are_filled_after_downtime() {
    let t = setup().await;
    let s = insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-09-01",
        &[("2026-09-01", 10000, "EUR", None, 0)],
    )
    .await;
    run(&t, "2026-09-15").await;
    assert_eq!(run(&t, "2026-12-09").await, 3);
    assert_eq!(
        periods(&charges_of(&t, &s).await),
        ["2026-09", "2026-10", "2026-11", "2026-12"]
    );
}

#[tokio::test]
async fn price_change_applies_from_its_month_only() {
    let t = setup().await;
    let s = insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-09-01",
        &[
            ("2026-09-01", 10000, "EUR", None, 0),
            ("2026-11-01", 12000, "EUR", None, 0),
        ],
    )
    .await;
    run(&t, "2026-12-09").await;
    let amounts: Vec<i64> = charges_of(&t, &s).await.iter().map(|c| c.2).collect();
    assert_eq!(amounts, [10000, 10000, 12000, 12000]);
}

#[tokio::test]
async fn existing_charge_keeps_its_terms() {
    let t = setup().await;
    let s = insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-09-01",
        &[("2026-09-01", 10000, "EUR", None, 0)],
    )
    .await;
    run(&t, "2026-10-09").await;
    set(&t, &s, "INSERT INTO service_terms(id, service_id, effective_from, amount, currency) VALUES ('late', ?1, '2026-10-01', 99999, 'EUR')").await;
    run(&t, "2026-10-20").await;
    let amounts: Vec<i64> = charges_of(&t, &s).await.iter().map(|c| c.2).collect();
    assert_eq!(amounts, [10000, 10000]);
}

#[tokio::test]
async fn paused_month_is_not_backfilled_after_resume() {
    let t = setup().await;
    let s = insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-09-01",
        &[("2026-09-01", 10000, "EUR", None, 0)],
    )
    .await;
    run(&t, "2026-10-20").await;
    set(
        &t,
        &s,
        "UPDATE services SET status = 'paused' WHERE id = ?1",
    )
    .await;
    run(&t, "2026-11-15").await;
    // Resume rule (Task 4): generated_through jumps to the current month.
    set(
        &t,
        &s,
        "UPDATE services SET status = 'active', generated_through = '2026-11' WHERE id = ?1",
    )
    .await;
    run(&t, "2026-12-02").await;
    assert_eq!(
        periods(&charges_of(&t, &s).await),
        ["2026-09", "2026-10", "2026-12"]
    );
}

#[tokio::test]
async fn end_date_stops_generation() {
    let t = setup().await;
    let s = insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-09-01",
        &[("2026-09-01", 10000, "EUR", None, 0)],
    )
    .await;
    set(
        &t,
        &s,
        "UPDATE services SET end_date = '2026-10-31' WHERE id = ?1",
    )
    .await;
    run(&t, "2026-12-09").await;
    assert_eq!(periods(&charges_of(&t, &s).await), ["2026-09", "2026-10"]);
}

#[tokio::test]
async fn once_service_charges_on_start_date_only() {
    let t = setup().await;
    let s = insert_service(
        &t.state,
        "A",
        "once",
        "2026-12-20",
        &[("2026-12-20", 50000, "USD", None, 0)],
    )
    .await;
    run(&t, "2026-12-09").await;
    assert!(charges_of(&t, &s).await.is_empty());
    run(&t, "2026-12-20").await;
    run(&t, "2026-12-21").await;
    let ch = charges_of(&t, &s).await;
    assert_eq!(ch, vec![(None, "2026-12-20".to_owned(), 50000)]);
}

#[tokio::test]
async fn partner_terms_are_copied() {
    let t = setup().await;
    let (_, _, pid) = login_as(&t.state, Role::Partner, None).await;
    insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-12-01",
        &[("2026-12-01", 10000, "EUR", Some(&pid), 3000)],
    )
    .await;
    run(&t, "2026-12-09").await;
    assert_eq!(
        scalar(&t.state, "SELECT COUNT(*) FROM charges WHERE partner_id IS NOT NULL AND partner_share = 3000 AND currency = 'EUR'").await,
        1
    );
}

#[tokio::test]
async fn archived_client_accrues_no_charges() {
    let t = setup().await;
    let s = insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-09-01",
        &[("2026-09-01", 10000, "EUR", None, 0)],
    )
    .await;
    run(&t, "2026-10-20").await;
    exec(
        &t.state,
        "UPDATE clients SET archived_at = '2026-10-21T00:00:00Z' WHERE id = 'A'",
    )
    .await;
    assert_eq!(run(&t, "2026-12-09").await, 0);
    assert_eq!(periods(&charges_of(&t, &s).await), ["2026-09", "2026-10"]);
}
