mod support;

use chrono::Days;
use roisey_else::auth::Role;
use roisey_else::error::ApiError;
use roisey_else::routes::charges::insert_payment;
use serde_json::{Value, json};
use support::*;

struct Ctx {
    t: TestApp,
    cookie: String,
    csrf: String,
    admin: String,
}

async fn ctx() -> Ctx {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
    let (cookie, csrf, admin) = login_as(&t.state, Role::Admin, None).await;
    Ctx {
        t,
        cookie,
        csrf,
        admin,
    }
}

impl Ctx {
    async fn post(&self, path: &str, mut body: Value) -> (u16, Value) {
        if body.get("request_id").is_none() {
            body["request_id"] = json!(rid());
        }
        let (s, b, _) = req("POST", path)
            .auth(&self.cookie, &self.csrf)
            .json(body)
            .send(&self.t.router)
            .await;
        (s.as_u16(), b)
    }
    async fn get(&self, path: &str) -> Value {
        let (s, b, _) = req("GET", path)
            .cookie(&self.cookie)
            .send(&self.t.router)
            .await;
        assert_eq!(s, 200, "{b}");
        b
    }
    fn day(&self, offset: i64) -> String {
        let t = today(&self.t.state);
        if offset >= 0 {
            t + Days::new(offset as u64)
        } else {
            t - Days::new((-offset) as u64)
        }
        .to_string()
    }
    async fn pay(&self, charge: &str, amount: i64) -> (u16, Value) {
        self.post(
            &format!("/api/charges/{charge}/payments"),
            json!({"paid_on": self.day(0), "amount": amount}),
        )
        .await
    }
}

#[tokio::test]
async fn pay_partially_then_fully() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    let (s, b) = c.pay(&ch, 4000).await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(
        (
            b["status"].clone(),
            b["remaining"].clone(),
            b["net_paid"].clone()
        ),
        (json!("partial"), json!(6000), json!(4000))
    );
    let (_, b) = c.pay(&ch, 6000).await;
    assert_eq!(b["status"], "paid");
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'payment.created'"
        )
        .await,
        2
    );
}

#[tokio::test]
async fn overpay_is_409_not_500() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    assert_eq!(c.pay(&ch, 6000).await.0, 200);
    assert_eq!(
        c.pay(&ch, 6000).await,
        (409, json!({"error": "exceeds_remaining"}))
    );
    // Race path: no pre-check, the trigger answers.
    let admin = c.admin.clone();
    let today = today(&c.t.state);
    let r =
        c.t.state
            .db
            .write(move |tx| {
                Ok::<_, roisey_else::db::DbError>(insert_payment(tx, &admin, &ch, today, 6000))
            })
            .await
            .unwrap();
    assert!(
        matches!(r, Err(ApiError::Conflict("exceeds_remaining"))),
        "{r:?}"
    );
}

#[tokio::test]
async fn refund_reduces_net_paid_and_needs_reason() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    c.pay(&ch, 4000).await;
    let detail = c.get(&format!("/api/charges/{ch}")).await;
    let pid = detail["entries"][0]["id"].as_str().unwrap().to_owned();
    let path = format!("/api/payments/{pid}/refunds");
    assert_eq!(
        c.post(
            &path,
            json!({"refunded_on": c.day(0), "amount": 1000, "reason": " "})
        )
        .await,
        (422, json!({"error": "reason_required"}))
    );
    let (s, b) = c
        .post(
            &path,
            json!({"refunded_on": c.day(0), "amount": 1000, "reason": "Hatalı"}),
        )
        .await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(b["net_paid"], 3000);
    assert_eq!(
        c.post(
            &path,
            json!({"refunded_on": c.day(0), "amount": 3001, "reason": "x"})
        )
        .await,
        (409, json!({"error": "exceeds_payment"}))
    );
    let detail = c.get(&format!("/api/charges/{ch}")).await;
    assert_eq!(detail["entries"][1]["kind"], "refund");
    assert_eq!(detail["entries"][1]["reason"], "Hatalı");
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'refund.created'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn future_dates_are_rejected() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    assert_eq!(
        c.post(
            &format!("/api/charges/{ch}/payments"),
            json!({"paid_on": c.day(1), "amount": 1})
        )
        .await,
        (422, json!({"error": "date_in_future"}))
    );
    assert_eq!(
        c.post(
            &format!("/api/charges/{ch}/payments"),
            json!({"paid_on": c.day(0), "amount": 0})
        )
        .await,
        (422, json!({"error": "amount_invalid"}))
    );
}

#[tokio::test]
async fn cancel_only_with_zero_net_paid() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    c.pay(&ch, 4000).await;
    let cancel = format!("/api/charges/{ch}/cancel");
    assert_eq!(
        c.post(&cancel, json!({})).await,
        (409, json!({"error": "charge_has_payments"}))
    );
    let pid = c.get(&format!("/api/charges/{ch}")).await["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    c.post(
        &format!("/api/payments/{pid}/refunds"),
        json!({"refunded_on": c.day(0), "amount": 4000, "reason": "İade"}),
    )
    .await;
    let (s, b) = c.post(&cancel, json!({})).await;
    assert_eq!(
        (s, b["status"].clone(), b["remaining"].clone()),
        (200, json!("cancelled"), json!(0))
    );
    assert_eq!(
        c.post(&cancel, json!({})).await,
        (409, json!({"error": "charge_cancelled"}))
    );
    assert_eq!(
        c.pay(&ch, 1).await,
        (409, json!({"error": "charge_cancelled"}))
    );
}

#[tokio::test]
async fn status_filter_and_remaining_totals() {
    let c = ctx().await;
    insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    insert_charge(&c.t.state, "B", 700, "TRY", &c.day(5), None).await;
    let paid = insert_charge(&c.t.state, "A", 100, "EUR", &c.day(5), None).await;
    c.pay(&paid, 100).await;
    let all = c.get("/api/charges").await;
    assert_eq!(all["rows"].as_array().unwrap().len(), 2, "default is open");
    assert_eq!(
        all["remaining"],
        json!([{"currency": "EUR", "amount": 10000}, {"currency": "TRY", "amount": 700}])
    );
    let tr = c.get("/api/charges?currency=TRY").await;
    assert_eq!(tr["rows"].as_array().unwrap().len(), 1);
    assert_eq!(
        c.get("/api/charges?status=paid").await["rows"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        c.get("/api/charges?status=all").await["rows"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        c.get("/api/charges?client_id=B").await["rows"][0]["client_name"],
        "Beta"
    );
}

#[tokio::test]
async fn overdue_status() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(-1), None).await;
    assert_eq!(
        c.get(&format!("/api/charges/{ch}")).await["status"],
        "overdue"
    );
    assert_eq!(
        c.get("/api/charges?status=overdue").await["rows"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn manual_charge_is_created_without_partner() {
    let c = ctx().await;
    let (s, b) = c
        .post("/api/charges", json!({"client_id": "A", "description": "Ek tasarım", "amount": 25000, "currency": "USD", "due_date": c.day(3)}))
        .await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(
        (
            b["service_id"].clone(),
            b["partner_id"].clone(),
            b["status"].clone()
        ),
        (Value::Null, Value::Null, json!("pending"))
    );
    assert_eq!(
        c.post("/api/charges", json!({"client_id": "A", "description": "x", "amount": 1, "currency": "KWD", "due_date": c.day(3)})).await,
        (422, json!({"error": "currency_not_selectable"}))
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'charge.created'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn repeated_request_id_does_not_double_pay() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    let rq = rid();
    for _ in 0..2 {
        let (s, _) = c
            .post(
                &format!("/api/charges/{ch}/payments"),
                json!({"request_id": rq, "paid_on": c.day(0), "amount": 100}),
            )
            .await;
        assert_eq!(s, 200);
    }
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM payments").await, 1);
}

#[tokio::test]
async fn charges_hidden_from_other_roles() {
    let c = ctx().await;
    let (pc, _, pid) = login_as(&c.t.state, Role::Partner, None).await;
    let mine = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), Some((&pid, 3000))).await;
    let other = insert_charge(&c.t.state, "A", 500, "EUR", &c.day(5), None).await;
    let (_, list, _) = req("GET", "/api/charges")
        .cookie(&pc)
        .send(&c.t.router)
        .await;
    assert_eq!(list["rows"].as_array().unwrap().len(), 1);
    assert_eq!(list["rows"][0]["partner_share"], 3000);
    let (s, _, _) = req("GET", &format!("/api/charges/{other}"))
        .cookie(&pc)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 404);

    let (cc, _, _) = login_as(&c.t.state, Role::Client, Some("A")).await;
    let (_, list, _) = req("GET", "/api/charges?status=all")
        .cookie(&cc)
        .send(&c.t.router)
        .await;
    assert_eq!(list["rows"].as_array().unwrap().len(), 2);
    let (_, one, _) = req("GET", &format!("/api/charges/{mine}"))
        .cookie(&cc)
        .send(&c.t.router)
        .await;
    for v in [list.to_string(), one.to_string()] {
        assert!(!v.contains("partner"), "{v}");
    }
    let (cb, _, _) = login_as(&c.t.state, Role::Client, Some("B")).await;
    let (s, _, _) = req("GET", &format!("/api/charges/{mine}"))
        .cookie(&cb)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 404);
}

#[tokio::test]
async fn client_payment_history_lists_payments_and_refunds() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    c.pay(&ch, 4000).await;
    let pid = c.get(&format!("/api/charges/{ch}")).await["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    c.post(
        &format!("/api/payments/{pid}/refunds"),
        json!({"refunded_on": c.day(0), "amount": 500, "reason": "x"}),
    )
    .await;
    let (cc, _, _) = login_as(&c.t.state, Role::Client, Some("A")).await;
    let (s, list, _) = req("GET", "/api/payments")
        .cookie(&cc)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200);
    let kinds: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["kind"].clone(), e["amount"].clone()))
        .collect();
    assert!(
        kinds.contains(&(json!("payment"), json!(4000)))
            && kinds.contains(&(json!("refund"), json!(500))),
        "{list}"
    );
    assert!(
        !list.to_string().contains("reason"),
        "client history carries no refund reason"
    );
}

#[tokio::test]
async fn view_as_cannot_pay() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    let client_user = insert_user(&c.t.state, "c@x.test", Role::Client, Some("A"), "active").await;
    let (s, _, _) = req("POST", "/api/view-as")
        .auth(&c.cookie, &c.csrf)
        .json(json!({"user_id": client_user}))
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(c.pay(&ch, 1).await, (403, json!({"error": "read_only"})));
}

#[tokio::test]
async fn refund_cannot_predate_its_payment() {
    let c = ctx().await;
    let ch = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(-10), None).await;
    let (s, b) = c
        .post(
            &format!("/api/charges/{ch}/payments"),
            json!({"paid_on": c.day(-2), "amount": 5000}),
        )
        .await;
    assert_eq!(s, 200, "{b}");
    let pid = c.get(&format!("/api/charges/{ch}")).await["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/api/payments/{pid}/refunds");
    assert_eq!(
        c.post(
            &path,
            json!({"refunded_on": c.day(-5), "amount": 100, "reason": "x"})
        )
        .await,
        (422, json!({"error": "refund_before_payment"}))
    );
    let (s, b) = c
        .post(
            &path,
            json!({"refunded_on": c.day(-2), "amount": 100, "reason": "x"}),
        )
        .await;
    assert_eq!(s, 200, "{b}");
}

#[tokio::test]
async fn amounts_above_safe_integer_are_422() {
    let c = ctx().await;
    let too_big = 9_007_199_254_740_992_i64;
    assert_eq!(
        c.post("/api/charges", json!({"client_id": "A", "description": "x", "amount": too_big, "currency": "EUR", "due_date": c.day(0)})).await,
        (422, json!({"error": "amount_invalid"}))
    );
    assert_eq!(
        c.post("/api/services", json!({"client_id": "A", "name": "x", "frequency": "once", "start_date": c.day(5), "amount": too_big, "currency": "EUR"})).await,
        (422, json!({"error": "amount_invalid"}))
    );
    assert_eq!(
        c.post("/api/expenses", json!({"title": "x", "category": "Diğer", "client_id": null, "amount": too_big, "currency": "EUR", "expense_date": c.day(0), "paid": false})).await,
        (422, json!({"error": "amount_invalid"}))
    );
    let (s, b) = c
        .post("/api/charges", json!({"client_id": "A", "description": "x", "amount": too_big - 1, "currency": "EUR", "due_date": c.day(0)}))
        .await;
    assert_eq!(s, 200, "{b}");
}

#[tokio::test]
async fn admin_payment_history_filters_by_month() {
    let c = ctx().await;
    let a = insert_charge(&c.t.state, "A", 10000, "EUR", &c.day(5), None).await;
    let b = insert_charge(&c.t.state, "B", 5000, "TRY", &c.day(5), None).await;
    c.pay(&a, 4000).await;
    c.pay(&b, 5000).await;
    let month = &c.day(0)[..7];
    let list = c.get(&format!("/api/payments?month={month}")).await;
    let mut got: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["currency"].as_str().unwrap().to_owned(),
                e["amount"].as_i64().unwrap(),
            )
        })
        .collect();
    got.sort();
    assert_eq!(got, [("EUR".to_owned(), 4000), ("TRY".to_owned(), 5000)]);
    let none = c.get("/api/payments?month=1999-01").await;
    assert_eq!(none, json!([]));
    let (pc, _, _) = login_as(&c.t.state, Role::Partner, None).await;
    let (s, _, _) = req("GET", "/api/payments")
        .cookie(&pc)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 404);
}
