#![allow(dead_code)]

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, Response, StatusCode};
use http_body_util::BodyExt;
use roisey_else::app::{AppState, router_with};
use roisey_else::auth::Role;
use roisey_else::auth::mailer::{MailError, Mailer};
use roisey_else::auth::session;
use roisey_else::config::Config;
use roisey_else::db::{Db, DbError};
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;

pub const ORIGIN: &str = "http://test.local";

/// Records every code instead of sending mail.
#[derive(Default)]
pub struct MemoryMailer {
    pub sent: Mutex<Vec<(String, String)>>,
}

impl Mailer for MemoryMailer {
    fn send_code<'a>(
        &'a self,
        to: &'a str,
        code: &'a str,
        _locale: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + 'a>> {
        self.sent
            .lock()
            .unwrap()
            .push((to.to_owned(), code.to_owned()));
        Box::pin(async { Ok(()) })
    }
}

pub struct TestApp {
    pub router: Router,
    pub state: AppState,
    pub mailer: Arc<MemoryMailer>,
    pub dir: TempDir,
}

pub fn test_app() -> TestApp {
    test_app_with(Router::new())
}

pub fn test_app_with(extra: Router<AppState>) -> TestApp {
    let mailer = Arc::new(MemoryMailer::default());
    let mut t = test_app_with_mailer(extra, mailer.clone());
    t.mailer = mailer;
    t
}

/// Test app with a custom mailer (`TestApp::mailer` is then an unused MemoryMailer).
pub fn test_app_with_mailer(extra: Router<AppState>, custom: Arc<dyn Mailer>) -> TestApp {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().to_str().unwrap().to_owned();
    let config = Config::from_lookup(|k| match k {
        "PUBLIC_ORIGIN" => Some(ORIGIN.into()),
        "DATA_DIR" | "WEB_DIR" => Some(d.clone()),
        "COOKIE_SECURE" => Some("false".into()),
        // Tests pick the client IP through X-Forwarded-For; no header means "unknown".
        "TRUST_PROXY" => Some("true".into()),
        _ => None,
    })
    .unwrap();
    let db = Db::open(&dir.path().join("else.db")).unwrap();
    let mailer = Arc::new(MemoryMailer::default());
    let state = AppState::new(db, config, custom);
    TestApp {
        router: router_with(state.clone(), extra),
        state,
        mailer,
        dir,
    }
}

/// Creates an active user of `role` and a session for it directly in the DB.
/// Returns (`Cookie` header value, csrf, user id).
pub async fn login_as(
    state: &AppState,
    role: Role,
    client_id: Option<&str>,
) -> (String, String, String) {
    let client_id = client_id.map(str::to_owned);
    state
        .db
        .write(move |tx| {
            let id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO users(id, email, name, role, client_id, status, activated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'active', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
                rusqlite::params![
                    id,
                    format!("{id}@x.test"),
                    format!("User {}", &id[..4]),
                    role.as_str(),
                    client_id
                ],
            )?;
            let (token, csrf) = session::create(tx, &id)?;
            Ok::<_, DbError>((format!("{}={token}", session::COOKIE), csrf, id))
        })
        .await
        .unwrap()
}

pub async fn insert_client(state: &AppState, id: &str, name: &str) {
    let (id, name) = (id.to_owned(), name.to_owned());
    state
        .db
        .write(move |tx| {
            tx.execute(
                "INSERT INTO clients(id, name) VALUES (?1, ?2)",
                [&id, &name],
            )?;
            Ok::<_, DbError>(())
        })
        .await
        .unwrap();
}

/// Inserts a user with the given status and returns its id.
pub async fn insert_user(
    state: &AppState,
    email: &str,
    role: Role,
    client_id: Option<&str>,
    status: &str,
) -> String {
    let (email, client_id, status) = (
        email.to_owned(),
        client_id.map(str::to_owned),
        status.to_owned(),
    );
    state
        .db
        .write(move |tx| {
            let id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO users(id, email, name, role, client_id, status, activated_at)
                 VALUES (?1, ?2, 'Test User', ?3, ?4, ?5, CASE WHEN ?5 = 'invited' THEN NULL ELSE strftime('%Y-%m-%dT%H:%M:%SZ', 'now') END)",
                rusqlite::params![id, email, role.as_str(), client_id, status],
            )?;
            Ok::<_, DbError>(id)
        })
        .await
        .unwrap()
}

/// Runs a scalar SQL query (test inspection only).
pub async fn scalar(state: &AppState, sql: &'static str) -> i64 {
    state
        .db
        .read(move |c| Ok::<_, DbError>(c.query_row(sql, [], |r| r.get(0))?))
        .await
        .unwrap()
}

/// Runs a SQL statement on the writer (test setup only).
pub async fn exec(state: &AppState, sql: &'static str) {
    state
        .db
        .write(move |tx| Ok::<_, DbError>(tx.execute_batch(sql)?))
        .await
        .unwrap();
}

impl MemoryMailer {
    /// Waits until at least `n` mails were recorded (mail is sent off the request path).
    pub async fn wait_for(&self, n: usize) -> Vec<(String, String)> {
        for _ in 0..200 {
            if self.sent.lock().unwrap().len() >= n {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        self.sent.lock().unwrap().clone()
    }
    /// Lets background send tasks run, then returns what was recorded.
    pub async fn settle(&self) -> Vec<(String, String)> {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        self.sent.lock().unwrap().clone()
    }
}

/// `Set-Cookie` value for `else_session` as a `Cookie` header value (`name=token`).
pub fn session_cookie(res: &Response<()>) -> Option<String> {
    res.headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|v| v.starts_with("else_session="))
        .map(|v| v.split(';').next().unwrap().to_owned())
}

pub struct Req {
    method: &'static str,
    uri: String,
    headers: Vec<(String, String)>,
    body: Option<Value>,
}

pub fn req(method: &'static str, uri: &str) -> Req {
    Req {
        method,
        uri: uri.into(),
        headers: vec![],
        body: None,
    }
}

impl Req {
    pub fn header(mut self, k: &str, v: &str) -> Self {
        self.headers.push((k.into(), v.into()));
        self
    }
    pub fn cookie(self, c: &str) -> Self {
        self.header("cookie", c)
    }
    /// Adds the exact Origin and the given CSRF token.
    pub fn auth(self, cookie: &str, csrf: &str) -> Self {
        self.cookie(cookie)
            .header("origin", ORIGIN)
            .header("x-csrf", csrf)
    }
    pub fn json(mut self, v: Value) -> Self {
        self.body = Some(v);
        self
    }
    pub async fn send(self, app: &Router) -> (StatusCode, Value, Response<()>) {
        let mut b = Request::builder().method(self.method).uri(&self.uri);
        for (k, v) in &self.headers {
            b = b.header(k, v);
        }
        let body = match self.body {
            Some(v) => {
                b = b.header("content-type", "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let res = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
        let (parts, body) = res.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        let json = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into()))
        };
        (parts.status, json, Response::from_parts(parts, ()))
    }
}
