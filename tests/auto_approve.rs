mod support;

use chrono::{Duration, Utc};
use roisey_else::auth::Role;
use roisey_else::routes::requests::auto_approve;
use serde_json::{Value, json};
use support::*;

type Who = (String, String, String);

struct Ctx {
    t: TestApp,
    admin: Who,
    client: Who,
    id: String,
}

/// A request delivered `days_ago` days ago, with an assigned (open) task.
async fn ctx(days_ago: i64) -> Ctx {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    let client = login_as(&t.state, Role::Client, Some("A")).await;
    let mut c = Ctx {
        t,
        admin,
        client,
        id: String::new(),
    };
    let (_, r) = c
        .post(
            &c.client,
            "/api/requests",
            json!({"client_id": "A", "target": "dev", "title": "T",
            "type": "bug", "priority": "normal", "description": "D", "file_ids": []}),
        )
        .await;
    c.id = r["id"].as_str().unwrap().to_owned();
    let id = c.id.clone();
    c.post(
        &c.admin,
        &format!("/api/requests/{id}/assign"),
        json!({"assignee_id": c.admin.2}),
    )
    .await;
    c.post(
        &c.admin,
        &format!("/api/requests/{id}/deliver"),
        json!({"body": "Bitti", "file_ids": []}),
    )
    .await;
    let at = (Utc::now() - Duration::days(days_ago))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let sql: &'static str = Box::leak(
        format!("UPDATE request_items SET created_at = '{at}' WHERE kind = 'delivery'")
            .into_boxed_str(),
    );
    exec(&c.t.state, sql).await;
    c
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
    async fn run(&self) -> usize {
        self.t
            .state
            .db
            .write(|tx| auto_approve(tx, Utc::now()))
            .await
            .unwrap()
    }
    async fn status(&self) -> String {
        text(&self.t.state, "SELECT status FROM requests").await
    }
    async fn set_days(&self, who: &Who, days: i64) -> (u16, Value) {
        let (s, b, _) = req("PATCH", "/api/settings")
            .auth(&who.0, &who.1)
            .json(json!({"request_id": rid(), "auto_approve_days": days}))
            .send(&self.t.router)
            .await;
        (s.as_u16(), b)
    }
}

#[tokio::test]
async fn auto_approves_after_n_days() {
    let c = ctx(6).await;
    assert_eq!(c.run().await, 0);
    assert_eq!(c.status().await, "approval");
    exec(
        &c.t.state,
        "UPDATE request_items SET created_at = '2020-01-01T00:00:00.000Z' WHERE kind = 'delivery'",
    )
    .await;
    assert_eq!(c.run().await, 1);
    assert_eq!(c.status().await, "done");
    assert_eq!(
        text(
            &c.t.state,
            "SELECT delivery_result FROM request_items WHERE kind = 'delivery'"
        )
        .await,
        "approved"
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM tasks WHERE done_at IS NOT NULL"
        )
        .await,
        1
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'request.auto_approved' AND actor_id IS NULL"
        )
        .await,
        1
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM notifications WHERE kind = 'approved'"
        )
        .await,
        2,
        "the client and the assigned admin"
    );
}

#[tokio::test]
async fn auto_approve_is_idempotent() {
    let c = ctx(8).await;
    assert_eq!(c.run().await, 1);
    assert_eq!(c.run().await, 0);
    assert_eq!(
        scalar(&c.t.state, "SELECT COUNT(*) FROM request_items WHERE kind = 'system' AND body = '{\"e\":\"auto_approved\"}'").await,
        1
    );
}

#[tokio::test]
async fn approve_after_auto_approval_is_409() {
    let c = ctx(8).await;
    c.run().await;
    let id = c.id.clone();
    assert_eq!(
        c.post(&c.client, &format!("/api/requests/{id}/approve"), json!({}))
            .await,
        (409, json!({"error": "request_closed"}))
    );
}

#[tokio::test]
async fn setting_changes_the_window() {
    let c = ctx(3).await;
    let (_, d, _) = req("GET", &format!("/api/requests/{}", c.id))
        .cookie(&c.client.0)
        .send(&c.t.router)
        .await;
    let deadline7 = d["approval_deadline"].as_str().unwrap().to_owned();
    assert_eq!(
        c.set_days(&c.admin, 0).await,
        (422, json!({"error": "days_invalid"}))
    );
    assert_eq!(
        c.set_days(&c.admin, 91).await,
        (422, json!({"error": "days_invalid"}))
    );
    assert_eq!(
        c.set_days(&c.admin, 2).await,
        (200, json!({"auto_approve_days": 2}))
    );
    let (_, d, _) = req("GET", &format!("/api/requests/{}", c.id))
        .cookie(&c.client.0)
        .send(&c.t.router)
        .await;
    let deadline2 = d["approval_deadline"].as_str().unwrap().to_owned();
    let p = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    assert_eq!((p(&deadline7) - p(&deadline2)).num_days(), 5);
    assert_eq!(c.run().await, 1);
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'settings.updated'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn settings_are_admin_only() {
    let c = ctx(0).await;
    let (s, v, _) = req("GET", "/api/settings")
        .cookie(&c.admin.0)
        .send(&c.t.router)
        .await;
    assert_eq!((s.as_u16(), v), (200, json!({"auto_approve_days": 7})));
    let partner = login_as(&c.t.state, Role::Partner, None).await;
    for who in [&c.client, &partner] {
        assert_eq!(
            req("GET", "/api/settings")
                .cookie(&who.0)
                .send(&c.t.router)
                .await
                .0,
            404
        );
        assert_eq!(c.set_days(who, 3).await.0, 404);
    }
}
