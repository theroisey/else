mod support;

use roisey_else::auth::Role;
use serde_json::{Value, json};
use support::*;

async fn admin(t: &TestApp) -> (String, String) {
    let (c, s, _) = login_as(&t.state, Role::Admin, None).await;
    (c, s)
}

async fn post(t: &TestApp, a: &(String, String), path: &str, mut body: Value) -> (u16, Value) {
    body["request_id"] = json!(rid());
    let (s, b, _) = req("POST", path)
        .auth(&a.0, &a.1)
        .json(body)
        .send(&t.router)
        .await;
    (s.as_u16(), b)
}

fn expense(title: &str, amount: i64, cur: &str, date: &str, paid: bool) -> Value {
    json!({"title": title, "category": "Altyapı", "amount": amount, "currency": cur, "expense_date": date, "paid": paid})
}

#[tokio::test]
async fn create_and_mark_paid() {
    let t = test_app();
    let a = admin(&t).await;
    let (s, e) = post(
        &t,
        &a,
        "/api/expenses",
        expense("Sunucu", 120000, "TRY", "2026-12-01", false),
    )
    .await;
    assert_eq!(s, 200, "{e}");
    assert_eq!(e["paid"], false);
    let id = e["id"].as_str().unwrap();
    let (s, e) = post(&t, &a, &format!("/api/expenses/{id}/paid"), json!({})).await;
    assert_eq!((s, e["paid"].clone()), (200, json!(true)));
    let (s, _) = post(&t, &a, &format!("/api/expenses/{id}/paid"), json!({})).await;
    assert_eq!(s, 200, "idempotent");
    assert_eq!(
        text(
            &t.state,
            "SELECT group_concat(action) FROM audit WHERE entity = 'expense'"
        )
        .await,
        "expense.created,expense.paid"
    );
}

#[tokio::test]
async fn month_and_unpaid_totals_per_currency() {
    let t = test_app();
    let a = admin(&t).await;
    post(
        &t,
        &a,
        "/api/expenses",
        expense("A", 100, "TRY", "2026-12-01", true),
    )
    .await;
    post(
        &t,
        &a,
        "/api/expenses",
        expense("B", 250, "EUR", "2026-12-15", false),
    )
    .await;
    post(
        &t,
        &a,
        "/api/expenses",
        expense("C", 900, "TRY", "2026-11-30", false),
    )
    .await;
    let (s, v, _) = req("GET", "/api/expenses?month=2026-12")
        .cookie(&a.0)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(
        v["rows"].as_array().unwrap().len(),
        3,
        "rows list everything, newest first"
    );
    assert_eq!(v["rows"][0]["title"], "B");
    assert_eq!(
        v["month_total"],
        json!([{"currency": "EUR", "amount": 250}, {"currency": "TRY", "amount": 100}])
    );
    assert_eq!(
        v["unpaid_total"],
        json!([{"currency": "EUR", "amount": 250}, {"currency": "TRY", "amount": 900}])
    );
}

#[tokio::test]
async fn expenses_hidden_from_partner_and_client() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    for (role, client) in [(Role::Partner, None), (Role::Client, Some("A"))] {
        let (c, s, _) = login_as(&t.state, role, client).await;
        let (st, _, _) = req("GET", "/api/expenses").cookie(&c).send(&t.router).await;
        assert_eq!(st, 404);
        let (st, _) = post(
            &t,
            &(c, s),
            "/api/expenses",
            expense("X", 1, "TRY", "2026-12-01", true),
        )
        .await;
        assert_eq!(st, 404);
    }
}

#[tokio::test]
async fn validation_codes() {
    let t = test_app();
    let a = admin(&t).await;
    let mut no_title = expense(" ", 1, "TRY", "2026-12-01", true);
    assert_eq!(
        post(&t, &a, "/api/expenses", no_title.take()).await,
        (422, json!({"error": "title_required"}))
    );
    let mut no_cat = expense("X", 1, "TRY", "2026-12-01", true);
    no_cat["category"] = json!("");
    assert_eq!(
        post(&t, &a, "/api/expenses", no_cat).await,
        (422, json!({"error": "category_required"}))
    );
    assert_eq!(
        post(
            &t,
            &a,
            "/api/expenses",
            expense("X", 0, "TRY", "2026-12-01", true)
        )
        .await,
        (422, json!({"error": "amount_invalid"}))
    );
    assert_eq!(
        post(
            &t,
            &a,
            "/api/expenses",
            expense("X", 1, "JPY", "2026-12-01", true)
        )
        .await,
        (422, json!({"error": "currency_not_selectable"}))
    );
}
