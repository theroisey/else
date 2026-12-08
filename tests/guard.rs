mod support;

use std::sync::atomic::{AtomicUsize, Ordering};

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use roisey_else::app::AppState;
use roisey_else::auth::{Actor, Role, Writer};
use roisey_else::db::DbError;
use roisey_else::error::ApiError;
use roisey_else::{audit, idempotency};
use serde_json::{Value, json};
use support::*;

static ECHO_RUNS: AtomicUsize = AtomicUsize::new(0);

async fn whoami(actor: Actor) -> Json<Value> {
    let e = actor.effective();
    Json(json!({ "user_id": e.user_id, "role": e.role.as_str() }))
}

async fn echo(
    State(state): State<AppState>,
    w: Writer,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let rid = body["request_id"]
        .as_str()
        .and_then(|s| uuid::Uuid::parse_str(s).ok())
        .ok_or(ApiError::Invalid("request_id"))?;
    let actor = w.actor().clone();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor.user_id, rid, |tx| {
                let n = ECHO_RUNS.fetch_add(1, Ordering::SeqCst) + 1;
                audit::record(tx, &actor, "echo.ran", "echo", "x")?;
                Ok(json!({ "runs": n, "salt": uuid::Uuid::new_v4().to_string() }))
            })
        })
        .await?;
    Ok(Json(out))
}

fn app() -> TestApp {
    test_app_with(
        Router::new()
            .route("/api/_whoami", get(whoami))
            .route("/api/_echo", post(echo)),
    )
}

#[tokio::test]
async fn no_cookie_is_401() {
    let t = app();
    let (status, body, _) = req("GET", "/api/_whoami").send(&t.router).await;
    assert_eq!(status, 401);
    assert_eq!(body, json!({"error": "unauthorized"}));
    let (status, _, _) = req("GET", "/api/_whoami")
        .cookie("else_session=nope")
        .send(&t.router)
        .await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn write_requires_exact_origin_and_session_csrf() {
    let t = app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (_, other_csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let body = || json!({"request_id": uuid::Uuid::new_v4().to_string()});

    let (s, b, _) = req("POST", "/api/_echo")
        .cookie(&cookie)
        .header("x-csrf", &csrf)
        .json(body())
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (403, json!({"error": "bad_origin"})));

    let (s, b, _) = req("POST", "/api/_echo")
        .cookie(&cookie)
        .header("origin", "http://evil.local")
        .header("x-csrf", &csrf)
        .json(body())
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (403, json!({"error": "bad_origin"})));

    let (s, b, _) = req("POST", "/api/_echo")
        .auth(&cookie, &other_csrf)
        .json(body())
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (403, json!({"error": "bad_csrf"})));

    let (s, b, _) = req("POST", "/api/_echo")
        .cookie(&cookie)
        .header("origin", ORIGIN)
        .json(body())
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (403, json!({"error": "bad_csrf"})));

    let (s, _, _) = req("POST", "/api/_echo")
        .auth(&cookie, &csrf)
        .json(body())
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
}

#[tokio::test]
async fn view_as_session_cannot_write() {
    let t = app();
    let (cookie, csrf, admin_id) = login_as(&t.state, Role::Admin, None).await;
    let (_, _, partner_id) = login_as(&t.state, Role::Partner, None).await;
    let (a, p) = (admin_id.clone(), partner_id.clone());
    t.state
        .db
        .write(move |tx| {
            tx.execute(
                "UPDATE sessions SET view_as_user_id = ?1 WHERE user_id = ?2",
                [&p, &a],
            )?;
            Ok::<_, DbError>(())
        })
        .await
        .unwrap();

    let (s, b, _) = req("POST", "/api/_echo")
        .auth(&cookie, &csrf)
        .json(json!({"request_id": uuid::Uuid::new_v4().to_string()}))
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (403, json!({"error": "read_only"})));

    let (s, b, _) = req("GET", "/api/_whoami")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(b["role"], "partner");
    assert_eq!(b["user_id"], partner_id);
}

#[tokio::test]
async fn expired_session_is_401() {
    let t = app();
    let (cookie, _, id) = login_as(&t.state, Role::Admin, None).await;
    t.state
        .db
        .write(move |tx| {
            tx.execute(
                "UPDATE sessions SET expires_at = '2000-01-01T00:00:00Z' WHERE user_id = ?1",
                [&id],
            )?;
            Ok::<_, DbError>(())
        })
        .await
        .unwrap();
    let (s, _, _) = req("GET", "/api/_whoami")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 401);
}

#[tokio::test]
async fn idempotent_request_returns_first_response() {
    let t = app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let body = json!({"request_id": uuid::Uuid::new_v4().to_string()});
    let (s1, b1, _) = req("POST", "/api/_echo")
        .auth(&cookie, &csrf)
        .json(body.clone())
        .send(&t.router)
        .await;
    let (s2, b2, _) = req("POST", "/api/_echo")
        .auth(&cookie, &csrf)
        .json(body)
        .send(&t.router)
        .await;
    assert_eq!((s1.as_u16(), s2.as_u16()), (200, 200));
    assert_eq!(b1, b2);
    // Each test has its own DB, so audit rows count handler runs for this app only.
    let audits: i64 = t
        .state
        .db
        .read(|c| {
            Ok::<_, DbError>(c.query_row(
                "SELECT COUNT(*) FROM audit WHERE action = 'echo.ran'",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(audits, 1);
}

#[tokio::test]
async fn request_id_of_another_user_is_conflict() {
    let t = app();
    let (c1, k1, _) = login_as(&t.state, Role::Admin, None).await;
    let (c2, k2, _) = login_as(&t.state, Role::Admin, None).await;
    let body = json!({"request_id": uuid::Uuid::new_v4().to_string()});
    let (s1, _, _) = req("POST", "/api/_echo")
        .auth(&c1, &k1)
        .json(body.clone())
        .send(&t.router)
        .await;
    let (s2, b2, _) = req("POST", "/api/_echo")
        .auth(&c2, &k2)
        .json(body)
        .send(&t.router)
        .await;
    assert_eq!(s1, 200);
    assert_eq!(
        (s2.as_u16(), b2),
        (409, json!({"error": "request_id_reused"}))
    );
}

#[tokio::test]
async fn session_cookie_slides_with_the_server_expiry() {
    let t = app();
    let (cookie, _, id) = login_as(&t.state, Role::Admin, None).await;
    let (_, _, res) = req("GET", "/api/_whoami")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert!(
        res.headers().get("set-cookie").is_none(),
        "fresh session: no reissue"
    );
    t.state
        .db
        .write(move |tx| {
            tx.execute(
                "UPDATE sessions SET last_seen_at = '2000-01-01T00:00:00Z' WHERE user_id = ?1",
                [&id],
            )?;
            Ok::<_, DbError>(())
        })
        .await
        .unwrap();
    let (s, _, res) = req("GET", "/api/_whoami")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let set = res
        .headers()
        .get("set-cookie")
        .expect("reissued cookie")
        .to_str()
        .unwrap();
    assert!(set.starts_with(&format!("{cookie};")), "{set}");
    assert!(
        set.contains("Max-Age=2592000") && set.contains("HttpOnly"),
        "{set}"
    );
}
