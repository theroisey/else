mod support;

use roisey_else::auth::Role;
use serde_json::{Value, json};
use support::*;

const PNG: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89";

/// (cookie, csrf, user id)
type Who = (String, String, String);

struct Ctx {
    t: TestApp,
    admin: Who,
    client: Who,
    partner: Who,
    stranger: Who,
}

async fn ctx() -> Ctx {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    let client = login_as(&t.state, Role::Client, Some("A")).await;
    let partner = login_as(&t.state, Role::Partner, None).await;
    let stranger = login_as(&t.state, Role::Partner, None).await;
    insert_service(
        &t.state,
        "A",
        "monthly",
        "2026-01-01",
        &[("2026-01-01", 1000, "EUR", Some(&partner.2), 100)],
    )
    .await;
    Ctx {
        t,
        admin,
        client,
        partner,
        stranger,
    }
}

impl Ctx {
    async fn post(&self, who: &Who, path: &str, mut body: Value) -> (u16, Value) {
        if body.get("request_id").is_none() {
            body["request_id"] = json!(rid());
        }
        let (s, b, _) = req("POST", path)
            .auth(&who.0, &who.1)
            .json(body)
            .send(&self.t.router)
            .await;
        (s.as_u16(), b)
    }
    async fn get(&self, who: &Who, path: &str) -> (u16, Value) {
        let (s, b, _) = req("GET", path).cookie(&who.0).send(&self.t.router).await;
        (s.as_u16(), b)
    }
    async fn open(&self, who: &Who, extra: Value) -> (u16, Value) {
        let mut body = json!({"client_id": "A", "target": "dev", "title": "Ödeme sayfası açılmıyor",
            "type": "bug", "priority": "urgent", "description": "Sepette hata veriyor.", "file_ids": []});
        for (k, v) in extra.as_object().unwrap() {
            body[k] = v.clone();
        }
        self.post(who, "/api/requests", body).await
    }
}

#[tokio::test]
async fn numbers_start_at_1000_and_continue_after_import() {
    let c = ctx().await;
    let (s, r) = c.open(&c.client, json!({})).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["number"], 1000);
    assert_eq!(r["status"], "new");
    assert_eq!(r["items"][0]["kind"], "message");
    assert_eq!(r["items"][0]["body"], "Sepette hata veriyor.");
    exec(&c.t.state, "INSERT INTO requests(id, number, client_id, target, title, type) VALUES ('old', 1500, 'A', 'dev', 'Eski', 'bug')").await;
    assert_eq!(c.open(&c.admin, json!({})).await.1["number"], 1501);
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'request.created'"
        )
        .await,
        2
    );
}

#[tokio::test]
async fn client_opens_for_own_firm_only() {
    let c = ctx().await;
    assert_eq!(c.open(&c.client, json!({"client_id": "B"})).await.0, 404);
    assert_eq!(
        c.open(&c.stranger, json!({})).await.0,
        404,
        "partner without client A"
    );
}

#[tokio::test]
async fn validation_codes() {
    let c = ctx().await;
    assert_eq!(
        c.open(&c.admin, json!({"title": " "})).await,
        (422, json!({"error": "title_required"}))
    );
    assert_eq!(
        c.open(&c.admin, json!({"description": ""})).await,
        (422, json!({"error": "description_required"}))
    );
    exec(
        &c.t.state,
        "UPDATE clients SET archived_at = '2026-01-01T00:00:00Z' WHERE id = 'B'",
    )
    .await;
    assert_eq!(
        c.open(&c.admin, json!({"client_id": "B"})).await,
        (422, json!({"error": "client_archived"}))
    );
}

#[tokio::test]
async fn partner_target_must_share_a_service() {
    let c = ctx().await;
    let (s, r) = c
        .open(
            &c.client,
            json!({"target": "partner", "partner_id": c.partner.2}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(
        (r["partner_id"].clone(), r["assignee_id"].clone()),
        (json!(c.partner.2), json!(c.partner.2))
    );
    assert_eq!(
        c.open(
            &c.client,
            json!({"target": "partner", "partner_id": c.stranger.2})
        )
        .await,
        (422, json!({"error": "partner_invalid"}))
    );
    assert_eq!(
        c.open(&c.client, json!({"target": "partner"})).await,
        (422, json!({"error": "partner_invalid"}))
    );
    let (_, targets) = c.get(&c.client, "/api/request-targets?client_id=A").await;
    let names: Vec<&str> = targets
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(names, [c.partner.2.as_str()]);
    assert_eq!(
        c.get(&c.client, "/api/request-targets?client_id=B").await.0,
        404
    );
}

#[tokio::test]
async fn opening_attaches_files_and_notifies() {
    let c = ctx().await;
    let (_, f) = upload(&c.t, &c.client.0, &c.client.1, "A", "ekran.png", PNG).await;
    let (s, r) = c.open(&c.client, json!({"file_ids": [f["id"]]})).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["items"][0]["files"][0]["name"], "ekran.png");
    assert_eq!(text(&c.t.state, "SELECT kind FROM notifications WHERE user_id IN (SELECT id FROM users WHERE role = 'admin')").await, "created");
    assert_eq!(
        scalar(&c.t.state, "SELECT COUNT(*) FROM notifications WHERE user_id IN (SELECT id FROM users WHERE role = 'client')").await,
        0,
        "the opener is not notified"
    );
    let (_, files) = c.get(&c.admin, "/api/files?client_id=A").await;
    assert_eq!(files[0]["request_number"], 1000);
}

#[tokio::test]
async fn foreign_or_reused_staged_file_is_422() {
    let c = ctx().await;
    let (_, mine) = upload(&c.t, &c.client.0, &c.client.1, "A", "a.png", PNG).await;
    let (_, admins) = upload(&c.t, &c.admin.0, &c.admin.1, "A", "b.png", PNG).await;
    let (_, other_client) = upload(&c.t, &c.admin.0, &c.admin.1, "B", "c.png", PNG).await;
    let bad = json!({"error": "file_invalid"});
    assert_eq!(
        c.open(&c.client, json!({"file_ids": [admins["id"]]})).await,
        (422, bad.clone())
    );
    assert_eq!(
        c.open(&c.admin, json!({"file_ids": [other_client["id"]]}))
            .await,
        (422, bad.clone())
    );
    assert_eq!(
        c.open(&c.client, json!({"file_ids": [mine["id"]]})).await.0,
        200
    );
    assert_eq!(
        c.open(&c.client, json!({"file_ids": [mine["id"]]})).await,
        (422, bad)
    );
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM requests").await, 1);
}

#[tokio::test]
async fn requests_hidden_from_other_roles() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await.1["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let other = login_as(&c.t.state, Role::Client, Some("B")).await;
    for who in [&other, &c.stranger] {
        assert_eq!(c.get(who, &format!("/api/requests/{id}")).await.0, 404);
        assert_eq!(
            c.get(who, "/api/requests?filter=all").await.1["rows"],
            json!([])
        );
    }
    let (s, d) = c.get(&c.partner, &format!("/api/requests/{id}")).await;
    assert_eq!(s, 200, "partner of client A sees all its requests");
    assert_eq!(
        (d["can_handle"].clone(), d["requester_side"].clone()),
        (json!(false), json!(false))
    );
    let (_, d) = c.get(&c.client, &format!("/api/requests/{id}")).await;
    assert_eq!(
        (d["can_handle"].clone(), d["requester_side"].clone()),
        (json!(false), json!(true))
    );
}

#[tokio::test]
async fn filters_and_counts() {
    let c = ctx().await;
    c.open(&c.client, json!({})).await;
    c.open(
        &c.client,
        json!({"target": "partner", "partner_id": c.partner.2}),
    )
    .await;
    exec(&c.t.state, "INSERT INTO requests(id, number, client_id, target, title, type, status) VALUES ('d', 1900, 'A', 'dev', 'Bitti', 'bug', 'done')").await;
    let (_, l) = c.get(&c.admin, "/api/requests").await;
    assert_eq!(
        l["rows"].as_array().unwrap().len(),
        2,
        "default filter is open"
    );
    assert_eq!(
        l["counts"],
        json!({"open": 2, "approval": 0, "done": 1, "all": 3, "mine": 0, "dev": 1, "partner": 1, "unassigned": 1})
    );
    let (_, l) = c.get(&c.partner, "/api/requests?filter=mine").await;
    assert_eq!(l["rows"][0]["target"], "partner");
    assert_eq!(l["counts"]["mine"], 1);
    assert_eq!(c.get(&c.admin, "/api/requests?filter=nope").await.0, 422);
}

#[tokio::test]
async fn open_requests_on_clients_list() {
    let c = ctx().await;
    c.open(&c.client, json!({})).await;
    exec(&c.t.state, "INSERT INTO requests(id, number, client_id, target, title, type, status) VALUES ('d', 1900, 'A', 'dev', 'Bitti', 'bug', 'done')").await;
    let (_, l) = c.get(&c.admin, "/api/clients").await;
    let a = l
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "A")
        .unwrap()
        .clone();
    assert_eq!(a["open_requests"], 1);
}

#[tokio::test]
async fn partner_cannot_address_a_request_to_themself() {
    let c = ctx().await;
    assert_eq!(
        c.open(
            &c.partner,
            json!({"target": "partner", "partner_id": c.partner.2})
        )
        .await,
        (422, json!({"error": "partner_self"}))
    );
    let (_, targets) = c.get(&c.partner, "/api/request-targets?client_id=A").await;
    assert_eq!(targets, json!([]), "the caller is not offered as a target");
    // A partner still opens requests to Roisey.
    let (s, r) = c.open(&c.partner, json!({})).await;
    assert_eq!(s, 200, "{r}");
    // Admins and clients still see and use the partner as a target.
    let (_, targets) = c.get(&c.admin, "/api/request-targets?client_id=A").await;
    assert_eq!(targets[0]["id"], json!(c.partner.2));
}
