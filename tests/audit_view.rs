mod support;

use roisey_else::auth::Role;
use serde_json::{Value, json};
use support::*;

async fn sql(t: &TestApp, s: String) {
    exec(&t.state, Box::leak(s.into_boxed_str())).await;
}

async fn get(t: &TestApp, who: &(String, String, String), path: &str) -> (u16, Value) {
    let (s, b, _) = req("GET", path).cookie(&who.0).send(&t.router).await;
    (s.as_u16(), b)
}

async fn audit(t: &TestApp, actor: Option<&str>, action: &str, entity: &str, id: &str) {
    let actor = actor.map(|a| format!("'{a}'")).unwrap_or("NULL".into());
    sql(t, format!("INSERT INTO audit(actor_id, action, entity, entity_id) VALUES ({actor}, '{action}', '{entity}', '{id}')")).await;
}

#[tokio::test]
async fn audit_lists_newest_first_with_subjects() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa Kozmetik").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    exec(&t.state, "DELETE FROM audit").await;
    let (rid, _) = insert_request(&t.state, "A", "dev", None, None).await;
    audit(&t, Some(&admin.2), "client.created", "client", "A").await;
    audit(&t, Some(&admin.2), "request.created", "request", &rid).await;
    audit(&t, None, "request.auto_approved", "request", &rid).await;
    let (s, b) = get(&t, &admin, "/api/audit").await;
    assert_eq!(s, 200, "{b}");
    let items = b["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["action"], "request.auto_approved");
    assert_eq!(items[0]["actor_name"], Value::Null);
    assert_eq!(items[1]["subject"], "#1000");
    assert_eq!(items[1]["client_name"], "Alfa Kozmetik");
    assert_eq!(items[1]["actor_id"], json!(admin.2));
    assert!(items[1]["actor_name"].is_string());
    assert_eq!(items[2]["subject"], "Alfa Kozmetik");
    assert_eq!(items[2]["client_id"], "A");
    assert_eq!(b["next"], Value::Null);
}

#[tokio::test]
async fn audit_filters_by_client_and_pages() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    exec(&t.state, "DELETE FROM audit").await;
    let client_user = insert_user(&t.state, "c@x.test", Role::Client, Some("B"), "active").await;
    for _ in 0..105 {
        audit(&t, Some(&admin.2), "client.updated", "client", "A").await;
    }
    audit(&t, Some(&admin.2), "user.invited", "user", &client_user).await;
    let (_, b) = get(&t, &admin, "/api/audit?client_id=B").await;
    let items = b["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["subject"], "Test User");
    assert_eq!(items[0]["client_name"], "Beta");
    let (_, b) = get(&t, &admin, "/api/audit?client_id=A").await;
    assert_eq!(b["items"].as_array().unwrap().len(), 100);
    let next = b["next"].as_i64().unwrap();
    let (_, b) = get(&t, &admin, &format!("/api/audit?client_id=A&before={next}")).await;
    assert_eq!(b["items"].as_array().unwrap().len(), 5);
    assert_eq!(b["next"], Value::Null);
}

#[tokio::test]
async fn audit_lists_rows_without_subject() {
    let t = test_app();
    let admin = login_as(&t.state, Role::Admin, None).await;
    let partner = login_as(&t.state, Role::Partner, None).await;
    exec(&t.state, "DELETE FROM audit").await;
    audit(&t, Some(&admin.2), "task.created", "task", "gone").await;
    audit(
        &t,
        Some(&admin.2),
        "settings.updated",
        "settings",
        "auto_approve_days",
    )
    .await;
    sql(&t, format!("INSERT INTO audit(actor_id, view_as, action, entity, entity_id) VALUES ('{}', '{}', 'view_as.started', 'user', '{}')", admin.2, partner.2, partner.2)).await;
    let (s, b) = get(&t, &admin, "/api/audit").await;
    assert_eq!(s, 200, "{b}");
    let items = b["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert!(items[0]["view_as_name"].is_string());
    assert_eq!(items[1]["subject"], Value::Null);
    assert_eq!(items[2]["subject"], Value::Null);
    assert_eq!(items[2]["client_id"], Value::Null);
}

#[tokio::test]
async fn audit_is_admin_only() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let partner = login_as(&t.state, Role::Partner, None).await;
    let client = login_as(&t.state, Role::Client, Some("A")).await;
    assert_eq!(get(&t, &partner, "/api/audit").await.0, 404);
    assert_eq!(get(&t, &client, "/api/audit").await.0, 404);
}

#[tokio::test]
async fn audit_client_filter_finds_payments_and_refunds() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    let ch = insert_charge(&t.state, "B", 10000, "EUR", "2026-12-01", None).await;
    let (s, b, _) = req("POST", &format!("/api/charges/{ch}/payments"))
        .auth(&admin.0, &admin.1)
        .json(json!({"request_id": rid(), "paid_on": "2026-12-01", "amount": 4000}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200, "{b}");
    let pid = b["entries"][0]["id"].as_str().unwrap().to_owned();
    let (s, _, _) = req("POST", &format!("/api/payments/{pid}/refunds"))
        .auth(&admin.0, &admin.1)
        .json(
            json!({"request_id": rid(), "refunded_on": "2026-12-02", "amount": 500, "reason": "x"}),
        )
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let (_, b) = get(&t, &admin, "/api/audit?client_id=B").await;
    let actions: Vec<_> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["action"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(actions, ["refund.created", "payment.created"]);
    let (_, b) = get(&t, &admin, "/api/audit?client_id=A").await;
    assert_eq!(b["items"].as_array().unwrap().len(), 0);
}
