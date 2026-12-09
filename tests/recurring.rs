mod support;

use chrono::Days;
use roisey_else::auth::Role;
use roisey_else::routes::recurring::generate;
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
    async fn add(&self, who: &Who, body: Value) -> Value {
        let mut b = json!({"title": "Yedekleri kontrol et", "assignee_id": who.2, "freq": "daily", "interval": 1});
        for (k, v) in body.as_object().unwrap() {
            b[k] = v.clone();
        }
        let (s, r) = self.post(who, "/api/recurring", b).await;
        assert_eq!(s, 200, "{r}");
        r
    }
    async fn generate(&self, day: chrono::NaiveDate) -> usize {
        self.t
            .state
            .db
            .write(move |tx| generate(tx, day))
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn generation_fills_missed_runs_once() {
    let c = ctx().await;
    let today = today(&c.t.state);
    let tomorrow = (today + Days::new(1)).to_string();
    let r = c
        .add(&c.admin, json!({"client_id": "A", "start_date": tomorrow}))
        .await;
    assert_eq!(r["next_date"], json!(tomorrow));
    let back = (today - Days::new(3)).to_string();
    let id = r["id"].as_str().unwrap().to_owned();
    let set_back = format!("UPDATE recurring_tasks SET next_date = '{back}'");
    exec(&c.t.state, Box::leak(set_back.clone().into_boxed_str())).await;
    assert_eq!(c.generate(today).await, 4);
    assert_eq!(
        text(&c.t.state, "SELECT next_date FROM recurring_tasks").await,
        (today + Days::new(1)).to_string()
    );
    assert_eq!(
        text(
            &c.t.state,
            "SELECT group_concat(due_date, ',') FROM (SELECT due_date FROM tasks ORDER BY due_date)"
        )
        .await,
        (0..4)
            .rev()
            .map(|n| (today - Days::new(n)).to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    assert_eq!(
        text(
            &c.t.state,
            "SELECT DISTINCT group_name || '|' || client_id || '|' || title FROM tasks"
        )
        .await,
        "Tekrarlayan|A|Yedekleri kontrol et"
    );
    assert_eq!(c.generate(today).await, 0);
    exec(&c.t.state, Box::leak(set_back.into_boxed_str())).await;
    assert_eq!(
        c.generate(today).await,
        0,
        "the unique index stops duplicates"
    );
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM tasks").await, 4);
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'task.generated'"
        )
        .await,
        4
    );
    assert_eq!(
        text(&c.t.state, "SELECT DISTINCT recurring_id FROM tasks").await,
        id
    );
}

#[tokio::test]
async fn generation_is_capped_per_run() {
    let c = ctx().await;
    let today = today(&c.t.state);
    c.add(&c.admin, json!({})).await;
    let back = format!(
        "UPDATE recurring_tasks SET next_date = '{}'",
        today - Days::new(1000)
    );
    exec(&c.t.state, Box::leak(back.into_boxed_str())).await;
    assert_eq!(c.generate(today).await, 366);
}

#[tokio::test]
async fn create_validates_and_sets_next_date() {
    let c = ctx().await;
    let r = c
        .add(
            &c.admin,
            json!({"freq": "weekly", "weekday": 1, "start_date": "2027-01-06"}),
        )
        .await;
    assert_eq!(r["next_date"], "2027-01-11");
    assert_eq!(r["active"], true);
    let r = c
        .add(
            &c.admin,
            json!({"freq": "monthly", "monthday": 31, "interval": 2, "start_date": "2027-02-01"}),
        )
        .await;
    assert_eq!(r["next_date"], "2027-02-28");
    let bad = |b: Value| {
        let mut body =
            json!({"title": "x", "assignee_id": c.admin.2, "freq": "daily", "interval": 1});
        for (k, v) in b.as_object().unwrap() {
            body[k] = v.clone();
        }
        c.post(&c.admin, "/api/recurring", body)
    };
    assert_eq!(
        bad(json!({"freq": "weekly"})).await,
        (422, json!({"error": "rule_invalid"}))
    );
    assert_eq!(
        bad(json!({"interval": 366})).await,
        (422, json!({"error": "rule_invalid"}))
    );
    assert_eq!(
        bad(json!({"freq": "yearly"})).await,
        (422, json!({"error": "rule_invalid"}))
    );
    assert_eq!(
        bad(json!({"start_date": "2020-01-01"})).await,
        (422, json!({"error": "date_invalid"}))
    );
    assert_eq!(
        bad(json!({"assignee_id": c.client.2})).await,
        (422, json!({"error": "assignee_invalid"}))
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'recurring.created'"
        )
        .await,
        2
    );
}

#[tokio::test]
async fn pause_and_resume_does_not_backfill() {
    let c = ctx().await;
    let today = today(&c.t.state);
    let r = c
        .add(
            &c.admin,
            json!({"start_date": (today + Days::new(1)).to_string()}),
        )
        .await;
    let path = format!("/api/recurring/{}/active", r["id"].as_str().unwrap());
    assert_eq!(
        c.post(&c.admin, &path, json!({"active": false})).await.1["active"],
        false
    );
    let back = format!(
        "UPDATE recurring_tasks SET next_date = '{}'",
        today - Days::new(10)
    );
    exec(&c.t.state, Box::leak(back.into_boxed_str())).await;
    assert_eq!(c.generate(today).await, 0, "paused rules generate nothing");
    let (s, r) = c.post(&c.admin, &path, json!({"active": true})).await;
    assert_eq!((s, r["next_date"].clone()), (200, json!(today.to_string())));
    assert_eq!(c.generate(today).await, 1);
    assert_eq!(
        c.post(&c.admin, &path, json!({"active": true})).await.0,
        200
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'recurring.paused'"
        )
        .await,
        1
    );
    assert_eq!(
        scalar(
            &c.t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'recurring.resumed'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn recurring_visibility() {
    let c = ctx().await;
    let own = c.add(&c.partner, json!({"title": "kendi"})).await;
    let on_a = c
        .add(&c.admin, json!({"title": "A", "client_id": "A"}))
        .await;
    let on_b = c
        .add(&c.admin, json!({"title": "B", "client_id": "B"}))
        .await;
    let (_, l) = c.get(&c.partner, "/api/recurring").await;
    let mut titles: Vec<&str> = l["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap())
        .collect();
    titles.sort();
    assert_eq!(
        titles,
        ["kendi"],
        "a partner sees only rules assigned to them (demo P.tasks)"
    );
    let active = |r: &Value| format!("/api/recurring/{}/active", r["id"].as_str().unwrap());
    assert_eq!(
        c.post(&c.partner, &active(&on_b), json!({"active": false}))
            .await
            .0,
        404
    );
    assert_eq!(
        c.post(&c.partner, &active(&on_a), json!({"active": false}))
            .await
            .0,
        404
    );
    assert_eq!(
        c.post(&c.partner, &active(&own), json!({"active": false}))
            .await
            .0,
        200
    );
    assert_eq!(
        c.post(
            &c.partner,
            "/api/recurring",
            json!({"title": "x", "assignee_id": c.admin.2, "freq": "daily", "interval": 1})
        )
        .await
        .1,
        json!({"error": "assignee_invalid"})
    );
    assert_eq!(c.get(&c.client, "/api/recurring").await.0, 404);
    assert_eq!(
        c.post(&c.client, &active(&own), json!({"active": false}))
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn a_new_rule_due_today_creates_its_task_at_once() {
    let c = ctx().await;
    c.add(&c.admin, json!({})).await;
    assert_eq!(scalar(&c.t.state, "SELECT COUNT(*) FROM tasks").await, 1);
    assert_eq!(
        text(&c.t.state, "SELECT next_date FROM recurring_tasks").await,
        (today(&c.t.state) + Days::new(1)).to_string()
    );
    c.add(
        &c.admin,
        json!({"start_date": (today(&c.t.state) + Days::new(5)).to_string()}),
    )
    .await;
    assert_eq!(
        scalar(&c.t.state, "SELECT COUNT(*) FROM tasks").await,
        1,
        "a future rule waits"
    );
}

#[tokio::test]
async fn resume_keeps_the_rule_rhythm() {
    let c = ctx().await;
    let today = today(&c.t.state);
    let r = c
        .add(
            &c.admin,
            json!({"interval": 3, "start_date": (today + Days::new(1)).to_string()}),
        )
        .await;
    let path = format!("/api/recurring/{}/active", r["id"].as_str().unwrap());
    assert_eq!(
        c.post(&c.admin, &path, json!({"active": false})).await.0,
        200
    );
    let back = format!(
        "UPDATE recurring_tasks SET next_date = '{}'",
        today - Days::new(4)
    );
    exec(&c.t.state, Box::leak(back.into_boxed_str())).await;
    let (_, r) = c.post(&c.admin, &path, json!({"active": true})).await;
    assert_eq!(
        r["next_date"],
        json!((today + Days::new(2)).to_string()),
        "today-4, today-1, today+2"
    );
}

#[tokio::test]
async fn archived_client_rules_generate_nothing_and_do_not_backfill() {
    let c = ctx().await;
    let today = today(&c.t.state);
    c.add(
        &c.admin,
        json!({"client_id": "A", "start_date": (today + Days::new(1)).to_string()}),
    )
    .await;
    exec(
        &c.t.state,
        "UPDATE clients SET archived_at = '2026-01-01T00:00:00Z' WHERE id = 'A'",
    )
    .await;
    let back = format!(
        "UPDATE recurring_tasks SET next_date = '{}'",
        today - Days::new(2)
    );
    exec(&c.t.state, Box::leak(back.into_boxed_str())).await;
    assert_eq!(c.generate(today).await, 0);
    assert_eq!(
        text(&c.t.state, "SELECT next_date FROM recurring_tasks").await,
        (today + Days::new(1)).to_string()
    );
}
