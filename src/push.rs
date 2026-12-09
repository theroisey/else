//! Web push (spec §7): VAPID keys, encrypted delivery and the drain worker.
//! Payloads carry only the request number, the event kind and a link — never titles or text.

use std::future::Future;
use std::io::{self, Write};
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use rusqlite::params;
use serde_json::json;
use web_push_native::jwt_simple::algorithms::ES256KeyPair;
use web_push_native::{Auth, WebPushBuilder};

use crate::app::AppState;
use crate::db::DbError;

pub struct Vapid {
    pub public_b64url: String,
    key: ES256KeyPair,
}

impl Vapid {
    fn from_secret(secret: &p256::SecretKey) -> io::Result<Self> {
        let key = ES256KeyPair::from_bytes(&secret.to_bytes())
            .map_err(|e| io::Error::other(e.to_string()))?;
        let public = secret.public_key().to_sec1_bytes();
        Ok(Self {
            public_b64url: URL_SAFE_NO_PAD.encode(public),
            key,
        })
    }
}

fn b64(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s.trim().trim_end_matches('=')).ok()
}

fn from_pkcs8_b64(s: &str) -> io::Result<p256::SecretKey> {
    let der = b64(s).ok_or_else(|| io::Error::other("VAPID key is not base64url"))?;
    p256::SecretKey::from_pkcs8_der(&der).map_err(|e| io::Error::other(e.to_string()))
}

/// `VAPID_PRIVATE_KEY` (base64url PKCS#8) wins; else `DATA_DIR/vapid.json`; else a new key
/// is generated and written there with mode 0600.
pub fn load_or_create_vapid(data_dir: &Path, env_private: Option<&str>) -> io::Result<Vapid> {
    if let Some(k) = env_private.filter(|k| !k.trim().is_empty()) {
        return Vapid::from_secret(&from_pkcs8_b64(k)?);
    }
    let path = data_dir.join("vapid.json");
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        // Any other error must not replace the key: that would end every subscription.
        Err(e) => return Err(e),
        Ok(text) => {
            let v: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| io::Error::other(e.to_string()))?;
            let k = v["private_key"]
                .as_str()
                .ok_or_else(|| io::Error::other("vapid.json has no private_key"))?;
            return Vapid::from_secret(&from_pkcs8_b64(k)?);
        }
    }
    let secret = loop {
        let bytes: [u8; 32] = rand::random();
        if let Ok(k) = p256::SecretKey::from_slice(&bytes) {
            break k;
        }
    };
    let der = secret
        .to_pkcs8_der()
        .map_err(|e| io::Error::other(e.to_string()))?;
    let body = json!({"private_key": URL_SAFE_NO_PAD.encode(der.as_bytes())}).to_string();
    let tmp = data_dir.join(format!(".vapid.{}", uuid::Uuid::new_v4()));
    {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut f = o.open(&tmp)?;
        f.write_all(body.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, &path)?;
    Vapid::from_secret(&secret)
}

#[derive(Debug, Clone)]
pub struct Subscription {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    Sent,
    Gone,
    Failed,
}

pub type PushFuture<'a> = Pin<Box<dyn Future<Output = PushOutcome> + Send + 'a>>;

pub trait PushSender: Send + Sync {
    /// The VAPID public key (base64url, uncompressed point) for `pushManager.subscribe`.
    fn public_key(&self) -> &str;
    fn send<'a>(&'a self, sub: &'a Subscription, payload: &'a [u8]) -> PushFuture<'a>;
}

pub struct WebPushSender {
    vapid: Vapid,
    subject: String,
    http: reqwest::Client,
}

impl WebPushSender {
    pub fn new(vapid: Vapid, subject: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("http client");
        Self {
            vapid,
            subject: subject.to_owned(),
            http,
        }
    }

    /// The encrypted, VAPID-signed push request (not sent).
    pub fn build(
        &self,
        sub: &Subscription,
        payload: &[u8],
    ) -> Result<http::Request<Vec<u8>>, String> {
        let endpoint = sub.endpoint.parse().map_err(|_| "endpoint")?;
        let p256dh = b64(&sub.p256dh).ok_or("p256dh")?;
        let public = p256::PublicKey::from_sec1_bytes(&p256dh).map_err(|_| "p256dh")?;
        let auth = b64(&sub.auth).filter(|a| a.len() == 16).ok_or("auth")?;
        // The JWT lives 12 hours; the push service keeps the message for a day.
        let mut r = WebPushBuilder::new(endpoint, public, Auth::clone_from_slice(&auth))
            .with_valid_duration(Duration::from_secs(12 * 3600))
            .with_vapid(&self.vapid.key, &self.subject)
            .build(payload.to_vec())
            .map_err(|e| e.to_string())?;
        r.headers_mut()
            .insert("ttl", http::HeaderValue::from_static("86400"));
        Ok(r)
    }
}

impl PushSender for WebPushSender {
    fn public_key(&self) -> &str {
        &self.vapid.public_b64url
    }

    fn send<'a>(&'a self, sub: &'a Subscription, payload: &'a [u8]) -> PushFuture<'a> {
        Box::pin(async move {
            let request = match self.build(sub, payload) {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!(error = %e, "push request not built");
                    return PushOutcome::Gone;
                }
            };
            let request = match reqwest::Request::try_from(request) {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!(error = %e, "push request not converted");
                    return PushOutcome::Failed;
                }
            };
            match self.http.execute(request).await {
                Ok(res) if res.status().is_success() => PushOutcome::Sent,
                Ok(res) if matches!(res.status().as_u16(), 404 | 410) => PushOutcome::Gone,
                Ok(res) => {
                    tracing::warn!(status = %res.status(), "push rejected");
                    PushOutcome::Failed
                }
                Err(e) => {
                    tracing::warn!(error = %e, "push failed");
                    PushOutcome::Failed
                }
            }
        })
    }
}

/// The worker's batch: unpushed notifications in creation order (index `notifications_unpushed`).
pub const DRAIN_SQL: &str = "SELECT n.id, n.user_id, n.kind, r.id, r.number, u.locale
     FROM notifications n INDEXED BY notifications_unpushed
     LEFT JOIN requests r ON r.id = n.ref
     LEFT JOIN users u ON u.id = n.user_id
     WHERE n.pushed_at IS NULL ORDER BY n.created_at LIMIT 100";

/// Pushes up to 100 unpushed notifications and marks them pushed. Returns how many it took.
pub async fn drain(state: &AppState) -> Result<usize, DbError> {
    type Row = (
        String,
        String,
        String,
        Option<String>,
        Option<i64>,
        Option<String>,
    );
    let rows: Vec<(Row, Vec<(String, Subscription)>)> = state
        .db
        .read(|c| {
            let mut st = c.prepare(DRAIN_SQL)?;
            let rows = st
                .query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<Row>>>()?;
            let mut subs =
                c.prepare("SELECT id, endpoint, keys FROM push_subscriptions WHERE user_id = ?1")?;
            let mut out = Vec::with_capacity(rows.len());
            for row in rows {
                let list = subs
                    .query_map([&row.1], |r| {
                        let keys: serde_json::Value =
                            serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default();
                        Ok((
                            r.get::<_, String>(0)?,
                            Subscription {
                                endpoint: r.get(1)?,
                                p256dh: keys["p256dh"].as_str().unwrap_or_default().to_owned(),
                                auth: keys["auth"].as_str().unwrap_or_default().to_owned(),
                            },
                        ))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                out.push((row, list));
            }
            Ok::<_, DbError>(out)
        })
        .await?;
    let mut gone = Vec::new();
    let mut done = Vec::with_capacity(rows.len());
    for ((nid, _user, kind, rid, number, locale), subs) in rows {
        // The recipient's language picks the worker's label table.
        let l = locale.unwrap_or_else(|| "tr".to_owned());
        // Payloads carry no titles or text: a request number and path, or the reminders tab,
        // plus the recipient's locale code.
        let payload = match (kind.as_str(), rid, number) {
            ("reminder", _, _) => json!({"k": "reminder", "u": "/tasks?t=rem", "l": l}).to_string(),
            (_, Some(rid), Some(number)) => {
                json!({"n": number, "k": kind, "u": format!("/requests/{rid}"), "l": l}).to_string()
            }
            _ => {
                done.push(nid);
                continue;
            }
        };
        for (sid, sub) in &subs {
            if gone.contains(sid) {
                continue;
            }
            if state.push.send(sub, payload.as_bytes()).await == PushOutcome::Gone {
                gone.push(sid.clone());
            }
        }
        done.push(nid);
    }
    let n = done.len();
    if n > 0 {
        state
            .db
            .write(move |tx| {
                for id in &gone {
                    tx.execute("DELETE FROM push_subscriptions WHERE id = ?1", [id])?;
                }
                for id in &done {
                    tx.execute(
                        "UPDATE notifications SET pushed_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
                        params![id],
                    )?;
                }
                Ok::<_, DbError>(())
            })
            .await?;
    }
    Ok(n)
}
