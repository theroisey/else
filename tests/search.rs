mod support;

use roisey_else::auth::Role;
use serde_json::{Value, json};
use support::*;

type Who = (String, String, String);

async fn search(t: &TestApp, who: &Who, q: &str) -> Vec<(String, String)> {
    let uri = format!("/api/search?q={}", urlencode(q));
    let (s, b, _) = req("GET", &uri).cookie(&who.0).send(&t.router).await;
    assert_eq!(s, 200, "{b}");
    b.as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["kind"].as_str().unwrap().to_owned(),
                i["title"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

async fn sql(t: &TestApp, s: String) {
    exec(&t.state, Box::leak(s.into_boxed_str())).await;
}

struct Ctx {
    t: TestApp,
    admin: Who,
    partner: Who,
    client: Who,
}

async fn ctx() -> Ctx {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa Kozmetik").await;
    insert_client(&t.state, "B", "Beta Kozmetik").await;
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
    let (ra, _) = insert_request(&t.state, "A", "dev", None, None).await;
    let (rb, _) = insert_request(&t.state, "B", "dev", None, None).await;
    sql(
        &t,
        format!("UPDATE requests SET title = 'Kozmetik sepet hatası' WHERE id IN ('{ra}', '{rb}')"),
    )
    .await;
    sql(&t, format!("INSERT INTO tasks(id, title, client_id, assignee_id) VALUES ('ta', 'Kozmetik raporu A', 'A', '{}'), ('tb', 'Kozmetik raporu B', 'B', '{}')", admin.2, admin.2)).await;
    Ctx {
        t,
        admin,
        partner,
        client,
    }
}

#[tokio::test]
async fn search_obeys_visibility() {
    let c = ctx().await;
    let all = search(&c.t, &c.admin, "kozmetik").await;
    assert_eq!(all.iter().filter(|(k, _)| k == "client").count(), 2);
    assert_eq!(all.iter().filter(|(k, _)| k == "request").count(), 2);
    assert_eq!(all.iter().filter(|(k, _)| k == "task").count(), 2);
    let p = search(&c.t, &c.partner, "KOZMETİK").await;
    let p2 = search(&c.t, &c.partner, "kozmetik").await;
    assert_eq!(p, p2, "Turkish capitals fold");
    assert_eq!(
        p2,
        [
            ("client".into(), "Alfa Kozmetik".into()),
            ("request".into(), "Kozmetik sepet hatası".into()),
            ("task".into(), "Kozmetik raporu A".into()),
        ]
    );
    let cl = search(&c.t, &c.client, "kozmetik").await;
    assert_eq!(
        cl,
        [("request".to_string(), "Kozmetik sepet hatası".to_string())]
    );
    assert_eq!(
        search(&c.t, &c.client, "#1001").await,
        Vec::<(String, String)>::new(),
        "B's request"
    );
    assert_eq!(search(&c.t, &c.client, "1000").await.len(), 1);
    assert_eq!(search(&c.t, &c.admin, "#1001").await.len(), 1);
    assert_eq!(search(&c.t, &c.admin, "   ").await.len(), 0);
    assert_eq!(search(&c.t, &c.admin, &"a".repeat(101)).await.len(), 0);
}

#[tokio::test]
async fn search_escapes_like() {
    let c = ctx().await;
    insert_client(&c.t.state, "P", "Yüzde %50 Ltd").await;
    insert_client(&c.t.state, "U", "Alt_Çizgi AŞ").await;
    insert_client(&c.t.state, "Q", "O'Neil Ltd").await;
    assert_eq!(
        search(&c.t, &c.admin, "%").await,
        [("client".to_string(), "Yüzde %50 Ltd".to_string())]
    );
    assert_eq!(
        search(&c.t, &c.admin, "_").await,
        [("client".to_string(), "Alt_Çizgi AŞ".to_string())]
    );
    assert_eq!(
        search(&c.t, &c.admin, "'").await,
        [("client".to_string(), "O'Neil Ltd".to_string())]
    );
    assert_eq!(search(&c.t, &c.admin, "\\").await.len(), 0);
}

#[tokio::test]
async fn search_caps_and_orders() {
    let c = ctx().await;
    for i in 0..12 {
        insert_client(&c.t.state, &format!("Z{i}"), &format!("Zeta {i:02}")).await;
    }
    let r = search(&c.t, &c.admin, "zeta").await;
    assert_eq!(r.len(), 8);
    assert_eq!(r[0].1, "Zeta 00");
    let (s, b, _) = req("GET", "/api/search?q=sepet")
        .cookie(&c.admin.0)
        .send(&c.t.router)
        .await;
    assert_eq!(s, 200);
    let first: &Value = &b[0];
    assert_eq!(first["kind"], "request");
    assert_eq!(first["sub"], json!("#1000 · Alfa Kozmetik · new"));
}

#[test]
fn fold_meets_turkish_spellings() {
    use roisey_else::routes::search::fold;
    assert_eq!(fold("IŞIK"), fold("işik"));
    assert_eq!(fold("Işık"), "isik");
    assert_eq!(fold("ÇAĞRI Ödül"), "cagri odul");
}

#[tokio::test]
async fn search_keeps_room_for_requests_and_numbers_first() {
    let c = ctx().await;
    for i in 0..12 {
        insert_client(&c.t.state, &format!("K{i}"), &format!("Kozmetik Ek {i:02}")).await;
    }
    let r = search(&c.t, &c.admin, "kozmetik").await;
    assert_eq!(r.len(), 8);
    assert!(r.iter().any(|(k, _)| k == "request"), "{r:?}");
    assert!(r.iter().any(|(k, _)| k == "task"), "{r:?}");
    for i in 0..9 {
        insert_client(&c.t.state, &format!("N{i}"), &format!("Firma 1000-{i}")).await;
    }
    let r = search(&c.t, &c.admin, "1000").await;
    assert_eq!(
        r[0],
        ("request".to_string(), "Kozmetik sepet hatası".to_string()),
        "{r:?}"
    );
}

#[test]
fn fold_handles_circumflex_and_decomposed_text() {
    use roisey_else::routes::search::fold;
    assert_eq!(fold("Kâğıt"), "kagit");
    assert_eq!(fold("Îmâr Ûmit"), "imar umit");
    assert_eq!(fold("Is\u{327}ık"), fold("Işık"));
}
