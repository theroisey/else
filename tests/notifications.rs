mod support;

use roisey_else::auth::Role;
use roisey_else::domain::requests::Event;
use roisey_else::notify::notify;
use serde_json::{Value, json};
use support::*;

struct Ctx {
    t: TestApp,
    admin: (String, String, String),
    client: (String, String, String),
    partner: (String, String, String),
}

async fn ctx() -> Ctx {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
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
    async fn notify(&self, event: Event, request: &str, actor: &str) -> Vec<String> {
        let (r, a) = (request.to_owned(), actor.to_owned());
        self.t
            .state
            .db
            .write(move |tx| notify(tx, event, &r, &a))
            .await
            .unwrap()
    }
    async fn list(&self, cookie: &str) -> Value {
        req("GET", "/api/notifications")
            .cookie(cookie)
            .send(&self.t.router)
            .await
            .1
    }
}

#[tokio::test]
async fn notify_inserts_rows_for_recipients_only() {
    let c = ctx().await;
    let other_client = login_as(&c.t.state, Role::Client, Some("B")).await;
    let (id, _) = insert_request(&c.t.state, "A", "dev", None, Some(&c.client.2)).await;
    let mut want = vec![c.admin.2.clone(), c.partner.2.clone()];
    want.sort();
    assert_eq!(c.notify(Event::Created, &id, &c.client.2).await, want);
    assert_eq!(
        scalar(&c.t.state, "SELECT COUNT(*) FROM notifications").await,
        2
    );
    let _ = other_client;
    assert_eq!(
        text(
            &c.t.state,
            "SELECT group_concat(DISTINCT kind) FROM notifications"
        )
        .await,
        "created"
    );
}

#[tokio::test]
async fn list_and_mark_read() {
    let c = ctx().await;
    let (id, number) = insert_request(&c.t.state, "A", "dev", None, Some(&c.admin.2)).await;
    c.notify(Event::Message, &id, &c.admin.2).await;
    c.notify(Event::Delivered, &id, &c.admin.2).await;
    let l = c.list(&c.client.0).await;
    assert_eq!(l["unread"], 2);
    assert_eq!(l["items"][0]["kind"], "delivered");
    assert_eq!(l["items"][0]["request_number"], number);
    assert_eq!(l["items"][0]["request_title"], "Talep");
    assert_eq!(l["items"][0]["read"], false);
    let (s, b, _) = req("POST", "/api/notifications/read")
        .auth(&c.client.0, &c.client.1)
        .json(json!({"request_id": rid(), "request": id}))
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(c.list(&c.client.0).await["unread"], 0);
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE entity = 'notification'"
        )
        .await,
        0
    );
}

#[tokio::test]
async fn mark_all_read_touches_only_own_rows() {
    let c = ctx().await;
    let (id, _) = insert_request(&c.t.state, "A", "dev", None, None).await;
    c.notify(Event::Message, &id, "").await;
    let (s, _, _) = req("POST", "/api/notifications/read")
        .auth(&c.client.0, &c.client.1)
        .json(json!({"request_id": rid()}))
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(c.list(&c.client.0).await["unread"], 0);
    assert_eq!(c.list(&c.admin.0).await["unread"], 1);
}

#[tokio::test]
async fn disabled_user_gets_nothing() {
    let c = ctx().await;
    exec(
        &c.t.state,
        "UPDATE users SET status = 'disabled' WHERE role = 'partner'",
    )
    .await;
    let (id, _) = insert_request(&c.t.state, "A", "dev", None, None).await;
    assert_eq!(
        c.notify(Event::Created, &id, &c.client.2).await,
        vec![c.admin.2.clone()]
    );
}

#[tokio::test]
async fn hidden_request_notifications_are_not_listed() {
    let c = ctx().await;
    let (id, _) = insert_request(&c.t.state, "B", "dev", None, None).await;
    // A stray row for a request the partner cannot see.
    let sql = format!(
        "INSERT INTO notifications(id, user_id, kind, ref) VALUES ('n1', '{}', 'message', '{id}')",
        c.partner.2
    );
    let sql: &'static str = Box::leak(sql.into_boxed_str());
    exec(&c.t.state, sql).await;
    let l = c.list(&c.partner.0).await;
    assert_eq!(
        (l["unread"].clone(), l["items"].clone()),
        (json!(0), json!([]))
    );
}
