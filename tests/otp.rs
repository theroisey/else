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

async fn request_code_from(t: &TestApp, email: &str, ip: &str) -> u16 {
    req("POST", "/api/auth/code")
        .header("origin", ORIGIN)
        .header("x-forwarded-for", ip)
        .json(json!({ "email": email }))
        .send(&t.router)
        .await
        .0
        .as_u16()
}

async fn verify_from(t: &TestApp, email: &str, code: &str, ip: &str) -> u16 {
    req("POST", "/api/auth/verify")
        .header("origin", ORIGIN)
        .header("x-forwarded-for", ip)
        .json(json!({ "email": email, "code": code }))
        .send(&t.router)
        .await
        .0
        .as_u16()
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
async fn delivery_carries_the_recipients_name_and_language() {
    let t = app();
    let id = insert_user(&t.state, "ion@x.test", Role::Admin, None, "active").await;
    t.state
        .db
        .write(move |tx| {
            tx.execute(
                "UPDATE users SET name = 'Ion Popescu', locale = 'ro' WHERE id = ?1",
                [&id],
            )?;
            Ok::<_, roisey_else::db::DbError>(())
        })
        .await
        .unwrap();
    assert_eq!(request_code(&t, "ion@x.test").await.0, 200);
    t.mailer.wait_for(1).await;
    assert_eq!(
        t.mailer.details.lock().unwrap().clone(),
        vec![("Ion Popescu".to_owned(), "ro".to_owned())]
    );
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

const SHIFT_61S: &str = "UPDATE otp_challenges SET created_at = strftime('%Y-%m-%dT%H:%M:%SZ', created_at, '-61 seconds')";

#[tokio::test]
async fn foreign_ip_cannot_lock_out_the_victim() {
    let t = app();
    insert_user(&t.state, "boss@x.test", Role::Admin, None, "active").await;
    // Attacker exhausts its own budget and burns every challenge it creates.
    for _ in 0..6 {
        assert_eq!(
            request_code_from(&t, "boss@x.test", "198.51.100.7").await,
            200
        );
        for _ in 0..5 {
            verify_from(&t, "boss@x.test", "000000", "198.51.100.7").await;
        }
        exec(&t.state, SHIFT_61S).await;
    }
    let before = t.mailer.settle().await.len();
    assert_eq!(
        request_code_from(&t, "boss@x.test", "203.0.113.9").await,
        200
    );
    let sent = t.mailer.wait_for(before + 1).await;
    assert_eq!(sent.len(), before + 1, "victim still gets a code");
    let code = sent.last().unwrap().1.clone();
    assert_eq!(
        verify_from(&t, "boss@x.test", &code, "203.0.113.9").await,
        200
    );
}

#[tokio::test]
async fn code_only_verifies_from_the_requesting_ip() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    request_code_from(&t, "a@x.test", "203.0.113.9").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    assert_eq!(
        verify_from(&t, "a@x.test", &code, "198.51.100.7").await,
        422
    );
    assert_eq!(verify_from(&t, "a@x.test", &code, "203.0.113.9").await, 200);
}

#[tokio::test]
async fn email_wide_hourly_cap_limits_sends_across_ips() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    for i in 0..21 {
        request_code_from(&t, "a@x.test", &format!("198.51.100.{i}")).await;
    }
    assert_eq!(t.mailer.settle().await.len(), 20);
}

#[tokio::test]
async fn daily_failure_cap_blocks_ips_that_already_failed() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    // 50 failed guesses from one IP earlier today (outside the hourly window).
    exec(
        &t.state,
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10)
         INSERT INTO otp_challenges(id, email, code_hash, attempts, ip, expires_at, created_at, consumed_at)
         SELECT 'old' || i, 'a@x.test', 'x', 5, '198.51.100.7',
                strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-2 hours'),
                strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-2 hours'),
                strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-2 hours') FROM n",
    )
    .await;
    request_code_from(&t, "a@x.test", "198.51.100.7").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    assert_eq!(
        verify_from(&t, "a@x.test", &code, "198.51.100.7").await,
        422,
        "attacker IP blocked"
    );

    request_code_from(&t, "a@x.test", "203.0.113.9").await;
    let code = t.mailer.wait_for(2).await[1].1.clone();
    assert_eq!(
        verify_from(&t, "a@x.test", &code, "203.0.113.9").await,
        200,
        "clean IP still works"
    );
}

#[test]
fn ipv6_rate_key_uses_the_slash_64() {
    use roisey_else::routes::auth::rate_key;
    assert_eq!(rate_key("2001:db8:1:2:aaaa::1"), "2001:db8:1:2::/64");
    assert_eq!(rate_key("2001:db8:1:2:bbbb::9"), "2001:db8:1:2::/64");
    assert_eq!(rate_key("203.0.113.9"), "203.0.113.9");
}

async fn audit_actions(t: &TestApp) -> Vec<String> {
    t.state
        .db
        .read(|c| {
            let mut st = c.prepare("SELECT action || '|' || COALESCE(actor_id, '') || '|' || entity_id FROM audit ORDER BY id")?;
            let v = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
            Ok::<_, roisey_else::db::DbError>(v)
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn login_logout_and_activation_are_audited() {
    let t = app();
    let id = insert_user(&t.state, "new@x.test", Role::Partner, None, "invited").await;
    request_code(&t, "new@x.test").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    let (s, body, cookie) = verify(&t, "new@x.test", &code).await;
    assert_eq!(s, 200);
    let csrf = body["csrf"].as_str().unwrap().to_owned();
    let (s, _, _) = req("POST", "/api/auth/logout")
        .auth(&cookie.unwrap(), &csrf)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(
        audit_actions(&t).await,
        vec![
            format!("user.activated|{id}|{id}"),
            format!("auth.login|{id}|{id}"),
            format!("auth.logout|{id}|{id}"),
        ]
    );
}

#[tokio::test]
async fn stale_auth_rows_are_pruned() {
    let t = app();
    insert_user(&t.state, "a@x.test", Role::Admin, None, "active").await;
    let old_user = insert_user(&t.state, "old@x.test", Role::Admin, None, "active").await;
    exec(
        &t.state,
        "INSERT INTO otp_challenges(id, email, code_hash, ip, expires_at, created_at)
            VALUES ('old', 'x@x.test', 'h', 'unknown', '2000-01-01T00:00:00Z', '2000-01-01T00:00:00Z');
         INSERT INTO idempotency(request_id, user_id, response, created_at)
            VALUES ('old', 'u', '{}', '2000-01-01T00:00:00Z');",
    )
    .await;
    t.state
        .db
        .write(move |tx| {
            tx.execute(
                "INSERT INTO sessions(id, user_id, token_hash, csrf, expires_at) VALUES ('old', ?1, 'h', 'c', '2000-01-01T00:00:00Z')",
                [&old_user],
            )?;
            Ok::<_, roisey_else::db::DbError>(())
        })
        .await
        .unwrap();
    request_code(&t, "a@x.test").await;
    let code = t.mailer.wait_for(1).await[0].1.clone();
    assert_eq!(verify(&t, "a@x.test", &code).await.0, 200);
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM otp_challenges WHERE id = 'old'"
        )
        .await,
        0
    );
    assert_eq!(
        scalar(&t.state, "SELECT COUNT(*) FROM sessions WHERE id = 'old'").await,
        0
    );
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM idempotency WHERE request_id = 'old'"
        )
        .await,
        0
    );
}

struct FailingMailer;

impl roisey_else::auth::mailer::Mailer for FailingMailer {
    fn send_code<'a>(
        &'a self,
        _: &'a roisey_else::auth::otp::Delivery,
    ) -> roisey_else::auth::mailer::MailFuture<'a> {
        Box::pin(async { Err(roisey_else::auth::mailer::MailError("relay down".into())) })
    }
}

#[tokio::test]
async fn consecutive_send_failures_are_counted() {
    let t = test_app_with_mailer(Router::new(), std::sync::Arc::new(FailingMailer));
    for i in 0..3 {
        insert_user(
            &t.state,
            &format!("u{i}@x.test"),
            Role::Admin,
            None,
            "active",
        )
        .await;
        assert_eq!(
            request_code(&t, &format!("u{i}@x.test")).await,
            (200, json!({}))
        );
    }
    for _ in 0..100 {
        if t.state.mail_health.consecutive_failures() == 3 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert_eq!(t.state.mail_health.consecutive_failures(), 3);
    assert_eq!(t.state.mail_health.in_flight(), 0);
}
