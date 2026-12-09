mod support;

use roisey_else::auth::Role;
use serde_json::json;
use support::*;

async fn admin(t: &TestApp) -> (String, String) {
    let (c, s, _) = login_as(&t.state, Role::Admin, None).await;
    (c, s)
}

#[tokio::test]
async fn admin_creates_renames_and_archives_client() {
    let t = test_app();
    let (cookie, csrf) = admin(&t).await;
    let request_id = rid();
    let (s, created, _) = req("POST", "/api/clients")
        .auth(&cookie, &csrf)
        .json(json!({"request_id": request_id, "name": " Lumen Kozmetik "}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200, "{created}");
    assert_eq!(created["name"], "Lumen Kozmetik");
    let id = created["id"].as_str().unwrap().to_owned();
    let (_, again, _) = req("POST", "/api/clients")
        .auth(&cookie, &csrf)
        .json(json!({"request_id": request_id, "name": "Other"}))
        .send(&t.router)
        .await;
    assert_eq!(again["id"], created["id"]);
    for body in [json!({"name": "Lumen"}), json!({"archived": true})] {
        let mut body = body;
        body["request_id"] = json!(rid());
        let (s, b, _) = req("PATCH", &format!("/api/clients/{id}"))
            .auth(&cookie, &csrf)
            .json(body)
            .send(&t.router)
            .await;
        assert_eq!(s, 200, "{b}");
    }
    let (_, got, _) = req("GET", &format!("/api/clients/{id}"))
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(got["name"], "Lumen");
    assert_eq!(got["archived"], true);
    assert_eq!(
        text(&t.state, "SELECT group_concat(action, ',') FROM (SELECT action FROM audit WHERE entity = 'client' ORDER BY id)").await,
        "client.created,client.updated,client.archived"
    );
}

#[tokio::test]
async fn blank_name_is_422() {
    let t = test_app();
    let (cookie, csrf) = admin(&t).await;
    let (s, b, _) = req("POST", "/api/clients")
        .auth(&cookie, &csrf)
        .json(json!({"request_id": rid(), "name": "  "}))
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (422, json!({"error": "name_required"})));
}

#[tokio::test]
async fn partner_sees_only_shared_clients_by_name() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
    let (cookie, _, pid) = login_as(&t.state, Role::Partner, None).await;
    insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-01-01",
        &[("2026-01-01", 1000, "EUR", Some(&pid), 300)],
    )
    .await;
    insert_service(
        &t.state,
        "B",
        "monthly",
        "2026-01-01",
        &[("2026-01-01", 1000, "EUR", None, 0)],
    )
    .await;
    let (s, list, _) = req("GET", "/api/clients")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let ids: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].clone())
        .collect();
    assert_eq!(ids, vec![json!("A")]);
    let (s, _, _) = req("GET", "/api/clients/B")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 404);
}

#[tokio::test]
async fn client_sees_only_own_firm() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
    let (cookie, _, _) = login_as(&t.state, Role::Client, Some("A")).await;
    let (_, list, _) = req("GET", "/api/clients")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], "A");
    let (s, _, _) = req("GET", "/api/clients/B")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 404);
}

#[tokio::test]
async fn open_totals_are_per_currency() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let eur = insert_charge(&t.state, "A", 10000, "EUR", "2026-01-01", None).await;
    insert_payment(&t.state, &eur, 4000, "2026-01-02").await;
    insert_charge(&t.state, "A", 500, "TRY", "2999-01-01", None).await;
    let (cookie, _) = admin(&t).await;
    let (_, list, _) = req("GET", "/api/clients")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(
        list[0]["open"],
        json!([{"currency": "EUR", "amount": 6000}, {"currency": "TRY", "amount": 500}])
    );
    assert_eq!(
        list[0]["overdue"],
        json!([{"currency": "EUR", "amount": 6000}])
    );
}

#[tokio::test]
async fn non_admin_writes_are_403() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Partner, None).await;
    let (s, _, _) = req("POST", "/api/clients")
        .auth(&cookie, &csrf)
        .json(json!({"request_id": rid(), "name": "X"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 403);
}

#[tokio::test]
async fn currencies_list_marks_selectable() {
    let t = test_app();
    let (cookie, _) = admin(&t).await;
    let (s, list, _) = req("GET", "/api/currencies")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let jpy = list
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["code"] == "JPY")
        .unwrap();
    assert_eq!(
        jpy,
        &json!({"code": "JPY", "exponent": 0, "selectable": false})
    );
    let eur = list
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["code"] == "EUR")
        .unwrap();
    assert_eq!(eur["selectable"], true);
}

#[tokio::test]
async fn archive_and_restore_audit_only_real_changes_and_restore_skips_archived_months() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let (cookie, csrf) = admin(&t).await;
    let svc = insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-01-01",
        &[("2026-01-01", 10000, "EUR", None, 0)],
    )
    .await;
    exec(
        &t.state,
        "UPDATE services SET generated_through = '2026-02'",
    )
    .await;
    for archived in [true, true, false, false] {
        let (s, b, _) = req("PATCH", "/api/clients/A")
            .auth(&cookie, &csrf)
            .json(json!({"request_id": rid(), "archived": archived}))
            .send(&t.router)
            .await;
        assert_eq!(s, 200, "{b}");
    }
    assert_eq!(
        text(&t.state, "SELECT group_concat(action, ',') FROM (SELECT action FROM audit WHERE entity = 'client' ORDER BY id)").await,
        "client.archived,client.restored"
    );
    let current = today(&t.state).format("%Y-%m").to_string();
    assert_eq!(
        text(&t.state, "SELECT generated_through FROM services").await,
        current,
        "restore does not bill the archived months ({svc})"
    );
}
