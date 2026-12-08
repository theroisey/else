//! One-time email codes: 6 digits, 600 s, 5 attempts per challenge.
//! Unknown, disabled and malformed emails take the same path and get the same answer.

use chrono::Duration;
use rand::rngs::OsRng;
use rand::{Rng, TryRngCore};
use rusqlite::{OptionalExtension, Transaction, params};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::session::{self, fmt_ts, now};
use crate::db::DbError;

pub const CODE_TTL_SECS: i64 = 600;
pub const MAX_ATTEMPTS: i64 = 5;
const COOLDOWN_SECS: i64 = 60;
const PER_EMAIL_PER_HOUR: i64 = 5;
const PER_IP_PER_HOUR: i64 = 30;

/// Lowercased, trimmed email.
pub fn normalize(email: &str) -> String {
    email.trim().to_lowercase()
}

/// A code to deliver after the transaction commits.
pub struct Delivery {
    pub to: String,
    pub code: String,
    pub locale: String,
}

fn secret(tx: &Transaction) -> Result<Vec<u8>, DbError> {
    let existing: Option<String> = tx
        .query_row(
            "SELECT value FROM settings WHERE key = 'otp_secret'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let hex = match existing {
        Some(v) => v,
        None => {
            let mut buf = [0u8; 32];
            OsRng
                .try_fill_bytes(&mut buf)
                .expect("operating system RNG unavailable");
            let v: String = buf.iter().map(|b| format!("{b:02x}")).collect();
            tx.execute(
                "INSERT INTO settings(key, value) VALUES ('otp_secret', ?1)",
                [&v],
            )?;
            v
        }
    };
    Ok(hex.into_bytes())
}

fn code_hash(secret: &[u8], challenge_id: &str, code: &str) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(secret);
    h.update(challenge_id.as_bytes());
    h.update(code.as_bytes());
    h.finalize().to_vec()
}

fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn count(tx: &Transaction, sql: &str, key: &str, since: &str) -> Result<i64, DbError> {
    Ok(tx.query_row(sql, params![key, since], |r| r.get(0))?)
}

/// Records a challenge when limits allow. Returns the mail to send, if the email
/// belongs to an invited or active user.
pub fn request(tx: &Transaction, email: &str, ip: &str) -> Result<Option<Delivery>, DbError> {
    let email = normalize(email);
    let now = now();
    let hour_ago = fmt_ts(now - Duration::hours(1));
    let cooldown = fmt_ts(now - Duration::seconds(COOLDOWN_SECS));

    if count(
        tx,
        "SELECT COUNT(*) FROM otp_challenges WHERE ip = ?1 AND created_at > ?2",
        ip,
        &hour_ago,
    )? >= PER_IP_PER_HOUR
        || count(
            tx,
            "SELECT COUNT(*) FROM otp_challenges WHERE email = ?1 AND created_at > ?2",
            &email,
            &cooldown,
        )? > 0
        || count(
            tx,
            "SELECT COUNT(*) FROM otp_challenges WHERE email = ?1 AND created_at > ?2",
            &email,
            &hour_ago,
        )? >= PER_EMAIL_PER_HOUR
    {
        return Ok(None);
    }

    let user: Option<(String, String)> = tx
        .query_row(
            "SELECT id, locale FROM users WHERE email = ?1 AND status IN ('invited', 'active')",
            [&email],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let code = format!("{:06}", OsRng.unwrap_err().random_range(0..1_000_000u32));
    let id = uuid::Uuid::new_v4().to_string();
    let hash = to_hex(&code_hash(&secret(tx)?, &id, &code));
    let ts = fmt_ts(now);
    tx.execute(
        "UPDATE otp_challenges SET consumed_at = ?1 WHERE email = ?2 AND consumed_at IS NULL",
        params![ts, email],
    )?;
    tx.execute(
        "INSERT INTO otp_challenges(id, email, user_id, code_hash, ip, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            email,
            user.as_ref().map(|u| u.0.as_str()),
            hash,
            ip,
            fmt_ts(now + Duration::seconds(CODE_TTL_SECS)),
            ts
        ],
    )?;
    Ok(user.map(|(_, locale)| Delivery {
        to: email,
        code,
        locale,
    }))
}

/// Checks a code. On success consumes the challenge, activates an invited user and
/// creates a session (token, csrf). Failed attempts are counted and must be committed,
/// so this returns `Ok(None)` for a wrong code rather than an error.
pub fn verify(
    tx: &Transaction,
    email: &str,
    code: &str,
) -> Result<Option<(String, String)>, DbError> {
    let email = normalize(email);
    let now = now();
    let fresh_since = fmt_ts(now - Duration::seconds(CODE_TTL_SECS));
    let row: Option<(String, Option<String>, String, i64)> = tx
        .query_row(
            "SELECT id, user_id, code_hash, attempts FROM otp_challenges
             WHERE email = ?1 AND consumed_at IS NULL AND created_at > ?2
             ORDER BY created_at DESC LIMIT 1",
            params![email, fresh_since],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((id, user_id, stored, attempts)) = row else {
        return Ok(None);
    };
    let well_formed = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    let expected = to_hex(&code_hash(&secret(tx)?, &id, code));
    let matches = well_formed && bool::from(expected.as_bytes().ct_eq(stored.as_bytes()));
    let ts = fmt_ts(now);

    let user_ok = match (&user_id, matches) {
        (Some(uid), true) => tx
            .query_row(
                "SELECT COUNT(*) FROM users WHERE id = ?1 AND status IN ('invited', 'active')",
                [uid],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n == 1)?,
        _ => false,
    };
    if !user_ok {
        let attempts = attempts + 1;
        tx.execute(
            "UPDATE otp_challenges SET attempts = ?1,
                consumed_at = CASE WHEN ?1 >= ?2 THEN ?3 ELSE consumed_at END
             WHERE id = ?4",
            params![attempts, MAX_ATTEMPTS, ts, id],
        )?;
        return Ok(None);
    }
    let uid = user_id.expect("checked above");
    tx.execute(
        "UPDATE otp_challenges SET consumed_at = ?1 WHERE id = ?2",
        params![ts, id],
    )?;
    tx.execute(
        "UPDATE users SET status = 'active' WHERE id = ?1 AND status = 'invited'",
        [&uid],
    )?;
    session::create(tx, &uid).map(Some)
}
