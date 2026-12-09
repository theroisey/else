mod support;

use roisey_else::auth::Role;
use serde_json::{Value, json};
use support::*;

type Who = (String, String, String);

struct Ctx {
    t: TestApp,
    admin: Who,
    client: Who,
    partner: Who,
}

async fn ctx() -> Ctx {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    let client = login_as(&t.state, Role::Client, Some("A")).await;
    let partner = login_as(&t.state, Role::Partner, None).await;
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
    }
}

impl Ctx {
    async fn post(&self, who: &Who, path: &str, mut body: Value) -> (u16, Value) {
        body["request_id"] = json!(rid());
        let (s, b, _) = req("POST", path)
            .auth(&who.0, &who.1)
            .json(body)
            .send(&self.t.router)
            .await;
        (s.as_u16(), b)
    }
    async fn open(&self, who: &Who, extra: Value) -> String {
        let mut body = json!({"client_id": "A", "target": "dev", "title": "Sepet hatası",
            "type": "bug", "priority": "normal", "description": "Açıklama", "file_ids": []});
        for (k, v) in extra.as_object().unwrap() {
            body[k] = v.clone();
        }
        let (s, r) = self.post(who, "/api/requests", body).await;
        assert_eq!(s, 200, "{r}");
        r["id"].as_str().unwrap().to_owned()
    }
    async fn act(&self, who: &Who, id: &str, action: &str, body: Value) -> (u16, Value) {
        self.post(who, &format!("/api/requests/{id}/{action}"), body)
            .await
    }
    fn events(d: &Value) -> Vec<Value> {
        d["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == "system")
            .map(|i| i["event"].clone())
            .collect()
    }
}

#[tokio::test]
async fn open_deliver_approve() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    let (s, d) = c
        .act(&c.admin, &id, "assign", json!({"assignee_id": c.admin.2}))
        .await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(
        (d["status"].clone(), d["assignee_id"].clone()),
        (json!("working"), json!(c.admin.2))
    );
    assert_eq!(
        text(&c.t.state, "SELECT group_name FROM tasks").await,
        "Alfa · talepler"
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM tasks WHERE done_at IS NULL AND request_id IS NOT NULL"
        )
        .await,
        1
    );
    assert_eq!(
        c.act(
            &c.admin,
            &id,
            "deliver",
            json!({"body": "", "file_ids": []})
        )
        .await,
        (422, json!({"error": "body_required"}))
    );
    let (s, d) = c
        .act(
            &c.admin,
            &id,
            "deliver",
            json!({"body": "Düzeltildi.", "file_ids": []}),
        )
        .await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(d["status"], "approval");
    assert!(d["approval_deadline"].is_string());
    assert_eq!(
        c.act(
            &c.admin,
            &id,
            "deliver",
            json!({"body": "x", "file_ids": []})
        )
        .await,
        (409, json!({"error": "already_in_approval"}))
    );
    let (s, d) = c.act(&c.client, &id, "approve", json!({})).await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(d["status"], "done");
    let delivery = d["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "delivery")
        .unwrap()
        .clone();
    assert_eq!(delivery["delivery_result"], "approved");
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM tasks WHERE done_at IS NOT NULL"
        )
        .await,
        1
    );
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM audit WHERE action IN ('request.assign', 'request.deliver', 'request.approve')").await, 3);
}

#[tokio::test]
async fn unassign_deletes_open_task_and_assignee_must_be_admin() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    assert_eq!(
        c.act(&c.admin, &id, "assign", json!({"assignee_id": c.partner.2}))
            .await,
        (422, json!({"error": "assignee_invalid"}))
    );
    c.act(&c.admin, &id, "assign", json!({"assignee_id": c.admin.2}))
        .await;
    let (s, d) = c
        .act(&c.admin, &id, "assign", json!({"assignee_id": null}))
        .await;
    assert_eq!(s, 200, "{d}");
    assert!(d["assignee_id"].is_null());
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM tasks").await, 0);
    assert_eq!(Ctx::events(&d).last().unwrap(), &json!({"e": "unassigned"}));
}

#[tokio::test]
async fn revision_needs_reason_and_returns_to_working() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    assert_eq!(
        c.act(
            &c.client,
            &id,
            "revise",
            json!({"reason": "x", "file_ids": []})
        )
        .await,
        (409, json!({"error": "not_in_approval"}))
    );
    c.act(
        &c.admin,
        &id,
        "deliver",
        json!({"body": "Tamam", "file_ids": []}),
    )
    .await;
    assert_eq!(
        c.act(
            &c.client,
            &id,
            "revise",
            json!({"reason": " ", "file_ids": []})
        )
        .await,
        (422, json!({"error": "reason_required"}))
    );
    let (s, d) = c
        .act(
            &c.client,
            &id,
            "revise",
            json!({"reason": "Hâlâ bozuk", "file_ids": []}),
        )
        .await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(d["status"], "working");
    let items = d["items"].as_array().unwrap();
    assert_eq!(
        items.iter().find(|i| i["kind"] == "delivery").unwrap()["delivery_result"],
        "revision"
    );
    assert!(
        items
            .iter()
            .any(|i| i["kind"] == "message" && i["body"] == "Hâlâ bozuk")
    );
    assert_eq!(text(&c.t.state, "SELECT kind FROM notifications WHERE user_id IN (SELECT id FROM users WHERE role = 'admin') ORDER BY created_at DESC LIMIT 1").await, "revision");
}

#[tokio::test]
async fn info_answer_moves_to_review() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    let (s, d) = c
        .act(&c.admin, &id, "status", json!({"status": "info"}))
        .await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(
        c.act(&c.admin, &id, "status", json!({"status": "done"}))
            .await,
        (409, json!({"error": "status_invalid"}))
    );
    // A handler's message keeps `info`.
    assert_eq!(
        c.act(
            &c.admin,
            &id,
            "messages",
            json!({"body": "Hangi sayfa?", "file_ids": []})
        )
        .await
        .1["status"],
        "info"
    );
    assert_eq!(
        c.act(
            &c.client,
            &id,
            "messages",
            json!({"body": "", "file_ids": []})
        )
        .await,
        (422, json!({"error": "message_empty"}))
    );
    let (_, d) = c
        .act(
            &c.client,
            &id,
            "messages",
            json!({"body": "Ödeme sayfası", "file_ids": []}),
        )
        .await;
    assert_eq!(d["status"], "review");
    assert_eq!(
        Ctx::events(&d).last().unwrap(),
        &json!({"e": "status", "s": "review"})
    );
}

#[tokio::test]
async fn partner_hands_over_to_dev_and_admin_hands_to_partner() {
    let c = ctx().await;
    let id = c
        .open(
            &c.client,
            json!({"target": "partner", "partner_id": c.partner.2}),
        )
        .await;
    let (s, d) = c.act(&c.partner, &id, "handover", json!({})).await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(
        (
            d["target"].clone(),
            d["partner_id"].clone(),
            d["assignee_id"].clone(),
            d["status"].clone()
        ),
        (json!("dev"), Value::Null, Value::Null, json!("new"))
    );
    assert_eq!(
        c.act(
            &c.partner,
            &id,
            "handover",
            json!({"partner_id": c.partner.2})
        )
        .await
        .0,
        403,
        "the partner sees client A but no longer handles it"
    );
    c.act(&c.admin, &id, "assign", json!({"assignee_id": c.admin.2}))
        .await;
    assert_eq!(
        c.act(&c.admin, &id, "handover", json!({})).await,
        (422, json!({"error": "partner_invalid"}))
    );
    let (s, d) = c
        .act(
            &c.admin,
            &id,
            "handover",
            json!({"partner_id": c.partner.2}),
        )
        .await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(
        (
            d["target"].clone(),
            d["partner_id"].clone(),
            d["assignee_id"].clone(),
            d["status"].clone()
        ),
        (
            json!("partner"),
            json!(c.partner.2),
            json!(c.partner.2),
            json!("new")
        )
    );
    assert_eq!(
        scalar(&c.t.state, "SELECT COUNT(*) FROM tasks").await,
        0,
        "linked task removed"
    );
    assert_eq!(Ctx::events(&d).last().unwrap()["to"], "partner");
}

#[tokio::test]
async fn only_handlers_change_status_and_deliver() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    assert_eq!(
        c.act(&c.client, &id, "status", json!({"status": "working"}))
            .await
            .0,
        403
    );
    assert_eq!(
        c.act(
            &c.client,
            &id,
            "deliver",
            json!({"body": "x", "file_ids": []})
        )
        .await
        .0,
        403
    );
    assert_eq!(
        c.act(&c.partner, &id, "status", json!({"status": "working"}))
            .await
            .0,
        403
    );
    assert_eq!(
        c.act(
            &c.partner,
            &id,
            "deliver",
            json!({"body": "x", "file_ids": []})
        )
        .await
        .0,
        403
    );
    assert_eq!(
        c.act(&c.partner, &id, "assign", json!({"assignee_id": c.admin.2}))
            .await
            .0,
        403
    );
    assert_eq!(
        c.act(&c.admin, &id, "approve", json!({})).await.0,
        403,
        "admin is not the requester"
    );
}

#[tokio::test]
async fn closed_request_rejects_every_write() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    let (s, d) = c.act(&c.client, &id, "cancel", json!({})).await;
    assert_eq!((s, d["status"].clone()), (200, json!("cancelled")));
    let closed = json!({"error": "request_closed"});
    for (action, body) in [
        ("messages", json!({"body": "x", "file_ids": []})),
        ("status", json!({"status": "working"})),
        ("assign", json!({"assignee_id": c.admin.2})),
        ("handover", json!({"partner_id": c.partner.2})),
        ("deliver", json!({"body": "x", "file_ids": []})),
        ("approve", json!({})),
        ("revise", json!({"reason": "x", "file_ids": []})),
        ("cancel", json!({})),
    ] {
        let who = if matches!(action, "approve" | "revise") {
            &c.client
        } else {
            &c.admin
        };
        assert_eq!(
            c.act(who, &id, action, body).await,
            (409, closed.clone()),
            "{action}"
        );
    }
}

#[tokio::test]
async fn view_as_cannot_write() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    let (s, _, _) = req("POST", "/api/view-as")
        .auth(&c.admin.0, &c.admin.1)
        .json(json!({"user_id": c.client.2}))
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(
        c.act(
            &c.admin,
            &id,
            "messages",
            json!({"body": "x", "file_ids": []})
        )
        .await,
        (403, json!({"error": "read_only"}))
    );
}

#[tokio::test]
async fn system_lines_are_json_events() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    c.act(&c.admin, &id, "assign", json!({"assignee_id": c.admin.2}))
        .await;
    c.act(&c.admin, &id, "status", json!({"status": "info"}))
        .await;
    let (_, d) = c.act(&c.client, &id, "cancel", json!({})).await;
    let name = text(&c.t.state, "SELECT name FROM users WHERE role = 'admin'").await;
    let client_name = text(&c.t.state, "SELECT name FROM users WHERE role = 'client'").await;
    assert_eq!(
        Ctx::events(&d),
        vec![
            json!({"e": "assigned", "u": name}),
            json!({"e": "status", "s": "info"}),
            json!({"e": "cancelled", "u": client_name}),
        ]
    );
    for i in d["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "system")
    {
        assert_eq!(i["body"], "");
    }
}

#[tokio::test]
async fn handover_notifies_the_new_handlers_not_the_client() {
    let c = ctx().await;
    let id = c
        .open(
            &c.client,
            json!({"target": "partner", "partner_id": c.partner.2}),
        )
        .await;
    exec(&c.t.state, "DELETE FROM notifications").await;
    c.act(&c.partner, &id, "handover", json!({})).await;
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM notifications WHERE user_id IN (SELECT id FROM users WHERE role = 'client')").await, 0);
    assert_eq!(text(&c.t.state, "SELECT group_concat(kind) FROM notifications WHERE user_id IN (SELECT id FROM users WHERE role = 'admin')").await, "handover");
    exec(&c.t.state, "DELETE FROM notifications").await;
    c.act(
        &c.admin,
        &id,
        "handover",
        json!({"partner_id": c.partner.2}),
    )
    .await;
    assert_eq!(
        text(
            &c.t.state,
            "SELECT group_concat(user_id || ':' || kind) FROM notifications"
        )
        .await,
        format!("{}:handover", c.partner.2)
    );
}

#[tokio::test]
async fn a_request_id_reused_on_another_write_is_409() {
    let c = ctx().await;
    let id = c.open(&c.client, json!({})).await;
    let rid = rid();
    let send = |path: String, body: Value| {
        let router = c.t.router.clone();
        let (cookie, csrf) = (c.admin.0.clone(), c.admin.1.clone());
        async move {
            let (s, b, _) = req("POST", &path)
                .auth(&cookie, &csrf)
                .json(body)
                .send(&router)
                .await;
            (s.as_u16(), b)
        }
    };
    let msg = json!({"request_id": rid, "body": "x", "file_ids": []});
    assert_eq!(
        send(format!("/api/requests/{id}/messages"), msg.clone())
            .await
            .0,
        200
    );
    assert_eq!(
        send(format!("/api/requests/{id}/messages"), msg).await.0,
        200,
        "a true replay"
    );
    assert_eq!(
        send(
            format!("/api/requests/{id}/status"),
            json!({"request_id": rid, "status": "info"})
        )
        .await,
        (409, json!({"error": "request_id_reused"}))
    );
}
