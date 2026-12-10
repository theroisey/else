mod support;

use chrono::{Datelike, Months, NaiveDate};
use roisey_else::auth::Role;
use roisey_else::domain::charges::generate;
use serde_json::{Value, json};
use support::*;

fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap()
}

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
        req("GET", path)
            .cookie(&self.cookie)
            .send(&self.t.router)
            .await
            .1
    }
    fn today(&self) -> NaiveDate {
        today(&self.t.state)
    }
    async fn create(&self, extra: Value) -> Value {
        let mut body = json!({
            "client_id": "A", "name": "Reklam yönetimi", "frequency": "monthly",
            "start_date": month_start(self.today()).to_string(), "amount": 10000, "currency": "EUR",
        });
        for (k, v) in extra.as_object().unwrap() {
            body[k] = v.clone();
        }
        let (s, b) = self.post("/api/services", body).await;
        assert_eq!(s, 200, "{b}");
        b
    }
}

#[tokio::test]
async fn create_monthly_service_generates_past_months() {
    let c = ctx().await;
    let start = month_start(c.today()) - Months::new(2);
    let s = c.create(json!({"start_date": start.to_string()})).await;
    assert_eq!(s["current"]["amount"], 10000);
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM charges").await, 3);
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'service.created'"
        )
        .await,
        1
    );
    let next = month_start(c.today()) + Months::new(1);
    assert_eq!(s["next_charge_date"], next.to_string());
}

#[tokio::test]
async fn price_change_from_next_month() {
    let c = ctx().await;
    let s = c
        .create(json!({"partner_id": c.partner, "partner_share": 3000}))
        .await;
    let id = s["id"].as_str().unwrap();
    let from = (month_start(c.today()) + Months::new(1)).to_string();
    let (st, b) = c
        .post(
            &format!("/api/services/{id}/terms"),
            json!({"effective_from": from, "amount": 12000}),
        )
        .await;
    assert_eq!(st, 200, "{b}");
    assert_eq!(b["terms"].as_array().unwrap().len(), 2);
    assert_eq!(b["current"]["amount"], 10000);
    assert_eq!(b["terms"][1]["partner_share"], 3000, "share kept");
    assert_eq!(b["terms"][1]["currency"], "EUR", "currency kept");
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'service.price_changed'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn pause_blocks_generation_and_resume_skips_paused_time() {
    let c = ctx().await;
    let s = c.create(json!({})).await;
    let id = s["id"].as_str().unwrap().to_owned();
    let (st, b) = c
        .post(
            &format!("/api/services/{id}/status"),
            json!({"status": "paused"}),
        )
        .await;
    assert_eq!((st, b["status"].clone()), (200, json!("paused")));
    assert_eq!(b["next_charge_date"], Value::Null);
    let later = month_start(c.today()) + Months::new(2);
    c.t.state
        .db
        .write(move |tx| generate(tx, later))
        .await
        .unwrap();
    assert_eq!(
        scalar(&c.t.state, "SELECT COUNT(*) FROM charges").await,
        1,
        "no charges while paused"
    );
    let (_, b) = c
        .post(
            &format!("/api/services/{id}/status"),
            json!({"status": "active"}),
        )
        .await;
    assert_eq!(b["status"], "active");
    let gen_through = c.today().format("%Y-%m").to_string();
    assert_eq!(
        text(&c.t.state, "SELECT generated_through FROM services").await,
        gen_through
    );
    let actions = text(
        &c.t.state,
        "SELECT group_concat(action) FROM audit WHERE action LIKE 'service.%'",
    )
    .await;
    assert_eq!(actions, "service.created,service.paused,service.resumed");
}

#[tokio::test]
async fn ended_service_cannot_resume() {
    let c = ctx().await;
    let id = c.create(json!({})).await["id"].as_str().unwrap().to_owned();
    let (_, b) = c
        .post(
            &format!("/api/services/{id}/status"),
            json!({"status": "ended"}),
        )
        .await;
    assert_eq!(b["end_date"], c.today().to_string());
    let (s, b) = c
        .post(
            &format!("/api/services/{id}/status"),
            json!({"status": "active"}),
        )
        .await;
    assert_eq!((s, b), (409, json!({"error": "service_ended"})));
}

#[tokio::test]
async fn validation_codes() {
    let c = ctx().await;
    insert_client(&c.t.state, "Z", "Arşiv").await;
    exec(
        &c.t.state,
        "UPDATE clients SET archived_at = '2026-01-01T00:00:00Z' WHERE id = 'Z'",
    )
    .await;
    let mid = (month_start(c.today()) + chrono::Days::new(14)).to_string();
    let admin2 = insert_user(&c.t.state, "a2@x.test", Role::Admin, None, "active").await;
    let base = json!({"client_id": "A", "name": "S", "frequency": "monthly",
        "start_date": month_start(c.today()).to_string(), "amount": 10000, "currency": "EUR"});
    let cases = [
        (json!({"name": " "}), "name_required"),
        (json!({"currency": "JPY"}), "currency_not_selectable"),
        (json!({"amount": 0}), "amount_invalid"),
        (
            json!({"partner_id": c.partner, "partner_share": 10001}),
            "share_exceeds_amount",
        ),
        (json!({"partner_share": 100}), "partner_required_for_share"),
        (
            json!({"partner_id": admin2, "partner_share": 100}),
            "partner_invalid",
        ),
        (json!({"start_date": mid}), "start_must_be_month_start"),
        (json!({"client_id": "Z"}), "client_archived"),
    ];
    for (patch, code) in cases {
        let mut body = base.clone();
        for (k, v) in patch.as_object().unwrap() {
            body[k] = v.clone();
        }
        assert_eq!(
            c.post("/api/services", body).await,
            (422, json!({"error": code})),
            "{code}"
        );
    }
    let id = c.create(json!({})).await["id"].as_str().unwrap().to_owned();
    let path = format!("/api/services/{id}/terms");
    let start = month_start(c.today());
    for (from, code) in [
        (mid.clone(), "effective_from_must_be_month_start"),
        (
            (start - Months::new(1)).to_string(),
            "effective_from_before_start",
        ),
        (start.to_string(), "effective_from_exists"),
    ] {
        assert_eq!(
            c.post(&path, json!({"effective_from": from, "amount": 5}))
                .await,
            (422, json!({"error": code})),
            "{code}"
        );
    }
}

#[tokio::test]
async fn client_never_sees_partner_share() {
    let c = ctx().await;
    c.create(json!({"partner_id": c.partner, "partner_share": 3000}))
        .await;
    let (cookie, _, _) = login_as(&c.t.state, Role::Client, Some("A")).await;
    let (s, list, _) = req("GET", "/api/services")
        .cookie(&cookie)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);
    let id = list[0]["id"].as_str().unwrap();
    let (_, one, _) = req("GET", &format!("/api/services/{id}"))
        .cookie(&cookie)
        .send(&c.t.router)
        .await;
    for v in [list.to_string(), one.to_string()] {
        assert!(!v.contains("partner"), "{v}");
        assert!(!v.contains("terms"), "{v}");
    }
}

#[tokio::test]
async fn services_hidden_from_other_roles() {
    let c = ctx().await;
    insert_client(&c.t.state, "B", "Beta").await;
    let id = c.create(json!({})).await["id"].as_str().unwrap().to_owned();
    let (pc, _, _) = login_as(&c.t.state, Role::Partner, None).await;
    let (cc, _, _) = login_as(&c.t.state, Role::Client, Some("B")).await;
    for cookie in [pc, cc] {
        let (s, _, _) = req("GET", &format!("/api/services/{id}"))
            .cookie(&cookie)
            .send(&c.t.router)
            .await;
        assert_eq!(s, 404);
        let (_, list, _) = req("GET", "/api/services")
            .cookie(&cookie)
            .send(&c.t.router)
            .await;
        assert_eq!(list, json!([]));
    }
    let _ = c.get("/api/services").await;
}

#[tokio::test]
async fn once_service_paused_before_start_still_bills_after_resume() {
    let c = ctx().await;
    let start = c.today() + chrono::Days::new(40);
    let id = c
        .create(json!({"frequency": "once", "start_date": start.to_string()}))
        .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for status in ["paused", "active"] {
        let (s, b) = c
            .post(
                &format!("/api/services/{id}/status"),
                json!({"status": status}),
            )
            .await;
        assert_eq!(s, 200, "{b}");
    }
    let b = c.get(&format!("/api/services/{id}")).await;
    assert_eq!(b["next_charge_date"], start.to_string());
    c.t.state
        .db
        .write(move |tx| generate(tx, start))
        .await
        .unwrap();
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM charges").await, 1);
}

#[tokio::test]
async fn replaced_partner_never_sees_the_new_partners_terms() {
    let c = ctx().await;
    let (old_cookie, _, old_id) = login_as(&c.t.state, Role::Partner, None).await;
    let start = month_start(c.today()) - Months::new(1);
    let id = c
        .create(
            json!({"start_date": start.to_string(), "partner_id": old_id, "partner_share": 3000}),
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (s, b) = c
        .post(
            &format!("/api/services/{id}/terms"),
            json!({"effective_from": month_start(c.today()).to_string(), "amount": 10000,
                   "partner_id": c.partner, "partner_share": 4000}),
        )
        .await;
    assert_eq!(s, 200, "{b}");
    let (_, detail, _) = req("GET", &format!("/api/services/{id}"))
        .cookie(&old_cookie)
        .send(&c.t.router)
        .await;
    let (_, list, _) = req("GET", "/api/services")
        .cookie(&old_cookie)
        .send(&c.t.router)
        .await;
    for body in [&detail, &list] {
        let text = body.to_string();
        assert!(!text.contains(&c.partner), "new partner id leaked: {text}");
        assert!(!text.contains("4000"), "new share leaked: {text}");
    }
    assert_eq!(
        detail["terms"].as_array().unwrap().len(),
        1,
        "only own terms"
    );
    assert_eq!(detail["current"]["partner_id"], Value::Null);
}

#[tokio::test]
async fn price_change_keeps_a_disabled_partner_already_on_the_service() {
    let c = ctx().await;
    let id = c
        .create(json!({"partner_id": c.partner, "partner_share": 3000}))
        .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    exec(
        &c.t.state,
        "UPDATE users SET status = 'disabled' WHERE role = 'partner'",
    )
    .await;
    let from = (month_start(c.today()) + Months::new(1)).to_string();
    let (s, b) = c
        .post(
            &format!("/api/services/{id}/terms"),
            json!({"effective_from": from, "amount": 12000}),
        )
        .await;
    assert_eq!(s, 200, "{b}");
    let other = insert_user(&c.t.state, "d@x.test", Role::Partner, None, "disabled").await;
    let from = (month_start(c.today()) + Months::new(2)).to_string();
    let (s, b) = c
        .post(
            &format!("/api/services/{id}/terms"),
            json!({"effective_from": from, "amount": 12000, "partner_id": other, "partner_share": 1}),
        )
        .await;
    assert_eq!((s, b), (422, json!({"error": "partner_invalid"})));
}

#[tokio::test]
async fn admin_renames_a_service_and_only_new_charges_use_the_name() {
    let c = ctx().await;
    let id = c.create(json!({})).await["id"].as_str().unwrap().to_owned();
    let issued = text(&c.t.state, "SELECT description FROM charges").await;
    assert!(issued.contains("Reklam yönetimi"), "{issued}");

    let rid_once = rid();
    let rename = |rid_v: String| {
        req("POST", &format!("/api/services/{id}/name"))
            .auth(&c.cookie, &c.csrf)
            .json(json!({"request_id": rid_v, "name": "  Sosyal medya yönetimi  "}))
            .send(&c.t.router)
    };
    let (s, b, _) = rename(rid_once.clone()).await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(b["name"], "Sosyal medya yönetimi");
    // Same request id: same answer, no second audit row.
    let (s, _, _) = rename(rid_once).await;
    assert_eq!(s, 200);
    assert_eq!(
        c.get(&format!("/api/services/{id}")).await["name"],
        "Sosyal medya yönetimi"
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'service.renamed'"
        )
        .await,
        1
    );
    // The charge already issued keeps the name it was issued with.
    assert_eq!(
        text(&c.t.state, "SELECT description FROM charges").await,
        issued
    );
    // The next month's charge carries the new name.
    let later = month_start(c.today()) + Months::new(1);
    c.t.state
        .db
        .write(move |tx| generate(tx, later))
        .await
        .unwrap();
    let newest = text(
        &c.t.state,
        "SELECT description FROM charges ORDER BY period DESC LIMIT 1",
    )
    .await;
    assert!(newest.contains("Sosyal medya yönetimi"), "{newest}");
}

#[tokio::test]
async fn rename_rejects_blank_or_long_names_and_non_admins() {
    let c = ctx().await;
    let id = c.create(json!({})).await["id"].as_str().unwrap().to_owned();
    let path = format!("/api/services/{id}/name");
    let (s, b) = c.post(&path, json!({"name": "   "})).await;
    assert_eq!((s, b["error"].clone()), (422, json!("name_required")));
    let (s, b) = c.post(&path, json!({"name": "x".repeat(101)})).await;
    assert_eq!((s, b["error"].clone()), (422, json!("name_too_long")));
    let (s, _) = c
        .post("/api/services/nope/name", json!({"name": "Yeni"}))
        .await;
    assert_eq!(s, 404);
    let (pc, pcsrf, _) = login_as(&c.t.state, Role::Partner, None).await;
    let (s, _, _) = req("POST", &path)
        .auth(&pc, &pcsrf)
        .json(json!({"request_id": rid(), "name": "Yeni"}))
        .send(&c.t.router)
        .await;
    assert_eq!(s, 403);
    assert_eq!(
        c.get(&format!("/api/services/{id}")).await["name"],
        "Reklam yönetimi"
    );
}
