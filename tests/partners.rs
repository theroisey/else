mod support;

use roisey_else::auth::Role;
use serde_json::{Value, json};
use support::*;

struct Ctx {
    t: TestApp,
    cookie: String,
    csrf: String,
    partner: String,
}

async fn ctx() -> Ctx {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let partner = insert_user(&t.state, "p@x.test", Role::Partner, None, "active").await;
    Ctx {
        t,
        cookie,
        csrf,
        partner,
    }
}

impl Ctx {
    async fn post(&self, path: &str, mut body: Value) -> (u16, Value) {
        body["request_id"] = json!(rid());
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
    fn today(&self) -> String {
        today(&self.t.state).to_string()
    }
    async fn charge(&self, amount: i64, cur: &str, share: i64) -> String {
        insert_charge(
            &self.t.state,
            "A",
            amount,
            cur,
            &self.today(),
            Some((&self.partner, share)),
        )
        .await
    }
    async fn pay(&self, ch: &str, amount: i64) -> String {
        self.post(
            &format!("/api/charges/{ch}/payments"),
            json!({"paid_on": self.today(), "amount": amount}),
        )
        .await;
        let d = self.get(&format!("/api/charges/{ch}")).await;
        d["entries"].as_array().unwrap().last().unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    async fn refund(&self, pid: &str, amount: i64) {
        let (s, b) = self
            .post(
                &format!("/api/payments/{pid}/refunds"),
                json!({"refunded_on": self.today(), "amount": amount, "reason": "x"}),
            )
            .await;
        assert_eq!(s, 200, "{b}");
    }
    async fn moved(&self, direction: &str, amount: i64, cur: &str) -> (u16, Value) {
        self.post(
            "/api/partner-moves",
            json!({"partner_id": self.partner, "direction": direction, "moved_on": self.today(), "amount": amount, "currency": cur}),
        )
        .await
    }
    async fn detail(&self) -> Value {
        self.get(&format!("/api/partners/{}", self.partner)).await
    }
}

fn bal(v: &Value, cur: &str) -> Value {
    v["balances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["currency"] == cur)
        .cloned()
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn earning_follows_payments() {
    let c = ctx().await;
    let ch = c.charge(10000, "EUR", 3000).await;
    c.pay(&ch, 5000).await;
    let d = c.detail().await;
    assert_eq!(
        bal(&d, "EUR"),
        json!({"currency": "EUR", "earning": 1500, "paid_out": 0, "paid_in": 0, "balance": 1500})
    );
}

#[tokio::test]
async fn move_to_partner_reduces_balance() {
    let c = ctx().await;
    let ch = c.charge(10000, "EUR", 3000).await;
    c.pay(&ch, 5000).await;
    let (s, d) = c.moved("roisey_to_partner", 1500, "EUR").await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(bal(&d, "EUR")["balance"], 0);
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'partner_move.created'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn refund_after_payout_turns_balance_negative() {
    let c = ctx().await;
    let ch = c.charge(10000, "EUR", 3000).await;
    let pid = c.pay(&ch, 10000).await;
    c.moved("roisey_to_partner", 3000, "EUR").await;
    c.refund(&pid, 10000).await;
    let d = c.detail().await;
    assert_eq!(bal(&d, "EUR")["earning"], 0);
    assert_eq!(bal(&d, "EUR")["balance"], -3000);
    let refund_line = d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == "refund")
        .unwrap();
    assert_eq!(refund_line["earning"], -3000);
}

#[tokio::test]
async fn balances_are_per_currency() {
    let c = ctx().await;
    let e = c.charge(10000, "EUR", 3000).await;
    let u = c.charge(20000, "USD", 5000).await;
    c.pay(&e, 10000).await;
    c.pay(&u, 10000).await;
    let d = c.detail().await;
    assert_eq!(d["balances"].as_array().unwrap().len(), 2);
    assert_eq!(bal(&d, "EUR")["balance"], 3000);
    assert_eq!(bal(&d, "USD")["balance"], 2500);
    let list = c.get("/api/partners").await;
    assert_eq!(list[0]["balances"], d["balances"]);
    assert_eq!(list[0]["clients"], json!(["Alfa"]));
}

#[tokio::test]
async fn ledger_lines_sum_to_balance() {
    let c = ctx().await;
    let a = c.charge(70000, "EUR", 50000).await;
    let b = c.charge(333, "EUR", 111).await;
    let p1 = c.pay(&a, 34999).await;
    c.pay(&a, 2).await;
    c.pay(&b, 333).await;
    c.refund(&p1, 1).await;
    c.moved("roisey_to_partner", 1000, "EUR").await;
    c.moved("partner_to_roisey", 7, "EUR").await;
    let d = c.detail().await;
    let sum: i64 = d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["earning"].as_i64().unwrap() - l["moved"].as_i64().unwrap())
        .sum();
    assert_eq!(json!(sum), bal(&d, "EUR")["balance"]);
}

#[tokio::test]
async fn partner_sees_only_self() {
    let c = ctx().await;
    let other = insert_user(&c.t.state, "o@x.test", Role::Partner, None, "active").await;
    let (pc, _, me) = login_as(&c.t.state, Role::Partner, None).await;
    let (s, _, _) = req("GET", &format!("/api/partners/{me}"))
        .cookie(&pc)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200);
    let (s, _, _) = req("GET", &format!("/api/partners/{other}"))
        .cookie(&pc)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 404);
    let (s, _, _) = req("GET", "/api/partners")
        .cookie(&pc)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 404);
    let (cc, _, _) = login_as(&c.t.state, Role::Client, Some("A")).await;
    let (s, _, _) = req("GET", &format!("/api/partners/{other}"))
        .cookie(&cc)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 404);
}

#[tokio::test]
async fn cancelled_charge_contributes_nothing() {
    let c = ctx().await;
    let ch = c.charge(10000, "EUR", 3000).await;
    let pid = c.pay(&ch, 10000).await;
    c.refund(&pid, 10000).await;
    c.post(&format!("/api/charges/{ch}/cancel"), json!({}))
        .await;
    let d = c.detail().await;
    assert_eq!(d["balances"], json!([]));
    assert_eq!(d["lines"], json!([]));
}

#[tokio::test]
async fn move_validation() {
    let c = ctx().await;
    assert_eq!(
        c.moved("roisey_to_partner", 1, "JPY").await,
        (422, json!({"error": "currency_not_selectable"}))
    );
    assert_eq!(
        c.moved("roisey_to_partner", 0, "EUR").await,
        (422, json!({"error": "amount_invalid"}))
    );
    let (s, b) = c
        .post("/api/partner-moves", json!({"partner_id": "nobody", "direction": "roisey_to_partner", "moved_on": c.today(), "amount": 1, "currency": "EUR"}))
        .await;
    assert_eq!((s, b), (422, json!({"error": "partner_invalid"})));
}

#[tokio::test]
async fn same_instant_payment_and_refund_never_break_the_ledger() {
    let c = ctx().await;
    let ch = c.charge(10000, "EUR", 3000).await;
    // Same date and same second: a refund row may sort before its payment.
    exec(&c.t.state, "INSERT INTO payments(id, charge_id, paid_on, amount, created_at) SELECT 'zz', id, '2026-01-01', 10000, '2026-01-01T00:00:00Z' FROM charges").await;
    exec(&c.t.state, "INSERT INTO refunds(id, payment_id, refunded_on, amount, reason, created_at) VALUES ('aa', 'zz', '2026-01-01', 4000, 'x', '2026-01-01T00:00:00Z')").await;
    let d = c.detail().await;
    assert_eq!(bal(&d, "EUR")["earning"], 1800);
    let _ = ch;
}

#[tokio::test]
async fn handed_over_service_is_marked_former() {
    use chrono::{Datelike, Months};
    let c = ctx().await;
    let other = insert_user(&c.t.state, "q@x.test", Role::Partner, None, "active").await;
    let this = today(&c.t.state).with_day(1).unwrap();
    let last = (this - Months::new(1)).to_string();
    let this = this.to_string();
    insert_service(
        &c.t.state,
        "A",
        "monthly",
        &last,
        &[
            (&last, 10000, "EUR", Some(&c.partner), 3000),
            (&this, 10000, "EUR", Some(&other), 4000),
        ],
    )
    .await;
    let mine = c.detail().await;
    assert_eq!(mine["services"][0]["former"], true);
    assert_eq!(mine["services"][0]["partner_share"], 3000);
    let theirs = c.get(&format!("/api/partners/{other}")).await;
    assert_eq!(theirs["services"][0]["former"], false);
}

#[tokio::test]
async fn move_amount_above_safe_integer_is_422() {
    let c = ctx().await;
    assert_eq!(
        c.moved("roisey_to_partner", 9_007_199_254_740_992, "EUR")
            .await,
        (422, json!({"error": "amount_invalid"}))
    );
}
