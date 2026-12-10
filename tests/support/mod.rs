#![allow(dead_code)]

pub mod legacy;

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
use roisey_else::auth::otp::Delivery;
use roisey_else::auth::session;
use roisey_else::config::Config;
use roisey_else::db::{Db, DbError};
use roisey_else::push::{PushFuture, PushOutcome, PushSender, Subscription};
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;

pub const ORIGIN: &str = "http://test.local";

/// Records every code instead of sending mail.
#[derive(Default)]
pub struct MemoryMailer {
    pub sent: Mutex<Vec<(String, String)>>,
    /// (name, locale) of each delivery, in the same order as `sent`.
    pub details: Mutex<Vec<(String, String)>>,
}

impl Mailer for MemoryMailer {
    fn send_code<'a>(
        &'a self,
        d: &'a Delivery,
    ) -> Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + 'a>> {
        self.details
            .lock()
            .unwrap()
            .push((d.name.clone(), d.locale.clone()));
        self.sent
            .lock()
            .unwrap()
            .push((d.to.clone(), d.code.clone()));
        Box::pin(async { Ok(()) })
    }
}

/// Records pushes instead of sending them; endpoints in `gone` answer Gone.
#[derive(Default)]
pub struct FakePush {
    pub sent: Mutex<Vec<(String, Vec<u8>)>>,
    pub gone: Mutex<Vec<String>>,
}

impl PushSender for FakePush {
    fn public_key(&self) -> &str {
        "BFakeKey"
    }
    fn send<'a>(&'a self, sub: &'a Subscription, payload: &'a [u8]) -> PushFuture<'a> {
        let outcome = if self.gone.lock().unwrap().contains(&sub.endpoint) {
            PushOutcome::Gone
        } else {
            self.sent
                .lock()
                .unwrap()
                .push((sub.endpoint.clone(), payload.to_vec()));
            PushOutcome::Sent
        };
        Box::pin(async move { outcome })
    }
}

pub struct TestApp {
    pub router: Router,
    pub state: AppState,
    pub mailer: Arc<MemoryMailer>,
    pub push: Arc<FakePush>,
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
    let push = Arc::new(FakePush::default());
    let state = AppState::new(db, config, custom, push.clone());
    TestApp {
        router: router_with(state.clone(), extra),
        state,
        mailer,
        push,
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
    raw: Option<(String, Vec<u8>)>,
}

pub fn req(method: &'static str, uri: &str) -> Req {
    Req {
        method,
        uri: uri.into(),
        headers: vec![],
        body: None,
        raw: None,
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
    /// A raw body with its content type (multipart uploads).
    pub fn raw(mut self, content_type: &str, bytes: Vec<u8>) -> Self {
        self.raw = Some((content_type.into(), bytes));
        self
    }
    /// Sends and returns the raw response body.
    pub async fn send_bytes(self, app: &Router) -> (StatusCode, Vec<u8>, Response<()>) {
        let mut b = Request::builder().method(self.method).uri(&self.uri);
        for (k, v) in &self.headers {
            b = b.header(k, v);
        }
        let body = match (self.body, self.raw) {
            (Some(v), _) => {
                b = b.header("content-type", "application/json");
                Body::from(v.to_string())
            }
            (None, Some((ct, bytes))) => {
                b = b.header("content-type", ct);
                Body::from(bytes)
            }
            (None, None) => Body::empty(),
        };
        let res = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
        let (parts, body) = res.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes().to_vec();
        (parts.status, bytes, Response::from_parts(parts, ()))
    }
    pub async fn send(self, app: &Router) -> (StatusCode, Value, Response<()>) {
        let (status, bytes, res) = self.send_bytes(app).await;
        let json = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into()))
        };
        (status, json, res)
    }
}

/// A multipart body with text fields and one file part named `file`.
pub fn multipart(fields: &[(&str, &str)], file: Option<(&str, &[u8])>) -> (String, Vec<u8>) {
    let boundary = "XbOuNdArYx";
    let mut b = Vec::new();
    for (k, v) in fields {
        b.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    if let Some((name, bytes)) = file {
        b.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        b.extend_from_slice(bytes);
        b.extend_from_slice(b"\r\n");
    }
    b.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), b)
}

/// Uploads one file as the given session. Returns (status, json).
pub async fn upload(
    t: &TestApp,
    cookie: &str,
    csrf: &str,
    client_id: &str,
    name: &str,
    bytes: &[u8],
) -> (u16, Value) {
    let rid = rid();
    let (ct, body) = multipart(
        &[("request_id", &rid), ("client_id", client_id)],
        Some((name, bytes)),
    );
    let (s, v, _) = req("POST", "/api/files")
        .auth(cookie, csrf)
        .raw(&ct, body)
        .send(&t.router)
        .await;
    (s.as_u16(), v)
}

/// Today in the test config timezone.
pub fn today(state: &AppState) -> chrono::NaiveDate {
    roisey_else::domain::clock::today(&state.config)
}

/// A service term for `insert_service`: (effective_from, amount, currency, partner, share).
pub type TermSpec<'a> = (&'a str, i64, &'a str, Option<&'a str>, i64);

/// Inserts a service and its terms directly (no charge generation). Returns its id.
pub async fn insert_service(
    state: &AppState,
    client_id: &str,
    frequency: &str,
    start: &str,
    terms: &[TermSpec<'_>],
) -> String {
    let (client_id, frequency, start) =
        (client_id.to_owned(), frequency.to_owned(), start.to_owned());
    let terms: Vec<(String, i64, String, Option<String>, i64)> = terms
        .iter()
        .map(|t| {
            (
                t.0.to_owned(),
                t.1,
                t.2.to_owned(),
                t.3.map(str::to_owned),
                t.4,
            )
        })
        .collect();
    state
        .db
        .write(move |tx| {
            let id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO services(id, client_id, name, frequency, start_date) VALUES (?1, ?2, 'Hizmet', ?3, ?4)",
                rusqlite::params![id, client_id, frequency, start],
            )?;
            for (from, amount, cur, partner, share) in terms {
                tx.execute(
                    "INSERT INTO service_terms(id, service_id, effective_from, amount, currency, partner_id, partner_share)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    rusqlite::params![uuid::Uuid::new_v4().to_string(), id, from, amount, cur, partner, share],
                )?;
            }
            Ok::<_, DbError>(id)
        })
        .await
        .unwrap()
}

/// Inserts a manual-style charge directly. Returns its id.
pub async fn insert_charge(
    state: &AppState,
    client_id: &str,
    amount: i64,
    currency: &str,
    due: &str,
    partner: Option<(&str, i64)>,
) -> String {
    let (client_id, currency, due) = (client_id.to_owned(), currency.to_owned(), due.to_owned());
    let partner = partner.map(|(p, s)| (p.to_owned(), s));
    state
        .db
        .write(move |tx| {
            let id = uuid::Uuid::new_v4().to_string();
            let (pid, share) = match partner {
                Some((p, s)) => (Some(p), s),
                None => (None, 0),
            };
            tx.execute(
                "INSERT INTO charges(id, client_id, description, due_date, amount, currency, partner_id, partner_share)
                 VALUES (?1, ?2, 'Borç', ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![id, client_id, due, amount, currency, pid, share],
            )?;
            Ok::<_, DbError>(id)
        })
        .await
        .unwrap()
}

/// Inserts a payment directly. Returns its id.
pub async fn insert_payment(
    state: &AppState,
    charge_id: &str,
    amount: i64,
    paid_on: &str,
) -> String {
    let (charge_id, paid_on) = (charge_id.to_owned(), paid_on.to_owned());
    state
        .db
        .write(move |tx| {
            let id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO payments(id, charge_id, paid_on, amount) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![id, charge_id, paid_on, amount],
            )?;
            Ok::<_, DbError>(id)
        })
        .await
        .unwrap()
}

/// A fresh request id.
pub fn rid() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Runs a text SQL query (test inspection only).
pub async fn text(state: &AppState, sql: &'static str) -> String {
    state
        .db
        .read(move |c| Ok::<_, DbError>(c.query_row(sql, [], |r| r.get(0))?))
        .await
        .unwrap()
}

/// Inserts a request row directly (no thread). Returns (id, number).
pub async fn insert_request(
    state: &AppState,
    client_id: &str,
    target: &str,
    partner_id: Option<&str>,
    opened_by: Option<&str>,
) -> (String, i64) {
    let (client_id, target) = (client_id.to_owned(), target.to_owned());
    let (partner_id, opened_by) = (partner_id.map(str::to_owned), opened_by.map(str::to_owned));
    state
        .db
        .write(move |tx| {
            let id = uuid::Uuid::new_v4().to_string();
            let number: i64 = tx.query_row(
                "SELECT COALESCE(MAX(number) + 1, 1000) FROM requests",
                [],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT INTO requests(id, number, client_id, opened_by, target, partner_id, assignee_id, title, type)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, 'Talep', 'bug')",
                rusqlite::params![id, number, client_id, opened_by, target, partner_id],
            )?;
            Ok::<_, DbError>((id, number))
        })
        .await
        .unwrap()
}
