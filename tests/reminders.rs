mod support;

use chrono::{Duration, Utc};
use roisey_else::auth::Role;
use roisey_else::routes::reminders::fire_due;
use serde_json::{Value, json};
use support::*;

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
    async fn add(&self, who: &Who, text: &str, at: &str, client: Option<&str>) -> String {
        let (s, b) = self
            .post(
                who,
                "/api/reminders",
                json!({"text": text, "at": at, "client_id": client}),
            )
            .await;
        assert_eq!(s, 200, "{b}");
        b["id"].as_str().unwrap().to_owned()
    }
    async fn fire(&self) -> usize {
        self.t
            .state
            .db
            .write(|tx| fire_due(tx, Utc::now()))
            .await
            .unwrap()
    }
}

fn local(offset: Duration) -> String {
    (Utc::now().with_timezone(&chrono_tz::Europe::Istanbul) + offset)
        .format("%Y-%m-%dT%H:%M")
        .to_string()
}

#[tokio::test]
async fn create_converts_local_time() {
    let c = ctx().await;
    let (s, r) = c
        .post(
            &c.admin,
            "/api/reminders",
            json!({"text": " Sözleşme görüşmesi ", "at": "2026-12-15T10:00", "client_id": "A"}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["at"], "2026-12-15T07:00:00Z");
    assert_eq!(r["text"], "Sözleşme görüşmesi");
    assert_eq!(r["client_name"], "Alfa");
    assert_eq!(
        (r["fired"].clone(), r["done"].clone()),
        (json!(false), json!(false))
    );
    for bad in ["2026-12-15 10:00", "2026-12-32T10:00", ""] {
        assert_eq!(
            c.post(&c.admin, "/api/reminders", json!({"text": "x", "at": bad}))
                .await,
            (422, json!({"error": "at_invalid"}))
        );
    }
    assert_eq!(
        c.post(
            &c.admin,
            "/api/reminders",
            json!({"text": " ", "at": "2026-12-15T10:00"})
        )
        .await
        .1,
        json!({"error": "title_required"})
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'reminder.created'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn reminder_fires_once() {
    let c = ctx().await;
    let gone = login_as(&c.t.state, Role::Admin, None).await;
    let r1 = c
        .add(&c.admin, "geçmiş", &local(Duration::minutes(-5)), None)
        .await;
    c.add(&c.admin, "gelecek", &local(Duration::hours(2)), None)
        .await;
    c.add(&gone, "pasif", &local(Duration::minutes(-5)), None)
        .await;
    exec(&c.t.state, "UPDATE users SET status = 'disabled' WHERE id IN (SELECT owner_id FROM reminders WHERE text = 'pasif')").await;
    assert_eq!(c.fire().await, 2);
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM notifications WHERE kind = 'reminder'"
        )
        .await,
        1
    );
    assert_eq!(
        text(
            &c.t.state,
            "SELECT ref FROM notifications WHERE kind = 'reminder'"
        )
        .await,
        r1
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'reminder.fired'"
        )
        .await,
        2
    );
    assert_eq!(c.fire().await, 0);
    let (_, l) = c.get(&c.admin, "/api/reminders").await;
    let fired: Vec<bool> = l["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["fired"].as_bool().unwrap())
        .collect();
    assert_eq!(fired, [true, true, false], "ordered by time");
    let (s, d) = c
        .post(&c.admin, &format!("/api/reminders/{r1}/done"), json!({}))
        .await;
    assert_eq!((s, d["done"].clone()), (200, json!(true)));
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM notifications WHERE kind = 'reminder' AND read_at IS NULL"
        )
        .await,
        0
    );
    assert_eq!(
        c.post(&c.admin, &format!("/api/reminders/{r1}/done"), json!({}))
            .await
            .0,
        200
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'reminder.done'"
        )
        .await,
        1
    );
    let (_, l) = c.get(&c.admin, "/api/reminders").await;
    assert_eq!(
        l["items"].as_array().unwrap().len(),
        2,
        "open list hides done"
    );
    let (_, l) = c.get(&c.admin, "/api/reminders?state=all").await;
    assert_eq!(l["items"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn reminder_visibility() {
    let c = ctx().await;
    let own = c.add(&c.partner, "kendi", "2026-12-20T09:00", None).await;
    let on_a = c
        .add(&c.admin, "A müşterisi", "2026-12-20T09:00", Some("A"))
        .await;
    let on_b = c
        .add(&c.admin, "B müşterisi", "2026-12-20T09:00", Some("B"))
        .await;
    let (_, l) = c.get(&c.partner, "/api/reminders").await;
    let mut ids: Vec<&str> = l["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    ids.sort();
    assert_eq!(
        ids,
        [own.as_str()],
        "a partner sees only their own reminders (demo P.tasks)"
    );
    assert_eq!(
        c.post(
            &c.partner,
            &format!("/api/reminders/{on_b}/done"),
            json!({})
        )
        .await
        .0,
        404
    );
    assert_eq!(
        c.post(
            &c.partner,
            &format!("/api/reminders/{on_a}/done"),
            json!({})
        )
        .await
        .0,
        404
    );
    assert_eq!(
        c.post(&c.partner, &format!("/api/reminders/{own}/done"), json!({}))
            .await
            .0,
        200
    );
    assert_eq!(
        c.post(&c.admin, &format!("/api/reminders/{on_b}/done"), json!({}))
            .await
            .0,
        200
    );
    assert_eq!(
        c.post(
            &c.partner,
            "/api/reminders",
            json!({"text": "x", "at": "2026-12-20T09:00", "client_id": "B"})
        )
        .await
        .1,
        json!({"error": "client_invalid"})
    );
    assert_eq!(c.get(&c.client, "/api/reminders").await.0, 404);
    assert_eq!(
        c.post(
            &c.client,
            "/api/reminders",
            json!({"text": "x", "at": "2026-12-20T09:00"})
        )
        .await
        .0,
        404
    );
}
