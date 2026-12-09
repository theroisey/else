mod support;

use roisey_else::auth::Role;
use serde_json::{Value, json};
use support::*;

/// (cookie, csrf, user id)
type Who = (String, String, String);

struct Ctx {
    t: TestApp,
    admin: Who,
    partner: Who,
    client: Who,
}

async fn ctx() -> Ctx {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    let partner = login_as(&t.state, Role::Partner, None).await;
    let client = login_as(&t.state, Role::Client, Some("A")).await;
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
        partner,
        client,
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
    async fn titles(&self, who: &Who) -> Vec<String> {
        let (s, b) = self.get(who, "/api/tasks").await;
        assert_eq!(s, 200, "{b}");
        let mut v: Vec<String> = b["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["title"].as_str().unwrap().to_owned())
            .collect();
        v.sort();
        v
    }
}

#[tokio::test]
async fn create_list_and_toggle() {
    let c = ctx().await;
    let (s, t) = c
        .post(&c.admin, "/api/tasks", json!({"title": " Rapor hazırla ", "assignee_id": c.partner.2, "client_id": "A", "group": "", "due_date": "2026-12-20"}))
        .await;
    assert_eq!(s, 200, "{t}");
    assert_eq!(t["title"], "Rapor hazırla");
    assert_eq!(t["group"], "Genel");
    assert_eq!(t["done"], false);
    assert_eq!(t["client_name"], "Alfa");
    assert_eq!(t["due_date"], "2026-12-20");
    let id = t["id"].as_str().unwrap().to_owned();
    let path = format!("/api/tasks/{id}/done");
    assert_eq!(
        c.post(&c.admin, &path, json!({"done": true})).await.1["done"],
        true
    );
    assert_eq!(
        c.post(&c.partner, &path, json!({"done": true})).await.0,
        200
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'task.done'"
        )
        .await,
        1
    );
    assert_eq!(
        c.post(&c.admin, &path, json!({"done": false})).await.1["done"],
        false
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'task.reopened'"
        )
        .await,
        1
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'task.created'"
        )
        .await,
        1
    );
    let (_, l) = c.get(&c.admin, "/api/tasks?client_id=B").await;
    assert_eq!(l["items"].as_array().unwrap().len(), 0);
    let (_, l) = c.get(&c.admin, "/api/tasks?client_id=A&state=open").await;
    assert_eq!(l["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn visibility_by_role() {
    let c = ctx().await;
    let mk = |title: &'static str, who: String, client: Option<&'static str>| {
        let (s, admin) = (&c, c.admin.clone());
        async move {
            let (st, b) = s
                .post(
                    &admin,
                    "/api/tasks",
                    json!({"title": title, "assignee_id": who, "client_id": client}),
                )
                .await;
            assert_eq!(st, 200, "{b}");
            b["id"].as_str().unwrap().to_owned()
        }
    };
    mk("t1", c.partner.2.clone(), None).await;
    let t2 = mk("t2", c.admin.2.clone(), Some("A")).await;
    let t3 = mk("t3", c.admin.2.clone(), Some("B")).await;
    assert_eq!(c.titles(&c.partner).await, ["t1", "t2"]);
    assert_eq!(
        c.post(
            &c.partner,
            &format!("/api/tasks/{t2}/done"),
            json!({"done": true})
        )
        .await
        .0,
        403,
        "only the assignee or an admin completes a task"
    );
    assert_eq!(c.titles(&c.admin).await, ["t1", "t2", "t3"]);
    assert_eq!(
        c.post(
            &c.partner,
            &format!("/api/tasks/{t3}/done"),
            json!({"done": true})
        )
        .await
        .0,
        404
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM tasks WHERE done_at IS NOT NULL"
        )
        .await,
        0
    );
    assert_eq!(c.get(&c.client, "/api/tasks").await.0, 404);
    assert_eq!(c.get(&c.client, "/api/tasks/assignees").await.0, 404);
    assert_eq!(
        c.post(
            &c.client,
            "/api/tasks",
            json!({"title": "x", "assignee_id": c.client.2})
        )
        .await
        .0,
        404
    );
    assert_eq!(
        c.post(
            &c.client,
            &format!("/api/tasks/{t3}/done"),
            json!({"done": true})
        )
        .await
        .0,
        404
    );
    let (s, _, _) = req("POST", "/api/view-as")
        .auth(&c.admin.0, &c.admin.1)
        .json(json!({"user_id": c.partner.2}))
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(c.titles(&c.admin).await, ["t1", "t2"]);
    assert_eq!(
        c.post(
            &c.admin,
            &format!("/api/tasks/{t3}/done"),
            json!({"done": true})
        )
        .await
        .0,
        403
    );
}

#[tokio::test]
async fn partner_writes_are_limited() {
    let c = ctx().await;
    let p = |body: Value| c.post(&c.partner, "/api/tasks", body);
    assert_eq!(
        p(json!({"title": "x", "assignee_id": c.admin.2})).await,
        (422, json!({"error": "assignee_invalid"}))
    );
    assert_eq!(
        p(json!({"title": "x", "assignee_id": c.partner.2, "client_id": "B"})).await,
        (422, json!({"error": "client_invalid"}))
    );
    assert_eq!(
        p(json!({"title": "x", "assignee_id": c.partner.2, "client_id": "A"}))
            .await
            .0,
        200
    );
    let disabled = insert_user(&c.t.state, "d@x.test", Role::Partner, None, "disabled").await;
    let a = |body: Value| c.post(&c.admin, "/api/tasks", body);
    assert_eq!(
        a(json!({"title": "x", "assignee_id": c.client.2})).await,
        (422, json!({"error": "assignee_invalid"}))
    );
    assert_eq!(
        a(json!({"title": "x", "assignee_id": disabled})).await,
        (422, json!({"error": "assignee_invalid"}))
    );
    assert_eq!(
        a(json!({"title": "  ", "assignee_id": c.admin.2})).await,
        (422, json!({"error": "title_required"}))
    );
    assert_eq!(
        a(json!({"title": "x".repeat(201), "assignee_id": c.admin.2})).await,
        (422, json!({"error": "title_required"}))
    );
    assert_eq!(
        a(json!({"title": "x", "assignee_id": c.admin.2, "due_date": "2026-13-01"})).await,
        (422, json!({"error": "date_invalid"}))
    );
    exec(
        &c.t.state,
        "UPDATE clients SET archived_at = '2026-01-01T00:00:00Z' WHERE id = 'A'",
    )
    .await;
    assert_eq!(
        a(json!({"title": "x", "assignee_id": c.admin.2, "client_id": "A"})).await,
        (422, json!({"error": "client_invalid"}))
    );
    let (_, l) = c.get(&c.partner, "/api/tasks/assignees").await;
    assert_eq!(l, json!([{"id": c.partner.2, "name": l[0]["name"]}]));
    let (_, l) = c.get(&c.admin, "/api/tasks/assignees").await;
    assert_eq!(
        l.as_array().unwrap().len(),
        2,
        "admin and active partner, not the client or disabled one"
    );
}

async fn open_request(c: &Ctx) -> String {
    let (s, r) = c
        .post(
            &c.client,
            "/api/requests",
            json!({"client_id": "A", "target": "dev", "title": "Sepet hatası",
            "type": "bug", "priority": "normal", "description": "x", "file_ids": []}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    r["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn linked_task_follows_assignment_and_closes_once() {
    let c = ctx().await;
    let a2 = login_as(&c.t.state, Role::Admin, None).await;
    let id = open_request(&c).await;
    let act = |action: &'static str, who: Who, body: Value| {
        let (c, id) = (&c, id.clone());
        async move {
            c.post(&who, &format!("/api/requests/{id}/{action}"), body)
                .await
        }
    };
    assert_eq!(
        act("assign", c.admin.clone(), json!({"assignee_id": c.admin.2}))
            .await
            .0,
        200
    );
    assert_eq!(
        act("assign", c.admin.clone(), json!({"assignee_id": a2.2}))
            .await
            .0,
        200
    );
    let (_, l) = c.get(&c.admin, "/api/tasks").await;
    let items = l["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["assignee_id"], json!(a2.2));
    assert_eq!(items[0]["title"], "Sepet hatası");
    assert_eq!(items[0]["group"], "Alfa · talepler");
    assert_eq!(items[0]["request_number"], 1000);
    assert_eq!(
        items[0]["due_date"],
        json!((today(&c.t.state) + chrono::Days::new(2)).to_string())
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'task.linked'"
        )
        .await,
        1
    );
    assert_eq!(
        act(
            "deliver",
            a2.clone(),
            json!({"body": "Tamam.", "file_ids": []})
        )
        .await
        .0,
        200
    );
    assert_eq!(act("approve", c.client.clone(), json!({})).await.0, 200);
    c.t.state
        .db
        .write(|tx| {
            roisey_else::routes::requests::auto_approve(
                tx,
                chrono::Utc::now() + chrono::Duration::days(30),
            )
        })
        .await
        .unwrap();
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
            "SELECT COUNT(*) FROM audit WHERE action = 'task.auto_done'"
        )
        .await,
        1
    );

    let other = open_request(&c).await;
    let path = format!("/api/requests/{other}");
    assert_eq!(
        c.post(
            &c.admin,
            &format!("{path}/assign"),
            json!({"assignee_id": c.admin.2})
        )
        .await
        .0,
        200
    );
    assert_eq!(
        c.post(&c.client, &format!("{path}/cancel"), json!({}))
            .await
            .0,
        200
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM tasks WHERE done_at IS NULL"
        )
        .await,
        0,
        "a cancelled request drops its open linked task, as unassigning does"
    );
}

#[tokio::test]
async fn auto_approval_completes_and_audits_the_linked_task() {
    let c = ctx().await;
    let id = open_request(&c).await;
    let path = format!("/api/requests/{id}");
    assert_eq!(
        c.post(
            &c.admin,
            &format!("{path}/assign"),
            json!({"assignee_id": c.admin.2})
        )
        .await
        .0,
        200
    );
    assert_eq!(
        c.post(
            &c.admin,
            &format!("{path}/deliver"),
            json!({"body": "Tamam.", "file_ids": []})
        )
        .await
        .0,
        200
    );
    for _ in 0..2 {
        c.t.state
            .db
            .write(|tx| {
                roisey_else::routes::requests::auto_approve(
                    tx,
                    chrono::Utc::now() + chrono::Duration::days(30),
                )
            })
            .await
            .unwrap();
    }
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
            "SELECT COUNT(*) FROM audit WHERE action = 'task.auto_done'"
        )
        .await,
        1
    );
}
