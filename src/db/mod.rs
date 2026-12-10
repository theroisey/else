//! SQLite access: one writer connection (BEGIN IMMEDIATE) and a small read pool,
//! both used from `spawn_blocking` so the async runtime never blocks on disk.

pub mod migrate;

use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};

const READERS: usize = 4;

#[derive(Debug)]
pub enum DbError {
    Sqlite(rusqlite::Error),
    ChecksumMismatch(i64),
    NewerThanBinary(i64),
    Task(String),
}

impl From<crate::domain::money::MoneyError> for DbError {
    fn from(e: crate::domain::money::MoneyError) -> Self {
        DbError::Task(format!("money: {e:?}"))
    }
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Sqlite(e) => write!(f, "sqlite: {e}"),
            DbError::ChecksumMismatch(v) => {
                write!(f, "migration_checksum_mismatch: version {v}")
            }
            DbError::NewerThanBinary(v) => {
                write!(f, "database_newer_than_binary: schema version {v}")
            }
            DbError::Task(e) => write!(f, "db task failed: {e}"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        DbError::Sqlite(e)
    }
}

impl DbError {
    /// The `RAISE(ABORT, '<code>')` message of a trigger, if this error is one.
    pub fn constraint_code(&self) -> Option<&str> {
        match self {
            DbError::Sqlite(rusqlite::Error::SqliteFailure(_, Some(msg))) => Some(msg.as_str()),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Db {
    inner: Arc<Inner>,
}

struct Inner {
    writer: Mutex<Connection>,
    readers: Vec<Mutex<Connection>>,
    next: AtomicUsize,
}

/// `recursive_triggers` makes REPLACE-conflict deletions fire the append-only
/// DELETE triggers, so `INSERT OR REPLACE` cannot rewrite money history.
pub fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_millis(5000))?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA foreign_keys = ON;
         PRAGMA recursive_triggers = ON;",
    )
}

impl Db {
    /// Opens (creating if needed) the database, applies pragmas and runs migrations.
    pub fn open(path: &Path) -> Result<Db, DbError> {
        let mut writer = Connection::open(path)?;
        configure(&writer)?;
        migrate::run(&mut writer)?;
        let readers = (0..READERS)
            .map(|_| {
                let c = Connection::open_with_flags(
                    path,
                    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
                )?;
                configure(&c)?;
                Ok(Mutex::new(c))
            })
            .collect::<Result<Vec<_>, DbError>>()?;
        Ok(Db {
            inner: Arc::new(Inner {
                writer: Mutex::new(writer),
                readers,
                next: AtomicUsize::new(0),
            }),
        })
    }

    /// Runs `f` inside one `BEGIN IMMEDIATE` transaction on the single writer.
    /// Commits on `Ok`, rolls back on `Err`.
    pub async fn write<T, E, F>(&self, f: F) -> Result<T, E>
    where
        F: FnOnce(&Transaction) -> Result<T, E> + Send + 'static,
        T: Send + 'static,
        E: From<DbError> + Send + 'static,
    {
        let inner = self.inner.clone();
        tokio::task::spawn_blocking(move || {
            let mut conn = inner.writer.lock().unwrap_or_else(|p| p.into_inner());
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(DbError::from)?;
            let out = f(&tx)?;
            tx.commit().map_err(DbError::from)?;
            Ok(out)
        })
        .await
        .map_err(|e| E::from(DbError::Task(e.to_string())))?
    }

    /// Runs `f` on one of the read-only connections.
    pub async fn read<T, E, F>(&self, f: F) -> Result<T, E>
    where
        F: FnOnce(&Connection) -> Result<T, E> + Send + 'static,
        T: Send + 'static,
        E: From<DbError> + Send + 'static,
    {
        let inner = self.inner.clone();
        tokio::task::spawn_blocking(move || {
            let n = inner.readers.len();
            let start = inner.next.fetch_add(1, Ordering::Relaxed) % n;
            // Prefer any idle reader; block on the round-robin one only when all are busy.
            for k in 0..n {
                if let Ok(conn) = inner.readers[(start + k) % n].try_lock() {
                    return f(&conn);
                }
            }
            let conn = inner.readers[start]
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            f(&conn)
        })
        .await
        .map_err(|e| E::from(DbError::Task(e.to_string())))?
    }
}
