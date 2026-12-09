mod support;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use roisey_else::auth::Role;
use roisey_else::domain::requests::Event;
use roisey_else::notify::notify;
use roisey_else::push::{Subscription, WebPushSender, drain, load_or_create_vapid};
use serde_json::{Value, json};
use support::*;

/// A browser-like subscription key pair: (p256dh, auth), both base64url.
fn browser_keys() -> (String, String) {
    let secret = loop {
        let bytes: [u8; 32] = rand::random();
        if let Ok(k) = p256::SecretKey::from_slice(&bytes) {
            break k;
        }
    };
    let public = secret.public_key().to_sec1_bytes();
    let auth: [u8; 16] = rand::random();
    (URL_SAFE_NO_PAD.encode(public), URL_SAFE_NO_PAD.encode(auth))
}

async fn subscribe(t: &TestApp, who: &(String, String, String), endpoint: &str) -> (u16, Value) {
    let (p, a) = browser_keys();
    let (s, b, _) = req("POST", "/api/push/subscriptions")
        .auth(&who.0, &who.1)
        .json(json!({"request_id": rid(), "endpoint": endpoint, "keys": {"p256dh": p, "auth": a}}))
        .send(&t.router)
        .await;
    (s.as_u16(), b)
}

async fn notify_admin(t: &TestApp, client: &str) -> String {
    let (id, _) = insert_request(&t.state, "A", "dev", None, None).await;
    exec(&t.state, "UPDATE requests SET title = 'Gizli başlık'").await;
    let (r, c) = (id.clone(), client.to_owned());
    t.state
        .db
        .write(move |tx| notify(tx, Event::Created, &r, &c))
        .await
        .unwrap();
    id
}

#[tokio::test]
async fn subscribe_then_drain_sends_minimal_payload() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    let client = login_as(&t.state, Role::Client, Some("A")).await;
    assert_eq!(
        subscribe(&t, &admin, "http://push.test/x").await,
        (422, json!({"error": "endpoint_invalid"}))
    );
    assert_eq!(
        subscribe(&t, &admin, "https://fcm.googleapis.com/fcm/send/a")
            .await
            .0,
        200
    );
    let (_, key, _) = req("GET", "/api/push/key")
        .cookie(&admin.0)
        .send(&t.router)
        .await;
    assert_eq!(key, json!({"key": "BFakeKey"}));
    let id = notify_admin(&t, &client.2).await;
    assert_eq!(drain(&t.state).await.unwrap(), 1);
    let sent = t.push.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, "https://fcm.googleapis.com/fcm/send/a");
    let body: Value = serde_json::from_slice(&sent[0].1).unwrap();
    assert_eq!(
        body,
        json!({"n": 1000, "k": "created", "u": format!("/requests/{id}"), "l": "tr"})
    );
    assert!(!String::from_utf8_lossy(&sent[0].1).contains("Gizli"));
    assert_eq!(drain(&t.state).await.unwrap(), 0, "already pushed");
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'push.subscribed'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn gone_subscription_is_removed() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    let client = login_as(&t.state, Role::Client, Some("A")).await;
    let lonely = login_as(&t.state, Role::Admin, None).await;
    subscribe(&t, &admin, "https://fcm.googleapis.com/fcm/send/gone").await;
    subscribe(&t, &admin, "https://fcm.googleapis.com/fcm/send/ok").await;
    t.push
        .gone
        .lock()
        .unwrap()
        .push("https://fcm.googleapis.com/fcm/send/gone".into());
    notify_admin(&t, &client.2).await;
    let _ = lonely;
    assert_eq!(
        drain(&t.state).await.unwrap(),
        2,
        "one per admin, even without a subscription"
    );
    assert_eq!(
        text(
            &t.state,
            "SELECT group_concat(endpoint) FROM push_subscriptions"
        )
        .await,
        "https://fcm.googleapis.com/fcm/send/ok"
    );
    assert_eq!(t.push.sent.lock().unwrap().len(), 1);
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM notifications WHERE pushed_at IS NULL"
        )
        .await,
        0
    );
}

#[tokio::test]
async fn unsubscribe_deletes_only_own_row() {
    let t = test_app();
    let a = login_as(&t.state, Role::Admin, None).await;
    let b = login_as(&t.state, Role::Admin, None).await;
    subscribe(&t, &a, "https://fcm.googleapis.com/fcm/send/a").await;
    let del = |who: &(String, String, String)| {
        req("DELETE", "/api/push/subscriptions")
            .auth(&who.0, &who.1)
            .json(json!({"request_id": rid(), "endpoint": "https://fcm.googleapis.com/fcm/send/a"}))
    };
    assert_eq!(del(&b).send(&t.router).await.0, 200);
    assert_eq!(
        scalar(&t.state, "SELECT COUNT(*) FROM push_subscriptions").await,
        1
    );
    assert_eq!(del(&a).send(&t.router).await.0, 200);
    assert_eq!(
        scalar(&t.state, "SELECT COUNT(*) FROM push_subscriptions").await,
        0
    );
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'push.unsubscribed'"
        )
        .await,
        1
    );
}

#[test]
fn vapid_key_is_created_once() {
    let dir = tempfile::tempdir().unwrap();
    let a = load_or_create_vapid(dir.path(), None).unwrap();
    let b = load_or_create_vapid(dir.path(), None).unwrap();
    assert_eq!(a.public_b64url, b.public_b64url);
    assert_eq!(URL_SAFE_NO_PAD.decode(&a.public_b64url).unwrap().len(), 65);
    let file = dir.path().join("vapid.json");
    assert!(file.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    // The environment key wins over the file.
    let other = tempfile::tempdir().unwrap();
    let c = load_or_create_vapid(other.path(), None).unwrap();
    let env = std::fs::read_to_string(other.path().join("vapid.json")).unwrap();
    let env: Value = serde_json::from_str(&env).unwrap();
    let d = load_or_create_vapid(dir.path(), env["private_key"].as_str()).unwrap();
    assert_eq!(d.public_b64url, c.public_b64url);
}

#[test]
fn web_push_sender_builds_encrypted_request() {
    let dir = tempfile::tempdir().unwrap();
    let sender = WebPushSender::new(
        load_or_create_vapid(dir.path(), None).unwrap(),
        "https://else.test",
    );
    let (p256dh, auth) = browser_keys();
    let sub = Subscription {
        endpoint: "https://fcm.googleapis.com/fcm/send/abc".into(),
        p256dh,
        auth,
    };
    let plain = br#"{"n":1000,"k":"created","u":"/requests/x"}"#;
    let r = sender.build(&sub, plain).unwrap();
    assert_eq!(r.uri(), "https://fcm.googleapis.com/fcm/send/abc");
    assert_eq!(r.headers()["content-encoding"], "aes128gcm");
    assert_eq!(r.headers()["ttl"], "86400");
    assert!(
        r.headers()["authorization"]
            .to_str()
            .unwrap()
            .starts_with("vapid t=")
    );
    assert_ne!(r.body().as_slice(), plain.as_slice());
}

#[tokio::test]
async fn subscription_endpoint_must_be_a_push_service_and_is_capped() {
    let t = test_app();
    let a = login_as(&t.state, Role::Admin, None).await;
    let bad = json!({"error": "endpoint_invalid"});
    for e in [
        "https://attacker.example/x",
        "https://127.0.0.1/x",
        "https://fcm.googleapis.com.evil.test/x",
        "https://user@fcm.googleapis.com/x",
    ] {
        assert_eq!(subscribe(&t, &a, e).await, (422, bad.clone()), "{e}");
    }
    for e in [
        "https://web.push.apple.com/x",
        "https://updates.push.services.mozilla.com/wpush/v2/x",
        "https://wns2-db5p.notify.windows.com/w/?token=x",
    ] {
        assert_eq!(subscribe(&t, &a, e).await.0, 200, "{e}");
    }
    for i in 0..12 {
        assert_eq!(
            subscribe(&t, &a, &format!("https://fcm.googleapis.com/fcm/send/n{i}"))
                .await
                .0,
            200
        );
    }
    assert_eq!(
        scalar(&t.state, "SELECT COUNT(*) FROM push_subscriptions").await,
        10,
        "oldest dropped"
    );
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM push_subscriptions WHERE endpoint LIKE '%/n11'"
        )
        .await,
        1
    );
}

#[test]
fn unreadable_vapid_file_is_an_error_not_a_new_key() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("vapid.json");
    std::fs::write(&file, b"\xff\xfe").unwrap();
    assert!(load_or_create_vapid(dir.path(), None).is_err());
    assert_eq!(
        std::fs::read(&file).unwrap(),
        b"\xff\xfe",
        "the file is left alone"
    );
}

#[tokio::test]
async fn push_worker_query_uses_the_unpushed_index() {
    let t = test_app();
    let plan = t
        .state
        .db
        .read(|c| {
            let mut st = c.prepare(&format!(
                "EXPLAIN QUERY PLAN {}",
                roisey_else::push::DRAIN_SQL
            ))?;
            let rows = st
                .query_map([], |r| r.get::<_, String>(3))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, roisey_else::db::DbError>(rows.join(" | "))
        })
        .await
        .unwrap();
    assert!(plan.contains("notifications_unpushed"), "{plan}");
}

#[tokio::test]
async fn reminder_push_has_no_text() {
    let t = test_app();
    let admin = login_as(&t.state, Role::Admin, None).await;
    assert_eq!(
        subscribe(&t, &admin, "https://fcm.googleapis.com/fcm/send/r")
            .await
            .0,
        200
    );
    let (s, _, _) = req("POST", "/api/reminders")
        .auth(&admin.0, &admin.1)
        .json(json!({"request_id": rid(), "text": "Gizli hatırlatma", "at": "2020-01-01T09:00"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    t.state
        .db
        .write(|tx| roisey_else::routes::reminders::fire_due(tx, chrono::Utc::now()))
        .await
        .unwrap();
    assert_eq!(drain(&t.state).await.unwrap(), 1);
    let sent = t.push.sent.lock().unwrap().clone();
    let body: Value = serde_json::from_slice(&sent[0].1).unwrap();
    assert_eq!(
        body,
        json!({"k": "reminder", "u": "/tasks?t=rem", "l": "tr"})
    );
    assert_eq!(drain(&t.state).await.unwrap(), 0);
}

#[tokio::test]
async fn payload_carries_recipient_locale() {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    let admin = login_as(&t.state, Role::Admin, None).await;
    let client = login_as(&t.state, Role::Client, Some("A")).await;
    assert_eq!(
        subscribe(&t, &admin, "https://fcm.googleapis.com/fcm/send/l")
            .await
            .0,
        200
    );
    exec(
        &t.state,
        "UPDATE users SET locale = 'de' WHERE role = 'admin'",
    )
    .await;
    notify_admin(&t, &client.2).await;
    assert_eq!(drain(&t.state).await.unwrap(), 1);
    let sent = t.push.sent.lock().unwrap().clone();
    let body: Value = serde_json::from_slice(&sent[0].1).unwrap();
    assert_eq!(body["l"], json!("de"));
}
