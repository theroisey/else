//! Server-side sessions. The cookie carries a random token; the DB stores only its sha256.

use axum::http::HeaderMap;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rand::TryRngCore;
use rand::rngs::OsRng;
use rusqlite::{OptionalExtension, Transaction, params};

use super::{Actor, Role, ViewAs};
use crate::db::{Db, DbError, migrate::sha256_hex};
use crate::error::ApiError;

pub const COOKIE: &str = "else_session";
pub const TTL_DAYS: i64 = 30;
/// Expiry slides only when the session was last seen longer ago than this.
const SLIDE_AFTER: Duration = Duration::days(1);

pub fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn fmt_ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

/// 32 random bytes from the OS, base64url without padding.
pub fn random_token() -> String {
    let mut buf = [0u8; 32];
    OsRng
        .try_fill_bytes(&mut buf)
        .expect("operating system RNG unavailable");
    URL_SAFE_NO_PAD.encode(buf)
}

pub fn hash_token(token: &str) -> String {
    sha256_hex(token.as_bytes())
}

/// Creates a session for `user_id`. Returns (cookie token, csrf token).
pub fn create(tx: &Transaction, user_id: &str) -> Result<(String, String), DbError> {
    let token = random_token();
    let csrf = random_token();
    let now = now();
    tx.execute("DELETE FROM sessions WHERE expires_at < ?1", [fmt_ts(now)])?;
    tx.execute(
        "DELETE FROM idempotency WHERE created_at < ?1",
        [fmt_ts(now - Duration::days(7))],
    )?;
    tx.execute(
        "INSERT INTO sessions(id, user_id, token_hash, csrf, expires_at, last_seen_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![
            uuid::Uuid::new_v4().to_string(),
            user_id,
            hash_token(&token),
            csrf,
            fmt_ts(now + Duration::days(TTL_DAYS)),
            fmt_ts(now),
        ],
    )?;
    Ok((token, csrf))
}

/// `Set-Cookie` value for a new session.
pub fn set_cookie(token: &str, secure: bool) -> String {
    format!(
        "{COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}{}",
        TTL_DAYS * 86_400,
        if secure { "; Secure" } else { "" }
    )
}

/// `Set-Cookie` value that removes the session cookie.
pub fn clear_cookie(secure: bool) -> String {
    format!(
        "{COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{}",
        if secure { "; Secure" } else { "" }
    )
}

/// Value of the `else_session` cookie, if present.
pub fn token_from_headers(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all("cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, v)| *k == COOKIE && !v.is_empty())
        .map(|(_, v)| v)
}

struct Row {
    session_id: String,
    user_id: String,
    csrf: String,
    expires_at: String,
    last_seen_at: String,
    role: String,
    client_id: Option<String>,
    status: String,
    view_as: Option<(String, String, Option<String>)>,
}

/// Set by the session extractor when it slid the expiry, so the response
/// re-sends the cookie with a fresh Max-Age (spec §5: 30-day sliding session).
#[derive(Clone, Default)]
pub struct SlideSignal(pub std::sync::Arc<std::sync::atomic::AtomicBool>);

enum Outcome {
    Ok(Actor, bool),
    /// Session or user no longer valid; stale rows were removed.
    Reject,
}

/// Loads and validates the session behind `token`, sliding its expiry when due.
/// Invalid sessions are deleted; sessions of non-active users are all deleted.
/// Returns the actor and whether the expiry was slid.
pub async fn authenticate(db: &Db, token: &str) -> Result<(Actor, bool), ApiError> {
    let hash = hash_token(token);
    let outcome = db
        .write(move |tx| {
            let row = tx
                .query_row(
                    "SELECT s.id, s.user_id, s.csrf, s.expires_at, s.last_seen_at,
                            u.role, u.client_id, u.status,
                            v.id, v.role, v.client_id
                     FROM sessions s
                     JOIN users u ON u.id = s.user_id
                     LEFT JOIN users v ON v.id = s.view_as_user_id
                     WHERE s.token_hash = ?1",
                    [&hash],
                    |r| {
                        let view_id: Option<String> = r.get(8)?;
                        Ok(Row {
                            session_id: r.get(0)?,
                            user_id: r.get(1)?,
                            csrf: r.get(2)?,
                            expires_at: r.get(3)?,
                            last_seen_at: r.get(4)?,
                            role: r.get(5)?,
                            client_id: r.get(6)?,
                            status: r.get(7)?,
                            view_as: match view_id {
                                Some(id) => Some((id, r.get(9)?, r.get(10)?)),
                                None => None,
                            },
                        })
                    },
                )
                .optional()?;
            let Some(row) = row else {
                return Ok::<_, DbError>(Outcome::Reject);
            };
            let now = now();
            if row.status != "active" {
                tx.execute("DELETE FROM sessions WHERE user_id = ?1", [&row.user_id])?;
                return Ok(Outcome::Reject);
            }
            let expired = parse_ts(&row.expires_at).is_none_or(|t| t <= now);
            let role = Role::parse(&row.role);
            let (Some(role), false) = (role, expired) else {
                tx.execute("DELETE FROM sessions WHERE id = ?1", [&row.session_id])?;
                return Ok(Outcome::Reject);
            };
            let slid = parse_ts(&row.last_seen_at).is_none_or(|t| now - t > SLIDE_AFTER);
            if slid {
                tx.execute(
                    "UPDATE sessions SET expires_at = ?1, last_seen_at = ?2 WHERE id = ?3",
                    params![
                        fmt_ts(now + Duration::days(TTL_DAYS)),
                        fmt_ts(now),
                        row.session_id
                    ],
                )?;
            }
            let view_as = match row.view_as {
                Some((id, r, c)) => Some(ViewAs {
                    user_id: id,
                    role: Role::parse(&r).ok_or(DbError::Task("bad role".into()))?,
                    client_id: c,
                }),
                None => None,
            };
            Ok(Outcome::Ok(
                Actor {
                    user_id: row.user_id,
                    role,
                    client_id: row.client_id,
                    session_id: row.session_id,
                    csrf: row.csrf,
                    view_as,
                    write_scope: String::new(),
                },
                slid,
            ))
        })
        .await?;
    match outcome {
        Outcome::Ok(a, slid) => Ok((a, slid)),
        Outcome::Reject => Err(ApiError::Unauthorized),
    }
}
