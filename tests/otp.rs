mod support;

use axum::routing::get;
use axum::{Json, Router};
use roisey_else::auth::{Actor, Role};
use serde_json::{Value, json};
use support::*;

async fn whoami(actor: Actor) -> Json<Value> {
    Json(json!({ "user_id": actor.user_id, "role": actor.role.as_str() }))
}

fn app() -> TestApp {
    test_app_with(Router::new().route("/api/_whoami", get(whoami)))
}

async fn request_code(t: &TestApp, email: &str) -> (u16, Value) {
    let (s, b, _) = req("POST", "/api/auth/code")
        .header("origin", ORIGIN)
        .json(json!({ "email": email }))
        .send(&t.router)
        .await;
    (s.as_u16(), b)
}

async fn verify(t: &TestApp, email: &str, code: &str) -> (u16, Value, Option<String>) {
    let (s, b, res) = req("POST", "/api/auth/verify")
        .header("origin", ORIGIN)
        .json(json!({ "email": email, "code": code }))
        .send(&t.router)
        .await;
    (s.as_u16(), b, session_cookie(&res))
}

fn wrong(code: &str) -> String {
    format!("{:06}", (code.parse::<u32>().unwrap() + 1) % 1_000_000)
}

#[tokio::test]
async fn known_user_receives_code_and_logs_in() {
    let t = app();
    insert_user(&t.state, "ayse@x.test", Role::Admin, None, "active").await;
    assert_eq!(request_code(&t, "  Ayse@X.test ").await, (200, json!({})));
    let sent = t.mailer.wait_for(1).await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, "ayse@x.test");
    assert!(sent[0].1.len() == 6 && sent[0].1.bytes().all(|b| b.is_ascii_digit()));

    let (s, body, cookie) = verify(&t, "ayse@x.test", &sent[0].1).await;
    assert_eq!(s, 200);
    assert!(body["csrf"].as_str().is_some_and(|c| c.len() >= 32));
    let cookie = cookie.expect("session cookie");
    let (s, b, _) = req("GET", "/api/_whoami")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(b["role"], "admin");
}

#[tokio::test]
async fn session_cookie_has_safe_attributes() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    request_code(&t, "a@x.test").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    let (_, _, res) = req("POST", "/api/auth/verify")
        .header("origin", ORIGIN)
        .json(json!({ "email": "a@x.test", "code": code }))
        .send(&t.router)
        .await;
    let raw = res
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    for part in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age=2592000"] {
        assert!(raw.contains(part), "{raw}");
    }
    assert!(
        !raw.contains("Secure"),
        "COOKIE_SECURE=false in tests: {raw}"
    );
}

#[tokio::test]
async fn request_code_for_unknown_email_is_indistinguishable() {
    let t = app();
    insert_user(&t.state, "off@x.test", Role::Partner, None, "disabled").await;
    assert_eq!(request_code(&t, "nobody@x.test").await, (200, json!({})));
    assert_eq!(request_code(&t, "off@x.test").await, (200, json!({})));
    assert_eq!(request_code(&t, "not-an-email").await, (200, json!({})));
    assert!(t.mailer.settle().await.is_empty());
    let (s, b, _) = verify(&t, "nobody@x.test", "000000").await;
    assert_eq!((s, b), (422, json!({"error": "invalid_code"})));
}

#[tokio::test]
async fn auth_posts_require_exact_origin() {
    let t = app();
    let (s, b, _) = req("POST", "/api/auth/code")
        .header("origin", "http://evil.local")
        .json(json!({ "email": "a@x.test" }))
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (403, json!({"error": "bad_origin"})));
}

#[tokio::test]
async fn code_is_single_use() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    request_code(&t, "a@x.test").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    assert_eq!(verify(&t, "a@x.test", &code).await.0, 200);
    let (s, b, c) = verify(&t, "a@x.test", &code).await;
    assert_eq!((s, b), (422, json!({"error": "invalid_code"})));
    assert!(c.is_none());
}

#[tokio::test]
async fn fifth_wrong_attempt_burns_challenge() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    request_code(&t, "a@x.test").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    for _ in 0..5 {
        assert_eq!(verify(&t, "a@x.test", &wrong(&code)).await.0, 422);
    }
    let (s, b, _) = verify(&t, "a@x.test", &code).await;
    assert_eq!((s, b), (422, json!({"error": "invalid_code"})));
}

#[tokio::test]
async fn expired_code_rejected() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    request_code(&t, "a@x.test").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    exec(
        &t.state,
        "UPDATE otp_challenges SET created_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-601 seconds')",
    )
    .await;
    assert_eq!(verify(&t, "a@x.test", &code).await.0, 422);
}

#[tokio::test]
async fn cooldown_and_hourly_limits() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    request_code(&t, "a@x.test").await;
    t.mailer.wait_for(1).await;
    assert_eq!(request_code(&t, "a@x.test").await, (200, json!({})));
    assert_eq!(t.mailer.settle().await.len(), 1, "cooldown");

    for n in 2..=5 {
        exec(
            &t.state,
            "UPDATE otp_challenges SET created_at = strftime('%Y-%m-%dT%H:%M:%SZ', created_at, '-61 seconds')",
        )
        .await;
        request_code(&t, "a@x.test").await;
        assert_eq!(t.mailer.wait_for(n).await.len(), n);
    }
    exec(
        &t.state,
        "UPDATE otp_challenges SET created_at = strftime('%Y-%m-%dT%H:%M:%SZ', created_at, '-61 seconds')",
    )
    .await;
    assert_eq!(request_code(&t, "a@x.test").await, (200, json!({})));
    assert_eq!(
        t.mailer.settle().await.len(),
        5,
        "6th within an hour must not send"
    );
}

#[tokio::test]
async fn ip_hourly_limit_stops_sending() {
    let t = app();
    for i in 0..31 {
        insert_user(
            &t.state,
            &format!("u{i}@x.test"),
            Role::Admin,
            None,
            "active",
        )
        .await;
    }
    for i in 0..31 {
        request_code(&t, &format!("u{i}@x.test")).await;
    }
    assert_eq!(t.mailer.settle().await.len(), 30);
}

#[tokio::test]
async fn invited_user_becomes_active_on_first_login() {
    let t = app();
    let id = insert_user(&t.state, "new@x.test", Role::Partner, None, "invited").await;
    request_code(&t, "new@x.test").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    assert_eq!(verify(&t, "new@x.test", &code).await.0, 200);
    let status: String = {
        let id = id.clone();
        t.state
            .db
            .read(move |c| {
                Ok::<_, roisey_else::db::DbError>(c.query_row(
                    "SELECT status FROM users WHERE id = ?1",
                    [&id],
                    |r| r.get(0),
                )?)
            })
            .await
            .unwrap()
    };
    assert_eq!(status, "active");
}

#[tokio::test]
async fn logout_deletes_session() {
    let t = app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (s, _, res) = req("POST", "/api/auth/logout")
        .auth(&cookie, &csrf)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let raw = res.headers().get("set-cookie").unwrap().to_str().unwrap();
    assert!(
        raw.starts_with("else_session=;") && raw.contains("Max-Age=0"),
        "{raw}"
    );
    assert_eq!(scalar(&t.state, "SELECT COUNT(*) FROM sessions").await, 0);
    let (s, _, _) = req("GET", "/api/_whoami")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 401);
}

#[tokio::test]
async fn create_admin_refuses_when_admin_exists() {
    let t = app();
    roisey_else::cli::create_admin(&t.state.db, "Boss@X.test", "Boss", false)
        .await
        .unwrap();
    assert!(
        roisey_else::cli::create_admin(&t.state.db, "two@x.test", "Two", false)
            .await
            .is_err()
    );
    roisey_else::cli::create_admin(&t.state.db, "two@x.test", "Two", true)
        .await
        .unwrap();
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM users WHERE role = 'admin' AND status = 'active'"
        )
        .await,
        2
    );
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM users WHERE email = 'boss@x.test'"
        )
        .await,
        1
    );
}
